//! Statements about the newest state read a table's current copies in pages
//! while they are evaluated. Each answer equals the one read from every proven
//! version, costs what it needs and not what the table's history holds, and
//! comes from the path its plan names.
use rrflow_core::{
    ProjectionId, RuntimeCommit, RuntimeLogicalModel, RuntimeMutation, RuntimeProperties,
    RuntimePropertySchema, RuntimeRecord, RuntimeRecordSchema, RuntimeRef, RuntimeRelation,
    RuntimeRelationSchema, RuntimeRetirement, RuntimeSchemaRegistry, RuntimeTableSchema,
    RuntimeType, RuntimeValue, RuntimeValueType, ScopeId,
};
use rrflow_kv::{
    Repositories, RrflowKvStore, RuntimeReadAccessPath, RuntimeReadBudget, SnapshotStore,
    StorageEngine,
};
use rrflow_mx::RrflowMxStore;
use rrflow_ql::{
    bind, execute, parse, plan, poll_live_query, Bm25Config, Catalog, Error, ExecutionBudget,
    IndexCatalogueRepository, IndexDefinition, IndexKind, IndexMutationContext, LiveQueryBudget,
    Parameters, QueryRow, Source, StampedQueryPipeline,
};
use std::collections::{BTreeMap, BTreeSet};

/// Runs one case on the store in memory and on the store on disk.
macro_rules! on_both_stores {
    ($case:ident) => {{
        $case(&RrflowMxStore::new());
        let directory = tempfile::tempdir().unwrap();
        $case(&RrflowKvStore::create_new(&directory.path().join("kv")).unwrap());
    }};
}

fn scope() -> ScopeId {
    ScopeId::new("project:current-rows").unwrap()
}

fn kind(name: &str) -> RuntimeType {
    RuntimeType::new(name).unwrap()
}

fn text(value: &str) -> RuntimeValue {
    RuntimeValue::String(value.into())
}

fn number(value: u64) -> RuntimeValue {
    RuntimeValue::Unsigned(value)
}

fn properties(values: &[(&str, RuntimeValue)]) -> RuntimeProperties {
    values
        .iter()
        .map(|(name, value)| ((*name).to_owned(), value.clone()))
        .collect()
}

fn commit(engine: &dyn StorageEngine, at: u64, mutations: Vec<RuntimeMutation>) {
    let cursor = engine.runtime().cursor().unwrap();
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope(),
            at,
            actor: "test:current-rows".into(),
            expected_cursor: cursor,
            mutations,
        })
        .unwrap();
}

