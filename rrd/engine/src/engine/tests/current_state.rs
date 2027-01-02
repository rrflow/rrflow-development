//! Statements about the newest state on the running engine: each reads one
//! snapshot, whatever other sessions commit meanwhile, and the schema read
//! gives each table's rows without counting them.
use super::*;
use rrd_contract::{
    DataReference, DataSchema, DataTable, DataTableFamily, ExecuteQuery, QueryBudget, QueryResult,
    QueryValue, ReadDataSchema, SessionLease,
};
use rrflow_core::{
    ProjectionId, RuntimeCommit, RuntimeMutation, RuntimeRecord, RuntimeRef, RuntimeType,
    RuntimeValue, ScopeId,
};
use rrflow_kv::{Repositories, RuntimeReadBudget, SnapshotStore};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

const SCHEMA: &str = "TABLE note document (ordinal unsigned REQUIRED);\n\
                      TABLE follows graph_relation SCHEMALESS;";

fn session(engine: &RrdEngine, name: &str) -> SessionLease {
    engine
        .create_session(&session_request(9_000, 4), &id(name), 1_000, name, name)
        .unwrap()
}

fn commit(
    engine: &RrdEngine,
    lease: &SessionLease,
    name: &str,
    mutations: Vec<TransactionMutation>,
) {
    let transaction = engine
        .begin_transaction(
            &lease.session_id,
            &lease.token,
            &BeginTransaction {
                scope: CanonicalId::new("data").unwrap(),
                timeout_ms: 1_000,
            },
            &mutation_context(&id(&format!("begin-{name}")), name, name),
            1_100,
        )
        .unwrap();
    engine
        .commit_transaction(
            &lease.session_id,
            &lease.token,
            &transaction.transaction_id,
            &id(&format!("commit-{name}")),
            &CommitTransaction {
                operation_sha256: rrd_contract::transaction_operation_sha256(&mutations),
                mutations,
            },
            1_100,
            name,
            name,
        )
        .unwrap();
}

fn install_schema(engine: &RrdEngine, lease: &SessionLease) {
    let schema = DataSchema {
        revision: 1,
        migration: "install notes".into(),
        statements: SCHEMA.into(),
    };
    commit(
        engine,
        lease,
        "schema",
        vec![TransactionMutation::PutSchema { schema }],
    );
}

fn reference(kind: &str, name: &str) -> DataReference {
    DataReference {
        kind: CanonicalId::new(kind).unwrap(),
        id: CanonicalId::new(name).unwrap(),
    }
}

fn note(ordinal: u64, valid_from: u64) -> TransactionMutation {
    TransactionMutation::PutRecord {
        reference: reference("note", &format!("note-{ordinal:05}")),
        valid_from,
        valid_to: None,
        properties: BTreeMap::from([("ordinal".into(), QueryValue::Unsigned(ordinal))]),
    }
}

fn ask(engine: &RrdEngine, lease: &SessionLease, query: &str) -> crate::Result<QueryResult> {
    engine.execute_query(
        &lease.session_id,
        &lease.token,
        &ExecuteQuery {
            scope: format!("instance:{}", instance()),
            query: query.into(),
            parameters: BTreeMap::new(),
            budget: QueryBudget::default(),
        },
        1_200,
        "ask",
        "ask",
    )
}

fn path(result: &QueryResult) -> &str {
    let selected = result.plan.candidates.iter().filter(|path| path.selected);
    let names = selected.map(|path| path.name.as_str()).collect::<Vec<_>>();
    assert_eq!(names.len(), 1, "{names:?}");
    names[0]
}

/// Ends the writer also when an assertion beside it fails.
struct StopOnDrop<'a>(&'a AtomicBool);

impl Drop for StopOnDrop<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[test]
fn every_statement_answers_from_the_path_it_planned_while_another_session_commits() {
    let (_root, engine) = isolated_engine();
    let writer = session(&engine, "writer");
    let reader = session(&engine, "reader");
    install_schema(&engine, &writer);
    commit(&engine, &writer, "first", vec![note(0, 1_100)]);

    let stop = AtomicBool::new(false);
    let (mut counted, mut known_at, mut moved) = (0, 0, 0);
    std::thread::scope(|threads| {
        let committing = threads.spawn(|| {
            let mut ordinal = 1;
            while !stop.load(Ordering::Relaxed) {
                commit(
                    &engine,
                    &writer,
                    &format!("note-{ordinal}"),
                    vec![note(ordinal, 1_100 + ordinal)],
                );
                ordinal += 1;
            }
            ordinal
        });
        let stop_writer = StopOnDrop(&stop);
        for turn in 0..200 {
            let (query, planned) = [
                ("PROJECT COUNT(*)", "table_statistics_read"),
                ("LIMIT 5", "current_rows_read"),
                ("WHERE ordinal = 0", "current_rows_read"),
                (
                    "PROJECT ordinal ORDER BY ordinal DESC LIMIT 1",
                    "current_rows_read",
                ),
            ][turn % 4];
            let result = ask(
                &engine,
                &reader,
                &format!("FROM record:note AT VALID NOW KNOWN HEAD {query}"),
            )
            .unwrap_or_else(|error| panic!("turn {turn}, {query}: {error}"));
            assert_eq!(path(&result), planned, "turn {turn}, {query}");
            assert!(result.known_at_cursor >= known_at, "turn {turn}");
            assert!(result.valid_at > 1_200, "NOW is the engine's own time");
            moved += u64::from(result.known_at_cursor > known_at);
            known_at = result.known_at_cursor;
            if planned == "table_statistics_read" {
                let QueryValue::Unsigned(rows) = result.rows[0].values["count"] else {
                    panic!("{:?}", result.rows);
                };
                assert!(
                    rows > counted || (rows == counted && counted > 0),
                    "turn {turn}"
                );
                counted = rows;
            }
        }
        drop(stop_writer);
        assert!(committing.join().unwrap() > 1);
    });
    assert!(moved > 1, "no commit came between two statements");
}

