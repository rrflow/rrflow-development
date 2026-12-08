//! A hybrid NEAREST fuses the distance ranking and the BM25 ranking of the
//! same admitted vectors by reciprocal rank. The oracle is the two rankings
//! rrflowQL gives alone, a NEAREST and a MATCH under the same WHERE, fused
//! here by hand, on the in-memory and the persistent engine.

use super::*;
use rrflow_core::{RuntimeVector, VectorCollectionAddress, VectorValue};

const CHUNKS: usize = 30;
const WORDS: [&str; 6] = ["parser", "lexer", "planner", "storage", "graph", "vector"];

/// A deterministic spread of four components in [-1, 1).
fn components(seed: usize) -> Vec<f32> {
    let mut state = (seed as u64 + 7).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    (0..4)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((state >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
        })
        .collect()
}

/// Two to four words per chunk, so the BM25 scores differ; every fifth
/// chunk holds no word the queries below ask for.
fn text(index: usize) -> String {
    if index.is_multiple_of(5) {
        return "notes about nothing in particular".into();
    }
    (0..2 + index % 3)
        .map(|offset| WORDS[(index * 7 + offset * 3) % WORDS.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

fn lang(index: usize) -> &'static str {
    if index.is_multiple_of(4) {
        "fr"
    } else {
        "en"
    }
}

fn commit<E: StorageEngine>(engine: &E) {
    let mut registry = RuntimeSchemaRegistry::empty(1, "hybrid fixture");
    registry.tables.insert(
        RuntimeType::new("note").unwrap(),
        RuntimeTableSchema::schemaless(RuntimeLogicalModel::Document),
    );
    let mut chunk = RuntimeTableSchema::strict(RuntimeLogicalModel::Vector);
    for property in ["lang", "text"] {
        chunk.properties.insert(
            property.into(),
            RuntimePropertySchema::required(RuntimeValueType::String),
        );
    }
    registry
        .tables
        .insert(RuntimeType::new("chunk").unwrap(), chunk);
    let mut mutations = vec![RuntimeMutation::Schema { registry }];
    for index in 0..CHUNKS {
        let id = format!("c{index:02}");
        mutations.push(RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: RuntimeRef::new("note", &id).unwrap(),
                valid_from: 10,
                valid_to: None,
                properties: RuntimeProperties::new(),
            },
        });
        mutations.push(RuntimeMutation::Vector {
            vector: RuntimeVector {
                reference: RuntimeRef::new("chunk", &id).unwrap(),
                subject: RuntimeRef::new("note", &id).unwrap(),
                collection: VectorCollectionAddress {
                    collection_id: "notes".into(),
                    vector_name: "body".into(),
                },
                field: "body".into(),
                valid_from: 10,
                valid_to: None,
                value: VectorValue::Dense {
                    values: components(index),
                },
                provenance: None,
                properties: RuntimeProperties::from([
                    ("lang".into(), value(lang(index))),
                    ("text".into(), RuntimeValue::String(text(index))),
                ]),
            },
        });
    }
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope: ScopeId::new("instance:test").unwrap(),
            at: 100,
            actor: "agent:test".into(),
            expected_cursor: engine.runtime().cursor().unwrap(),
            mutations,
        })
        .unwrap();
}

fn try_run<E: StorageEngine>(engine: &E, clauses: &str) -> Result<Vec<rrflow_ql::QueryRow>, Error> {
    let text = format!("FROM vector:chunk AT VALID 100 KNOWN HEAD {clauses}");
    let query = parse(&text).map_err(|error| Error::Binding(error.to_string()))?;
    let catalog = Catalog::capture_for_sources(
        engine,
        &ScopeId::new("instance:test").unwrap(),
        &[Source::Vector {
            kind: RuntimeType::new("chunk").unwrap(),
        }],
        read_budget(),
    )?;
    let parameters = Parameters::from([
        (
            "q".into(),
            RuntimeValue::List(
                ["0.5", "-0.25", "0.75", "0.1"]
                    .into_iter()
                    .map(|component| RuntimeValue::Decimal(component.into()))
                    .collect(),
            ),
        ),
        ("words".into(), value("parser graph")),
    ]);
    let bound = bind(&query, &parameters, &catalog)?;
    Ok(flattened_rows(&execute(
        engine,
        &plan(&bound)?,
        &ExecutionBudget::default(),
    )?))
}

fn run<E: StorageEngine>(engine: &E, clauses: &str) -> Vec<rrflow_ql::QueryRow> {
    try_run(engine, clauses).unwrap_or_else(|error| panic!("{clauses}: {error}"))
}

fn identities(rows: &[rrflow_ql::QueryRow]) -> Vec<String> {
    rows.iter().map(|row| row.identity.clone()).collect()
}

/// The hybrid page the two plain rankings give when fused by hand.
fn fused_by_hand<E: StorageEngine>(
    engine: &E,
    filter: &str,
    words: &str,
    constant: f64,
    page: (usize, usize),
) -> Vec<(String, String, u64, Option<u64>)> {
    let and = if filter.is_empty() { "WHERE" } else { "AND" };
    let vector = identities(&run(engine, &format!("{filter} NEAREST TO $q LIMIT 1000")));
    let text = identities(&run(
        engine,
        &format!("{filter} {and} text MATCH {words} LIMIT 1000"),
    ));
    assert!(!text.is_empty() && text.len() < vector.len(), "{filter}");
    let rank = |list: &[String], identity: &str| {
        list.iter()
            .position(|other| other == identity)
            .map(|position| position as u64 + 1)
    };
    let mut fused = vector
        .iter()
        .map(|identity| {
            let vector_rank = rank(&vector, identity).unwrap();
            let text_rank = rank(&text, identity);
            let score = 1.0 / (constant + vector_rank as f64)
                + text_rank.map_or(0.0, |rank| 1.0 / (constant + rank as f64));
            (identity.clone(), score, vector_rank, text_rank)
        })
        .collect::<Vec<_>>();
    fused.sort_by(|left, right| right.1.total_cmp(&left.1).then(left.0.cmp(&right.0)));
    fused
        .into_iter()
        .skip(page.0)
        .take(page.1)
        .map(|(identity, score, vector_rank, text_rank)| {
            (identity, format!("{score:.17}"), vector_rank, text_rank)
        })
        .collect()
}

