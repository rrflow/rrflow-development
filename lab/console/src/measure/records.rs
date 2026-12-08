//! Records through rrflowQL: declare a table, write one record per transaction and a batch
//! per native commit, then read by identity, filter, order and page, count, and BM25 match.

use super::*;
use crate::engine::decode;
use crate::latency::Recorder;
use rrd_contract::TransactionMutation;
use serde_json::{json, Value};

/// Every record is valid from here, and reads ask about a later time.
const VALID_FROM: u64 = 1_000;
const VALID_AT: u64 = 2_000;

/// Words the text fields are made from, so a search term has a known share of matches.
const WORDS: [&str; 16] = [
    "engine", "memory", "vector", "graph", "query", "time", "ledger", "agent", "reason", "index",
    "column", "cluster", "branch", "replay", "schema", "recall",
];

/// A small deterministic generator, so two runs write the same rows.
pub(crate) fn mix(seed: u64) -> u64 {
    let mut value = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    value = (value ^ (value >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    value = (value ^ (value >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    value ^ (value >> 31)
}

fn words(seed: u64, count: u64) -> String {
    (0..count)
        .map(|index| WORDS[(mix(seed * 31 + index) % WORDS.len() as u64) as usize])
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn record(table: &str, number: u64) -> Value {
    json!({
        "mutation": "put_record",
        "reference": {"kind": table, "id": format!("r{number}")},
        "valid_from": VALID_FROM,
        "properties": {
            "title": {"type": "string", "value": words(number, 4)},
            "body": {"type": "string", "value": words(number + 1_000_003, 24)},
            "n": {"type": "unsigned", "value": mix(number) % 1_000},
            "tag": {"type": "string", "value": format!("t{}", number % 10)}
        }
    })
}

fn from(table: &str) -> String {
    format!("FROM record:{table} AT VALID {VALID_AT} KNOWN HEAD")
}

pub(super) fn measure(
    engine: &Engine,
    table: &str,
    workload: &Workload,
    measurements: &mut Vec<Measurement>,
    progress: &dyn Fn(&str),
) -> Result<()> {
    // `n` is unsigned because rrflowQL reads every number literal as unsigned
    // (rrflow/ql/src/syntax/parser.rs, `TokenKind::Number`), so `n > 500` on an
    // `integer` field is refused at binding. Recorded in this package's journal.
    engine.transact(
        &format!("BEGIN; TABLE {table} document (title string, body string, n unsigned, tag string); COMMIT;"),
        json!({}),
    )?;

    // The cheapest call there is, an unauthenticated GET: what every request pays before the
    // engine does any work, so the other rows can be read against it.
    let mut floor = Recorder::default();
    for _ in 0..workload.queries {
        floor.time(0, || engine.implementation())?;
    }
    measurements.push(floor.finish("transport.capabilities"));

    let mut single = Recorder::default();
    for number in 0..u64::from(workload.single_writes) {
        single.time(1, || {
            engine.transact(
                "BEGIN; MUTATE $a; COMMIT;",
                json!({"a": record(table, number)}),
            )
        })?;
    }
    measurements.push(single.finish("write.single"));
    progress("  single writes done");

    let first = u64::from(workload.single_writes);
    let size = u64::from(workload.batch_size);
    let mut batch = Recorder::default();
    for index in 0..u64::from(workload.batches) {
        let start = first + index * size;
        let mutations: Vec<TransactionMutation> = decode(Value::Array(
            (start..start + size)
                .map(|number| record(table, number))
                .collect(),
        ))?;
        batch.time(size, || engine.commit(mutations))?;
    }
    measurements.push(batch.finish("write.batch"));
    progress("  batch writes done");

    let total = first + u64::from(workload.batches) * size;
    let prefix = from(table);
    let mut point = Recorder::default();
    let mut point_engine = Recorder::default();
    for index in 0..u64::from(workload.point_reads) {
        let number = mix(index) % total.max(1);
        let text = format!("{prefix} WHERE id = \"r{number}\" PROJECT *");
        point.time(1, || rows(engine, &text, 1, &mut point_engine))?;
    }
    measurements.push(point.finish("read.point"));
    push_reported(measurements, point_engine, "read.point.engine");

    let filtered = (0..total)
        .filter(|number| number % 10 == 3 && mix(*number) % 1_000 > 500)
        .count();
    let queries = [
        (
            "query.filter",
            format!("{prefix} WHERE tag = \"t3\" AND n > 500 PROJECT id, n"),
            filtered,
        ),
        (
            "query.order_page",
            format!("{prefix} PROJECT id, n ORDER BY n DESC LIMIT 20 OFFSET 10"),
            (total.saturating_sub(10)).min(20) as usize,
        ),
        ("query.count", format!("{prefix} PROJECT COUNT(*)"), 1),
    ];
    for (name, text, expected) in &queries {
        let mut recorder = Recorder::default();
        let mut inside = Recorder::default();
        for _ in 0..workload.queries {
            recorder.time(*expected as u64, || {
                rows(engine, text, *expected, &mut inside)
            })?;
        }
        measurements.push(recorder.finish(name));
        push_reported(measurements, inside, &format!("{name}.engine"));
    }
    progress("  reads and queries done");

    let mut text = Recorder::default();
    let mut text_engine = Recorder::default();
    for index in 0..u64::from(workload.text_searches) {
        let word = WORDS[(index % WORDS.len() as u64) as usize];
        let query = format!("{prefix} WHERE body MATCH \"{word}\" PROJECT id LIMIT 10");
        let matching = (0..total)
            .filter(|number| {
                words(number + 1_000_003, 24)
                    .split(' ')
                    .any(|token| token == word)
            })
            .count();
        let expected = matching.min(10);
        text.time(expected as u64, || {
            rows(engine, &query, expected, &mut text_engine)
        })?;
    }
    measurements.push(text.finish("search.text"));
    push_reported(measurements, text_engine, "search.text.engine");
    progress("  text search done");
    Ok(())
}

/// Keeps the engine's own times only where it reported them; today it reports them for
/// queries that run through DataFusion, not for the native record path.
fn push_reported(measurements: &mut Vec<Measurement>, recorder: Recorder, name: &str) {
    let measurement = recorder.finish(name);
    if measurement.count > 0 {
        measurements.push(measurement);
    }
}

/// Runs a query and fails the run when it returns another number of rows than the data the
/// console wrote says it must, so a fast wrong answer is never recorded as a measurement.
/// The engine's own execution time, when it reports one, goes to `inside`: the gap between
/// that and the caller's time is session, transport and admission.
fn rows(engine: &Engine, text: &str, expected: usize, inside: &mut Recorder) -> Result<usize> {
    let result = engine.query(text)?;
    if let Some(analysis) = &result.execution.analysis {
        inside.add(analysis.elapsed_micros);
    }
    let returned = result.rows.len();
    if returned == expected {
        Ok(returned)
    } else {
        Err(crate::error::Error::Engine(format!(
            "`{text}` returned {returned} rows; the written data has {expected}"
        )))
    }
}