fn table(schema: &mut RuntimeSchemaRegistry, name: &str, fields: &[(&str, RuntimePropertySchema)]) {
    schema
        .define_record_table(
            kind(name),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema {
                properties: fields
                    .iter()
                    .map(|(field, rule)| ((*field).to_owned(), rule.clone()))
                    .collect(),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
}

fn record(
    table: &str,
    id: &str,
    (valid_from, valid_to): (u64, Option<u64>),
    values: &[(&str, RuntimeValue)],
) -> RuntimeMutation {
    RuntimeMutation::Record {
        record: RuntimeRecord {
            reference: RuntimeRef::new(table, id).unwrap(),
            valid_from,
            valid_to,
            properties: properties(values),
        },
    }
}

fn retire(model: RuntimeLogicalModel, table: &str, id: &str, at: u64) -> RuntimeMutation {
    RuntimeMutation::Retire {
        retirement: RuntimeRetirement {
            model,
            reference: RuntimeRef::new(table, id).unwrap(),
            effective_at: at,
        },
    }
}

/// What a statement returned, the path its plan chose, and what it read.
#[derive(Debug)]
struct Answer {
    path: String,
    valid_at: u64,
    rows: Vec<QueryRow>,
    truncated: bool,
    keys: u64,
    reads: BTreeSet<RuntimeReadAccessPath>,
}

impl Answer {
    fn column(&self, field: &str) -> Vec<RuntimeValue> {
        self.rows
            .iter()
            .map(|row| row.values[field].clone())
            .collect()
    }

    fn ids(&self) -> Vec<String> {
        self.column("id")
            .into_iter()
            .map(|value| match value {
                RuntimeValue::String(id) => id,
                other => panic!("id {other:?}"),
            })
            .collect()
    }
}

/// Runs a statement as the engine does: on one snapshot, its clock at `now`.
fn ask_at<E: StorageEngine>(
    engine: &E,
    now: u64,
    statement: &str,
    budget: &ExecutionBudget,
) -> Result<Answer, Error> {
    let snapshot = SnapshotStore::capture(engine).unwrap();
    let query = parse(statement).map_err(|error| Error::Binding(error.to_string()))?;
    let run = StampedQueryPipeline::new(&snapshot, &scope(), now)?.run(
        &query,
        &Parameters::new(),
        budget,
    )?;
    let evidence = &run.execution.read_evidence;
    evidence.validate().unwrap();
    assert_eq!(run.execution.valid_at, run.bound.valid_at);
    Ok(Answer {
        path: run
            .plan
            .explanation
            .candidates
            .iter()
            .find(|candidate| candidate.selected)
            .unwrap()
            .name
            .clone(),
        valid_at: run.execution.valid_at,
        truncated: run.execution.truncated,
        keys: evidence.keys_examined,
        reads: evidence.paths.iter().map(|path| path.path).collect(),
        rows: run
            .execution
            .batches
            .into_iter()
            .flat_map(|batch| batch.rows)
            .collect(),
    })
}

fn ask<E: StorageEngine>(engine: &E, statement: &str) -> Answer {
    ask_at(engine, 0, statement, &ExecutionBudget::default())
        .unwrap_or_else(|error| panic!("{statement}: {error}"))
}

fn keys(max_storage_keys: u64) -> ExecutionBudget {
    ExecutionBudget {
        max_storage_keys,
        ..ExecutionBudget::default()
    }
}

/// The same statement answered from every version of its table: the catalogue
/// that captured them makes the plan read them.
fn by_versions<E: StorageEngine>(engine: &E, statement: &str) -> Vec<QueryRow> {
    let query = parse(statement).unwrap();
    let budget = ExecutionBudget::default();
    let catalog = Catalog::capture_for_query(
        engine,
        &scope(),
        &query,
        RuntimeReadBudget::new(budget.max_storage_keys).unwrap(),
    )
    .unwrap();
    let physical = plan(&bind(&query, &Parameters::new(), &catalog).unwrap()).unwrap();
    assert!(
        physical
            .explanation
            .candidates
            .iter()
            .any(|candidate| { candidate.selected && candidate.name.starts_with("versioned_") }),
        "{statement}: the reference did not read versions"
    );
    execute(engine, &physical, &budget)
        .unwrap()
        .batches
        .into_iter()
        .flat_map(|batch| batch.rows)
        .collect()
}

// ---- A table of 20,000 rows, each written twice ---------------------------

const ROWS: u64 = 20_000;
/// More than a statement that stops early may read, and far less than a page
/// of the whole table.
const A_FEW_PAGES: u64 = 600;

fn seed_symbols<E: StorageEngine>(engine: &E) {
    let mut schema = RuntimeSchemaRegistry::empty(1, "current rows fixture");
    table(
        &mut schema,
        "symbol",
        &[
            (
                "name",
                RuntimePropertySchema::required(RuntimeValueType::String),
            ),
            (
                "file",
                RuntimePropertySchema::required(RuntimeValueType::String),
            ),
            (
                "size",
                RuntimePropertySchema::required(RuntimeValueType::Unsigned),
            ),
        ],
    );
    commit(
        engine,
        1,
        vec![RuntimeMutation::Schema { registry: schema }],
    );
    for (start, grown) in [(10, 0), (20, 1)] {
        for first in (0..ROWS).step_by(4_000) {
            let symbols = (first..first + 4_000)
                .map(|row| {
                    record(
                        "symbol",
                        &format!("s{row:05}"),
                        (start, None),
                        &[
                            ("name", text(&format!("name-{row:05}"))),
                            ("file", text(&format!("f{:02}", row % 100))),
                            ("size", number(row * grown + grown)),
                        ],
                    )
                })
                .collect();
            commit(engine, start, symbols);
        }
    }
}

fn large_table<E: StorageEngine>(engine: &E) {
    seed_symbols(engine);
    let symbols = |clauses: &str| format!("FROM record:symbol AT VALID 100 KNOWN HEAD {clauses}");
    // Every copy once, and room for the returned rows' proofs.
    let one_pass = keys(ROWS + 1_000);

    let first = ask(engine, &symbols("PROJECT id, size LIMIT 5"));
    assert_eq!(
        first.ids(),
        ["s00000", "s00001", "s00002", "s00003", "s00004"]
    );
    assert_eq!(
        first.column("size"),
        (1..=5).map(number).collect::<Vec<_>>()
    );
    assert_eq!(first.path, "current_rows_read");
    assert!(first.keys < A_FEW_PAGES, "{}", first.keys);

    let last = symbols("WHERE name = \"name-19999\" PROJECT id, size");
    let last = ask_at(engine, 0, &last, &one_pass).unwrap();
    assert_eq!(last.ids(), ["s19999"]);
    assert_eq!(last.column("size"), [number(ROWS)]);
    assert!(last.keys > ROWS, "{}", last.keys);

    let front = ask(
        engine,
        &symbols("WHERE name = \"name-00003\" PROJECT id LIMIT 1"),
    );
    assert_eq!(front.ids(), ["s00003"]);
    assert!(front.keys < A_FEW_PAGES, "{}", front.keys);

    let largest = symbols("PROJECT id, size ORDER BY size DESC LIMIT 3");
    let largest = ask_at(engine, 0, &largest, &one_pass).unwrap();
    assert_eq!(largest.ids(), ["s19999", "s19998", "s19997"]);

    let middle = ask(engine, &symbols("WHERE id > \"s10000\" PROJECT id LIMIT 3"));
    assert_eq!(middle.ids(), ["s10001", "s10002", "s10003"]);
    assert_eq!(middle.path, "current_identity_range_read");
    assert!(middle.keys < A_FEW_PAGES, "{}", middle.keys);

    let counted = ask(engine, &symbols("PROJECT COUNT(*)"));
    assert_eq!(counted.column("count"), [number(ROWS)]);
    assert_eq!(counted.path, "table_statistics_read");
    assert!(counted.keys < 100, "{}", counted.keys);

    let large = symbols("WHERE size > 10000 PROJECT COUNT(*)");
    let large = ask_at(engine, 0, &large, &one_pass).unwrap();
    assert_eq!(large.column("count"), [number(ROWS / 2)]);
    assert_eq!(large.path, "current_rows_read");

    let grouped =
        symbols("PROJECT file, COUNT(*), SUM(size) AS total GROUP BY file ORDER BY file LIMIT 2");
    let grouped = ask_at(engine, 0, &grouped, &one_pass).unwrap();
    assert_eq!(grouped.column("file"), [text("f00"), text("f01")]);
    assert_eq!(grouped.column("count"), [number(200), number(200)]);
    assert_eq!(
        grouped.column("total"),
        [number(1_990_200), number(1_990_400)]
    );

    // Every row in order needs its proof, which this budget has no room for:
    // refused before a page is read, without saying how many rows there are.
    let refused = ask_at(engine, 0, &symbols("PROJECT id ORDER BY size"), &keys(ROWS));
    let Err(Error::Budget(reason)) = refused else {
        panic!("{refused:?}");
    };
    assert!(reason.contains("every current row"), "{reason}");
    assert!(!reason.contains("20000"), "{reason}");
}

#[test]
fn a_statement_reads_the_pages_it_needs_of_a_large_table_in_memory() {
    large_table(&RrflowMxStore::new());
}

#[test]
fn a_statement_reads_the_pages_it_needs_of_a_large_table_on_disk() {
    let directory = tempfile::tempdir().unwrap();
    large_table(&RrflowKvStore::create_new(&directory.path().join("kv")).unwrap());
}

// ---- Every kind of change, at every time named in it ----------------------

fn task(id: &str, valid: (u64, Option<u64>), owner: Option<&str>, points: u64) -> RuntimeMutation {
    let mut values = vec![
        ("points", number(points)),
        ("done", RuntimeValue::Bool(points.is_multiple_of(2))),
        (
            "title",
            text(&format!(
                "{} the parser of {id}",
                if points > 3 { "Rewrite" } else { "Fix" }
            )),
        ),
    ];
    if let Some(owner) = owner {
        values.push(("owner", text(owner)));
    }
    record("task", id, valid, &values)
}

fn blocks(id: &str, from: &str, to: &str, start: u64, weight: u64) -> RuntimeMutation {
    RuntimeMutation::Relation {
        relation: RuntimeRelation {
            reference: RuntimeRef::new("blocks", id).unwrap(),
            from: RuntimeRef::new("task", from).unwrap(),
            to: RuntimeRef::new("task", to).unwrap(),
            valid_from: start,
            valid_to: None,
            properties: properties(&[("weight", number(weight))]),
        },
    }
}

/// Replacements, back-dated ones too, retirements, an identity written again
/// after its retirement, rows with an end and rows that start later.
fn seed_tasks<E: StorageEngine>(engine: &E) {
    let optional = RuntimePropertySchema::optional;
    let required = RuntimePropertySchema::required;
    let mut schema = RuntimeSchemaRegistry::empty(1, "tasks fixture");
    table(
        &mut schema,
        "task",
        &[
            ("owner", optional(RuntimeValueType::String)),
            ("points", required(RuntimeValueType::Unsigned)),
            ("done", required(RuntimeValueType::Bool)),
            ("title", required(RuntimeValueType::String)),
        ],
    );
    schema
        .define_relation_table(
            kind("blocks"),
            RuntimeRelationSchema {
                from: BTreeSet::from([kind("task")]),
                to: BTreeSet::from([kind("task")]),
                properties: BTreeMap::from([(
                    "weight".into(),
                    required(RuntimeValueType::Unsigned),
                )]),
                ..RuntimeRelationSchema::default()
            },
        )
        .unwrap();
    schema.tables.insert(
        kind("note"),
        RuntimeTableSchema::schemaless(RuntimeLogicalModel::Document),
    );
    commit(
        engine,
        1,
        vec![RuntimeMutation::Schema { registry: schema }],
    );
    commit(
        engine,
        10,
        vec![
            task("a", (10, None), Some("Ana"), 1),
            task("b", (10, None), Some("Bo"), 2),
            task("c", (10, None), None, 3),
            task("d", (10, None), Some("Ana"), 4),
            task("e", (10, None), Some("Cy"), 5),
            task("f", (10, None), None, 6),
            blocks("r1", "a", "b", 10, 1),
            blocks("r2", "c", "d", 10, 2),
            blocks("r3", "e", "f", 10, 3),
            record(
                "note",
                "n1",
                (10, None),
                &[("topic", text("lsm")), ("stars", number(2))],
            ),
            record("note", "n2", (10, None), &[("topic", text("wal"))]),
            record("note", "n3", (10, None), &[("topic", number(7))]),
            record("note", "n4", (10, None), &[("body", text("no topic"))]),
        ],
    );
    commit(
        engine,
        20,
        vec![
            task("b", (20, None), Some("Ana"), 7),
            task("c", (5, None), Some("Bo"), 8),
            record(
                "note",
                "n1",
                (20, None),
                &[("topic", text("lsm")), ("stars", number(5))],
            ),
        ],
    );
    commit(
        engine,
        30,
        vec![
            retire(RuntimeLogicalModel::GraphRelation, "blocks", "r2", 30),
            retire(RuntimeLogicalModel::Relational, "task", "d", 30),
        ],
    );
    commit(
        engine,
        40,
        vec![
            task("g", (50, Some(60)), Some("Bo"), 2),
            task("h", (5, Some(35)), None, 9),
            task("i", (10, Some(45)), Some("Cy"), 1),
        ],
    );
    commit(engine, 50, vec![task("d", (55, None), Some("Di"), 3)]);
}

/// Each moment something starts, ends or is retired, and the one before and
/// after it.
fn moments() -> Vec<u64> {
    [5, 10, 20, 30, 35, 40, 45, 50, 55, 60]
        .into_iter()
        .flat_map(|at| [at - 1, at, at + 1])
        .chain([1_000])
        .collect()
}

const TASKS: &[&str] = &[
    "PROJECT *",
    "PROJECT id, points LIMIT 3",
    "PROJECT id LIMIT 3 OFFSET 2",
    "PROJECT id, points ORDER BY id",
    "PROJECT id ORDER BY id DESC LIMIT 2",
    "WHERE points > 2 PROJECT id, points",
    "WHERE points > 2 PROJECT id LIMIT 2",
    "WHERE done = true OR owner = null PROJECT id, owner",
    "PROJECT id, points ORDER BY points DESC, id LIMIT 4",
    "PROJECT id ORDER BY owner ASC NULLS FIRST",
    "WHERE id >= \"b\" AND id < \"h\" PROJECT id, valid_from, valid_to",
    "WHERE id >= \"b\" AND id < \"h\" AND points > 2 PROJECT id LIMIT 1",
    "WHERE id = \"c\" PROJECT *",
    "WHERE id = \"d\" PROJECT *",
    "WHERE id = \"g\" PROJECT *",
    "WHERE id = \"nobody\" PROJECT *",
    "PROJECT COUNT(*)",
    "WHERE id > \"c\" PROJECT COUNT(*)",
    "WHERE points > 2 PROJECT COUNT(*)",
    "PROJECT COUNT(owner), SUM(points) AS total, MIN(points) AS least",
    "PROJECT owner, COUNT(*), AVG(points) AS mean GROUP BY owner ORDER BY owner",
    "PROJECT owner, COUNT(*) GROUP BY owner HAVING count > 1",
    "PROJECT COUNT(*) HAVING count > 100",
    "PROJECT id, points * 2 AS doubled ORDER BY doubled DESC LIMIT 3",
    "WHERE points * 2 > 5 PROJECT id, upper(owner) AS name",
    "WHERE lower(owner) = \"ana\" PROJECT id",
    "WHERE title MATCH \"rewrite parser\" PROJECT id, title",
    "WHERE title MATCH ALL \"rewrite parser\" AND points > 4 PROJECT id LIMIT 2",
    "WHERE title MATCH \"rewrite\" PROJECT COUNT(*)",
];

const BLOCKS: &[&str] = &[
    "PROJECT *",
    "PROJECT id, from_id, to_id LIMIT 2",
    "WHERE weight > 1 PROJECT id, weight ORDER BY weight DESC",
    "WHERE id > \"r1\" PROJECT id",
    "WHERE id = \"r2\" PROJECT *",
    "PROJECT COUNT(*), SUM(weight) AS total",
    "PROJECT COUNT(*)",
];

/// Empty columns aside: a row does not carry a column that only a row which
/// was not returned has.
fn held(rows: &[QueryRow]) -> Vec<QueryRow> {
    rows.iter()
        .cloned()
        .map(|mut row| {
            row.values.retain(|_, value| *value != RuntimeValue::Null);
            row
        })
        .collect()
}

fn every_moment<E: StorageEngine>(engine: &E) {
    seed_tasks(engine);
    for at in moments() {
        for (source, clauses, retired) in
            [("record:task", TASKS, 30), ("relation:blocks", BLOCKS, 30)]
        {
            for clause in clauses {
                let statement = format!("FROM {source} AT VALID {at} KNOWN HEAD {clause}");
                let answer = ask(engine, &statement);
                assert_eq!(answer.rows, by_versions(engine, &statement), "{statement}");
                // From the newest retirement on, no statement about the whole
                // table reads its versions.
                let addressed = clause.contains("id = ") || clause.contains("id > ");
                if at >= retired && !addressed {
                    assert!(
                        answer.path.starts_with("current_")
                            || answer.path == "table_statistics_read",
                        "{statement}: {}",
                        answer.path
                    );
                }
            }
        }
        // `topic` is declared nowhere and holds words in one row and a number
        // in another.
        for clause in [
            "PROJECT *",
            "PROJECT id, topic LIMIT 2",
            "PROJECT id, coalesce(topic, \"none\") AS shown",
            "PROJECT topic, COUNT(*) GROUP BY topic",
            "PROJECT coalesce(stars, 0) AS given, COUNT(*) GROUP BY given",
        ] {
            let statement = format!("FROM record:note AT VALID {at} KNOWN HEAD {clause}");
            let answer = ask(engine, &statement);
            assert_eq!(
                held(&answer.rows),
                held(&by_versions(engine, &statement)),
                "{statement}"
            );
        }
    }
    let counted = ask(
        engine,
        "FROM record:task AT VALID 60 KNOWN HEAD PROJECT COUNT(*)",
    );
    assert_eq!(counted.path, "table_statistics_read");
    assert_eq!(counted.column("count"), [number(6)]);
    // One row still ends after this time, so the kept number is not the count.
    let passed = ask(
        engine,
        "FROM record:task AT VALID 59 KNOWN HEAD PROJECT COUNT(*)",
    );
    assert_eq!(passed.path, "current_rows_read");
    assert_eq!(passed.column("count"), [number(7)]);
}

#[test]
fn the_current_rows_answer_as_the_versions_do_at_every_moment() {
    on_both_stores!(every_moment);
}

// ---- Names, text, the clock, materialized indexes -------------------------

/// A property named like a built-in column is read as the built-in, whose
/// value the row carries.
fn shadowed_names<E: StorageEngine>(engine: &E) {
    let mut schema = RuntimeSchemaRegistry::empty(1, "shadowed names fixture");
    table(
        &mut schema,
        "ticket",
        &[
            (
                "id",
                RuntimePropertySchema::optional(RuntimeValueType::Unsigned),
            ),
            (
                "valid_from",
                RuntimePropertySchema::optional(RuntimeValueType::String),
            ),
        ],
    );
    let ticket = |id: &str, start| {
        record(
            "ticket",
            id,
            (start, None),
            &[("id", number(7)), ("valid_from", text("monday"))],
        )
    };
    commit(
        engine,
        1,
        vec![
            RuntimeMutation::Schema { registry: schema },
            ticket("t1", 30),
            ticket("t2", 20),
        ],
    );
    for (clauses, expected) in [
        ("PROJECT id, valid_from", vec!["t1", "t2"]),
        ("WHERE id = \"t2\" PROJECT id, valid_from", vec!["t2"]),
        ("WHERE valid_from < 25 PROJECT id, valid_from", vec!["t2"]),
        (
            "PROJECT id, valid_from ORDER BY valid_from",
            vec!["t2", "t1"],
        ),
    ] {
        let answer = ask(
            engine,
            &format!("FROM record:ticket AT VALID 100 KNOWN HEAD {clauses}"),
        );
        assert_eq!(answer.ids(), expected, "{clauses}");
    }
}

#[test]
fn a_property_named_like_a_built_in_column_does_not_hide_it() {
    on_both_stores!(shadowed_names);
}

fn index<E: StorageEngine>(engine: &E, at: u64, definition: IndexDefinition, build: Option<u64>) {
    let repository = IndexCatalogueRepository::new(engine, scope());
    let context = |action: &str| IndexMutationContext {
        at,
        actor: "operator:test".into(),
        request_id: format!("request-{action}-{}", definition.id),
        operation_id: format!("operation-{action}-{}", definition.id),
    };
    let catalog = Catalog::capture_for_sources(
        engine,
        &scope(),
        &[],
        RuntimeReadBudget::new(1_000).unwrap(),
    )
    .unwrap();
    repository
        .create(&context("create"), &catalog, definition.clone())
        .unwrap();
    if let Some(valid_at) = build {
        repository
            .build(
                &context("build"),
                &definition.id,
                valid_at,
                &ExecutionBudget::default(),
            )
            .unwrap();
    }
}

fn documents(count: u64, start: u64) -> Vec<RuntimeMutation> {
    (0..count)
        .map(|row| {
            let words = if row % 10 == 0 {
                "parse a page"
            } else {
                "write a page"
            };
            record(
                "document",
                &format!("d{row:03}"),
                (start, None),
                &[
                    ("body", text(&format!("{words} at {start}"))),
                    ("row", number(row)),
                ],
            )
        })
        .collect()
}

fn seed_documents<E: StorageEngine>(engine: &E) {
    let mut schema = RuntimeSchemaRegistry::empty(1, "documents fixture");
    table(
        &mut schema,
        "document",
        &[
            (
                "body",
                RuntimePropertySchema::required(RuntimeValueType::String),
            ),
            (
                "row",
                RuntimePropertySchema::required(RuntimeValueType::Unsigned),
            ),
        ],
    );
    commit(
        engine,
        1,
        vec![RuntimeMutation::Schema { registry: schema }],
    );
    for start in [10, 20, 30] {
        commit(engine, start, documents(200, start));
    }
}

/// A caller whose clock is a moment behind the newest row: the text index
/// cannot answer, and the statement still costs the table and not its history.
fn just_behind<E: StorageEngine>(engine: &E) {
    seed_documents(engine);
    index(
        engine,
        30,
        IndexDefinition {
            id: ProjectionId::new("document-body").unwrap(),
            source: Source::Record {
                kind: kind("document"),
            },
            fields: vec!["body".into()],
            unique: false,
            kind: IndexKind::Bm25 {
                config: Bm25Config::default(),
            },
            filters: Vec::new(),
        },
        None,
    );
    commit(engine, 40, documents(1, 40));
    let statement = |at: u64| {
        format!("FROM record:document AT VALID {at} KNOWN HEAD WHERE body MATCH \"parse\" PROJECT id, body LIMIT 3")
    };
    let now = ask(engine, &statement(40));
    assert_eq!(now.path, "commit_index:document-body");
    let behind = ask_at(engine, 0, &statement(39), &keys(600)).unwrap();
    assert_eq!(behind.path, "current_rows_read");
    assert_eq!(behind.ids(), ["d000", "d010", "d020"]);
    assert_eq!(behind.column("body")[0], text("parse a page at 30"));
    assert_eq!(behind.rows, by_versions(engine, &statement(39)));
}

#[test]
fn a_text_match_just_behind_the_newest_row_reads_the_current_rows() {
    on_both_stores!(just_behind);
}

/// `NOW` is the engine's clock: one moment for a statement and the statements
/// inside it.
fn now_is_one_moment<E: StorageEngine>(engine: &E) {
    seed_tasks(engine);
    let statement = "FROM record:task AT VALID NOW KNOWN HEAD WHERE id IN (FROM relation:blocks AT VALID NOW KNOWN HEAD PROJECT to_id) PROJECT id, valid_from";
    for (now, expected) in [
        (25, vec!["b", "d", "f"]),
        (30, vec!["b", "f"]),
        (60, vec!["b", "f"]),
    ] {
        let answer = ask_at(engine, now, statement, &ExecutionBudget::default()).unwrap();
        assert_eq!(answer.ids(), expected, "{now}");
        assert_eq!(answer.valid_at, now);
    }
    let query = parse("FROM record:task AT VALID NOW KNOWN HEAD PROJECT id").unwrap();
    assert_eq!(
        query.canonical(),
        parse("from record:task at valid now known head project id")
            .unwrap()
            .canonical()
    );
    let live = poll_live_query(
        engine,
        &scope(),
        &query,
        &Parameters::new(),
        0,
        None,
        &LiveQueryBudget::default(),
    );
    assert!(
        matches!(&live, Err(Error::Binding(reason)) if reason.contains("NOW")),
        "{live:?}"
    );
}

#[test]
fn now_is_one_moment_for_a_statement_and_no_moment_for_a_live_query() {
    on_both_stores!(now_is_one_moment);
}

/// A view built once answers for every later moment until its table changes.
/// Whether it may is decided from what commits keep about the table.
fn materialized<E: StorageEngine>(engine: &E) {
    seed_documents(engine);
    index(
        engine,
        40,
        IndexDefinition {
            id: ProjectionId::new("first-documents").unwrap(),
            source: Source::Record {
                kind: kind("document"),
            },
            fields: vec!["row".into()],
            unique: false,
            kind: IndexKind::MaterializedView,
            filters: parse("FROM record:document AT VALID 1 KNOWN HEAD WHERE row < 3")
                .unwrap()
                .filters,
        },
        Some(40),
    );
    let statement = |at: &str| {
        format!(
            "FROM record:document AT VALID {at} KNOWN HEAD WHERE row < 3 PROJECT id, row LIMIT 2"
        )
    };
    let small = keys(300);
    for at in ["40", "41", "NOW"] {
        let fresh = ask_at(engine, 5_000, &statement(at), &small).unwrap();
        assert_eq!(fresh.path, "index:first-documents", "{at}");
        assert_eq!(fresh.ids(), ["d000", "d001"]);
        for read in [
            RuntimeReadAccessPath::RecordVersions,
            RuntimeReadAccessPath::CurrentRecords,
        ] {
            assert!(!fresh.reads.contains(&read), "{at}: {read:?}");
        }
    }
    // Before the newest row started the view is not what was visible.
    let earlier = ask_at(engine, 0, &statement("25"), &small).unwrap();
    assert_eq!(earlier.path, "current_rows_read");
    commit(
        engine,
        50,
        vec![record(
            "document",
            "d000",
            (50, None),
            &[("body", text("moved")), ("row", number(900))],
        )],
    );
    for at in ["40", "NOW"] {
        let stale = ask_at(engine, 5_000, &statement(at), &small).unwrap();
        assert_eq!(stale.path, "current_rows_read", "{at}");
        let expected = if at == "40" {
            ["d000", "d001"]
        } else {
            ["d001", "d002"]
        };
        assert_eq!(stale.ids(), expected, "{at}");
    }
}

#[test]
fn a_materialized_view_answers_later_moments_until_its_table_changes() {
    on_both_stores!(materialized);
}

/// The row and byte limits hold while rows are returned, not only at the end.
fn limits<E: StorageEngine>(engine: &E) {
    seed_documents(engine);
    let statement = "FROM record:document AT VALID 100 KNOWN HEAD PROJECT *";
    let few = ExecutionBudget {
        max_rows: 7,
        ..keys(2_000)
    };
    let few = ask_at(engine, 0, statement, &few).unwrap();
    assert_eq!((few.rows.len(), few.truncated), (7, true));
    let small = ExecutionBudget {
        max_output_bytes: 1_000,
        ..ExecutionBudget::default()
    };
    let small = ask_at(engine, 0, statement, &small).unwrap();
    assert!(small.truncated && !small.rows.is_empty() && small.rows.len() < 10);
    let whole = ask(engine, statement);
    assert_eq!((whole.rows.len(), whole.truncated), (200, false));
    assert_eq!(whole.rows, by_versions(engine, statement));
    let input = ExecutionBudget {
        max_input_rows: 150,
        ..ExecutionBudget::default()
    };
    for clauses in ["PROJECT SUM(row) AS total", "PROJECT id ORDER BY row"] {
        let statement = format!("FROM record:document AT VALID 100 KNOWN HEAD {clauses}");
        let refused = ask_at(engine, 0, &statement, &input);
        assert!(matches!(refused, Err(Error::Budget(_))), "{refused:?}");
    }
}

#[test]
fn row_byte_and_input_limits_hold_over_the_current_rows() {
    on_both_stores!(limits);
}