fn fused(rows: &[rrflow_ql::QueryRow]) -> Vec<(String, String, u64, Option<u64>)> {
    rows.iter()
        .map(|row| {
            let Some(RuntimeValue::Decimal(score)) = row.values.get("_fused") else {
                panic!("row {} has no fused score", row.identity);
            };
            let Some(RuntimeValue::Unsigned(vector_rank)) = row.values.get("_vector_rank") else {
                panic!("row {} has no vector rank", row.identity);
            };
            let text_rank = match row.values.get("_text_rank") {
                Some(RuntimeValue::Unsigned(rank)) => Some(*rank),
                Some(RuntimeValue::Null) => None,
                other => panic!("row {} has text rank {other:?}", row.identity),
            };
            (row.identity.clone(), score.clone(), *vector_rank, text_rank)
        })
        .collect()
}

#[test]
fn hybrid_nearest_fuses_the_distance_and_text_rankings_on_every_engine() {
    let memory = RrflowMxStore::new();
    commit(&memory);
    let root = tempfile::tempdir().unwrap();
    let kv = RrflowKvStore::open(root.path()).unwrap();
    commit(&kv);
    for (filter, words, fuse, constant, page, limit) in [
        ("", "\"parser graph\"", "", 60.0, (0, 8), "LIMIT 8"),
        (
            "WHERE lang = \"en\"",
            "$words",
            " RRF 1",
            1.0,
            (3, 5),
            "LIMIT 5 OFFSET 3",
        ),
        (
            "",
            "ALL \"lexer graph\"",
            " RRF 10",
            10.0,
            (0, 100),
            "LIMIT 100",
        ),
    ] {
        let clauses = format!("{filter} NEAREST TO $q FUSE text MATCH {words}{fuse} {limit}");
        let mut expected = None;
        for engine_rows in [run(&memory, &clauses), run(&kv, &clauses)] {
            let expected = expected
                .get_or_insert_with(|| fused_by_hand(&memory, filter, words, constant, page));
            assert_eq!(&fused(&engine_rows), expected, "{clauses}");
            // `_rank` is the place in the fused order, after OFFSET.
            for (position, row) in engine_rows.iter().enumerate() {
                assert_eq!(
                    row.values.get("_rank"),
                    Some(&RuntimeValue::Unsigned((page.0 + position + 1) as u64)),
                    "{clauses}"
                );
            }
        }
    }
    // A chunk only the words find rises above its distance rank, and a
    // chunk they miss keeps its distance and has no text evidence.
    let rows = run(
        &kv,
        "NEAREST TO $q FUSE text MATCH \"parser graph\" LIMIT 100",
    );
    let rows = fused(&rows).into_iter().zip(&rows).collect::<Vec<_>>();
    assert!(rows.iter().enumerate().any(
        |(position, ((_, _, vector_rank, text_rank), _))| text_rank.is_some()
            && (position as u64 + 1) < *vector_rank
    ));
    let (_, missed) = rows
        .iter()
        .find(|((.., text_rank), _)| text_rank.is_none())
        .unwrap();
    assert!(missed.values.contains_key("_distance"));
    assert!(!missed.values.contains_key("_score") && !missed.values.contains_key("_highlight"));
    let (_, found) = rows
        .iter()
        .find(|((.., text_rank), _)| text_rank.is_some())
        .unwrap();
    assert!(matches!(
        found.values.get("_score"),
        Some(RuntimeValue::Decimal(_))
    ));
    assert!(
        matches!(found.values.get("_highlight"), Some(RuntimeValue::String(text)) if text.contains("<em>"))
    );
}

#[test]
fn hybrid_outputs_project_and_a_mismatched_fuse_is_refused() {
    let memory = RrflowMxStore::new();
    commit(&memory);
    let projected = run(
        &memory,
        "NEAREST TO $q FUSE text MATCH \"parser\" PROJECT id, _fused, _vector_rank, _text_rank, _rank LIMIT 2",
    );
    assert_eq!(projected.len(), 2);
    assert_eq!(
        projected[0]
            .values
            .keys()
            .map(String::as_str)
            .collect::<Vec<_>>(),
        ["_fused", "_rank", "_text_rank", "_vector_rank", "id"]
    );
    // The fused field must exist and hold text, as a MATCH in WHERE must.
    for (clauses, message) in [
        (
            "NEAREST TO $q FUSE missing MATCH \"parser\" LIMIT 2",
            "not present",
        ),
        (
            "NEAREST TO $q FUSE text MATCH $missing LIMIT 2",
            "missing query parameter",
        ),
        // Without FUSE the hybrid fields are not outputs.
        ("NEAREST TO $q PROJECT id, _fused LIMIT 2", "not present"),
    ] {
        let error = try_run(&memory, clauses).unwrap_err().to_string();
        assert!(error.contains(message), "{clauses}: {error}");
    }
}