#[test]
fn an_index_over_twenty_thousand_rows_is_made_without_reading_them() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "index");
    install_schema(&engine, &lease);
    let scope = ScopeId::new(format!("instance:{}", instance())).unwrap();
    for page in 0..4_u64 {
        let mutations = (page * 5_000..(page + 1) * 5_000)
            .map(|ordinal| RuntimeMutation::Record {
                record: RuntimeRecord {
                    reference: RuntimeRef::new("note", format!("note-{ordinal:05}")).unwrap(),
                    valid_from: 1_100,
                    valid_to: None,
                    properties: [("ordinal".into(), RuntimeValue::Unsigned(ordinal))].into(),
                },
            })
            .collect();
        engine
            .storage
            .runtime()
            .commit(&RuntimeCommit {
                scope: scope.clone(),
                at: 1_100,
                actor: "test".into(),
                expected_cursor: engine.storage.runtime().cursor().unwrap(),
                mutations,
            })
            .unwrap();
    }
    // As loading a project makes its indexes: from the schema and what commits
    // kept about the table, not from its rows.
    let source = rrflow_ql::Source::Record {
        kind: RuntimeType::new("note").unwrap(),
    };
    let catalogue = rrflow_ql::Catalog::capture_for_index(
        &SnapshotStore::capture(&engine.storage).unwrap(),
        &scope,
        &source,
        RuntimeReadBudget::new(QueryBudget::default().max_storage_keys).unwrap(),
    )
    .unwrap();
    assert!(
        catalogue.read_evidence.keys_examined < 64,
        "{:?}",
        catalogue.read_evidence
    );
    rrflow_ql::IndexCatalogueRepository::new(&engine.storage, scope)
        .create(
            &rrflow_ql::IndexMutationContext {
                at: 1_200,
                actor: "test".into(),
                request_id: "index".into(),
                operation_id: "index".into(),
            },
            &catalogue,
            rrflow_ql::IndexDefinition {
                id: ProjectionId::new("note-ordinal").unwrap(),
                source,
                fields: vec!["ordinal".into()],
                unique: false,
                kind: rrflow_ql::IndexKind::Scalar,
                filters: Vec::new(),
            },
        )
        .unwrap();
    let found = ask(
        &engine,
        &lease,
        "FROM record:note AT VALID NOW KNOWN HEAD WHERE ordinal = 19999",
    )
    .unwrap();
    assert_eq!(path(&found), "commit_index:note-ordinal");
    assert_eq!(found.rows[0].identity, "record:note:note-19999");
}

#[test]
fn the_schema_read_gives_the_rows_of_each_table_and_since_when_they_hold() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "schema");
    install_schema(&engine, &lease);
    let read = || {
        engine
            .read_data_schema(
                &lease.session_id,
                &lease.token,
                &ReadDataSchema {
                    scope: format!("instance:{}", instance()),
                    max_storage_keys: 256,
                },
                1_200,
                "schema",
                "schema",
            )
            .unwrap()
    };
    assert_eq!(read().tables, []);

    commit(
        &engine,
        &lease,
        "rows",
        vec![
            note(1, 1_110),
            note(2, 1_120),
            note(3, 1_130),
            TransactionMutation::PutRelation {
                reference: reference("follows", "one-two"),
                from: reference("note", "note-00001"),
                to: reference("note", "note-00002"),
                valid_from: 1_140,
                valid_to: None,
                properties: BTreeMap::new(),
            },
        ],
    );
    commit(
        &engine,
        &lease,
        "retire",
        vec![TransactionMutation::RetireData {
            model: rrd_contract::DataLogicalModel::Document,
            target: rrd_contract::DataTarget::Reference {
                reference: reference("note", "note-00003"),
            },
            effective_at: 1_150,
        }],
    );
    let snapshot = read();
    snapshot.validate().unwrap();
    let numbers = |table: &DataTable| {
        (
            table.family,
            table.kind.clone(),
            table.rows,
            table.exact_from,
        )
    };
    assert_eq!(
        snapshot.tables.iter().map(numbers).collect::<Vec<_>>(),
        [
            (DataTableFamily::Record, "note".into(), 2, 1_150),
            (DataTableFamily::Relation, "follows".into(), 1, 1_140),
        ]
    );
    assert!(snapshot.tables.iter().all(|table| table.bytes > 0));
    assert_eq!(
        snapshot.tables[0].changed_at_cursor,
        snapshot.known_at_cursor
    );
    let count = ask(
        &engine,
        &lease,
        "FROM record:note AT VALID NOW KNOWN HEAD PROJECT COUNT(*)",
    )
    .unwrap();
    assert_eq!(count.rows[0].values["count"], QueryValue::Unsigned(2));
}
