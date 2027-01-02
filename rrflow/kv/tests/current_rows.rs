//! A table read through its current copies: page by page in the order of its
//! identifiers, with every key counted, and each row proven by its newest
//! version however long its history is.
use rrflow_core::{
    ReadStamp, RuntimeCommit, RuntimeDataSnapshot, RuntimeId, RuntimeLogicalModel, RuntimeMutation,
    RuntimePropertySchema, RuntimeRecord, RuntimeRecordSchema, RuntimeRef, RuntimeRetirement,
    RuntimeSchemaRegistry, RuntimeType, RuntimeValue, RuntimeValueType, ScopeId,
};
use rrflow_kv::{
    CurrentRow, CurrentRows, CurrentScan, CurrentTable, Error, Repositories, RrflowKvStore,
    RuntimeReadAccessPath, RuntimeReadBudget, RuntimeReadEvidence, RuntimeVersionedRead,
    RuntimeVersionedSource, SnapshotStore, StorageEngine,
};
use rrflow_mx::RrflowMxStore;
use rrflow_tx::Durability;
use std::collections::BTreeMap;
use std::ops::Bound::{self, Excluded, Included, Unbounded};

fn scope() -> ScopeId {
    ScopeId::new("project:current-rows").unwrap()
}

fn kind(name: &str) -> RuntimeType {
    RuntimeType::new(name).unwrap()
}

/// Runs one case on the store in memory and on the store on disk.
fn on_both_stores(case: impl Fn(&dyn StorageEngine)) {
    case(&RrflowMxStore::new());
    let directory = tempfile::tempdir().unwrap();
    case(&RrflowKvStore::create_new(&directory.path().join("kv")).unwrap());
}

fn commit(engine: &dyn StorageEngine, mutations: Vec<RuntimeMutation>) {
    let cursor = engine.runtime().cursor().unwrap();
    engine
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope(),
            at: cursor + 1,
            actor: "test:current-rows".into(),
            expected_cursor: cursor,
            mutations,
        })
        .unwrap();
}

/// A table of notes between two whose names stand right beside it.
fn define_tables(engine: &dyn StorageEngine) {
    let mut schema = RuntimeSchemaRegistry::empty(1, "current rows fixture");
    for table in ["not", "note", "note-archive"] {
        schema
            .define_record_table(
                kind(table),
                RuntimeLogicalModel::Document,
                RuntimeRecordSchema {
                    properties: BTreeMap::from([(
                        "word".into(),
                        RuntimePropertySchema::required(RuntimeValueType::String),
                    )]),
                    ..RuntimeRecordSchema::default()
                },
            )
            .unwrap();
    }
    commit(engine, vec![RuntimeMutation::Schema { registry: schema }]);
}

fn record(table: &str, id: &str, word: &str, start: u64, end: Option<u64>) -> RuntimeRecord {
    RuntimeRecord {
        reference: RuntimeRef::new(table, id).unwrap(),
        valid_from: start,
        valid_to: end,
        properties: BTreeMap::from([("word".into(), RuntimeValue::String(word.into()))]),
    }
}

fn note(id: &str, word: &str, start: u64, end: Option<u64>) -> RuntimeMutation {
    RuntimeMutation::Record {
        record: record("note", id, word, start, end),
    }
}

fn retire(id: &str, at: u64) -> RuntimeMutation {
    RuntimeMutation::Retire {
        retirement: RuntimeRetirement {
            model: RuntimeLogicalModel::Document,
            reference: RuntimeRef::new("note", id).unwrap(),
            effective_at: at,
        },
    }
}

fn head(engine: &dyn StorageEngine) -> ReadStamp {
    engine.runtime().read_stamp(&scope()).unwrap()
}

fn budget(keys: u64) -> RuntimeReadBudget {
    RuntimeReadBudget::new(keys).unwrap()
}

fn notes_between(lower: Bound<&str>, upper: Bound<&str>, valid_at: u64) -> CurrentScan {
    let id = |bound: Bound<&str>| bound.map(|id| RuntimeId::new(id).unwrap());
    CurrentScan {
        table: CurrentTable::Records(kind("note")),
        lower: id(lower),
        upper: id(upper),
        valid_at,
    }
}

fn every_note(valid_at: u64) -> CurrentScan {
    notes_between(Unbounded, Unbounded, valid_at)
}

/// A row as its identifier and its word.
fn shown(row: &CurrentRow) -> (String, String) {
    let CurrentRow::Record(record) = row else {
        panic!("a note is a record");
    };
    let Some(RuntimeValue::String(word)) = record.properties.get("word") else {
        panic!("a note has a word");
    };
    (record.reference.id.to_string(), word.clone())
}

fn pages(rows: &mut CurrentRows<'_>, size: usize) -> Result<Vec<Vec<(String, String)>>, Error> {
    let mut pages = Vec::new();
    loop {
        let page = rows.page(size)?;
        if page.is_empty() {
            return Ok(pages);
        }
        assert!(page.len() <= size);
        pages.push(page.iter().map(shown).collect());
    }
}

/// Every row of a pass, read in pages of two.
fn rows(engine: &dyn StorageEngine, scan: CurrentScan) -> Result<Vec<(String, String)>, Error> {
    let mut rows = engine
        .runtime()
        .read_current(&head(engine), scan, budget(10_000))?;
    Ok(pages(&mut rows, 2)?.concat())
}

fn owned(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter()
        .map(|(id, word)| (id.to_string(), word.to_string()))
        .collect()
}

fn keys_of(evidence: &RuntimeReadEvidence, path: RuntimeReadAccessPath) -> u64 {
    evidence
        .paths
        .iter()
        .find(|counted| counted.path == path)
        .map_or(0, |counted| counted.keys_examined)
}

/// The newest version of one note, as a caller reads a row it returns.
fn proven(
    engine: &dyn StorageEngine,
    id: &str,
    valid_at: u64,
) -> Result<RuntimeVersionedRead, Error> {
    engine.runtime().read_versioned(
        &head(engine),
        &[RuntimeVersionedSource::Current {
            model: RuntimeLogicalModel::Document,
            reference: RuntimeRef::new("note", id).unwrap(),
            valid_at,
        }],
        budget(10_000),
    )
}

/// What a proven read shows at its valid time.
fn proven_word(engine: &dyn StorageEngine, id: &str, valid_at: u64) -> Option<String> {
    let read = proven(engine, id, valid_at).unwrap();
    let schema = engine.runtime().schema(&scope()).unwrap().unwrap();
    let snapshot = RuntimeDataSnapshot::from_changes(
        &read.changes,
        &schema,
        scope(),
        valid_at,
        read.read.commit_cursor,
    )
    .unwrap();
    assert!(snapshot.records.len() <= 1);
    snapshot
        .records
        .into_iter()
        .next()
        .map(|visible| shown(&CurrentRow::Record(visible.value)).1)
}

#[test]
fn a_table_is_read_page_by_page_in_the_order_of_its_identifiers() {
    on_both_stores(|engine| {
        define_tables(engine);
        let id = |number: usize| format!("n{number:04}");
        commit(
            engine,
            (0..300)
                .rev()
                .map(|number| note(&id(number), "one", 100, None))
                .collect(),
        );
        for neighbour in ["not", "note-archive"] {
            commit(
                engine,
                vec![RuntimeMutation::Record {
                    record: record(neighbour, "n0000", "other", 100, None),
                }],
            );
        }
        let read = head(engine);
        let open = |scan, keys| {
            engine
                .runtime()
                .read_current(&read, scan, budget(keys))
                .unwrap()
        };
        let ids = |pages: Vec<Vec<(String, String)>>| {
            pages
                .concat()
                .into_iter()
                .map(|(id, _)| id)
                .collect::<Vec<_>>()
        };

        let mut rows = open(every_note(100), 1_000);
        let read_pages = pages(&mut rows, 64).unwrap();
        assert_eq!(read_pages.len(), 5);
        assert_eq!(ids(read_pages), (0..300).map(id).collect::<Vec<_>>());
        let evidence = rows.finish().unwrap();
        assert_eq!(
            keys_of(&evidence, RuntimeReadAccessPath::CurrentRecords),
            300
        );
        assert_eq!(
            keys_of(&evidence, RuntimeReadAccessPath::TableStatistics),
            1
        );
        assert_eq!(keys_of(&evidence, RuntimeReadAccessPath::RecordVersions), 0);

        for (lower, upper, expected) in [
            (Excluded("n0100"), Unbounded, 101..300),
            (Included("n0100"), Excluded("n0110"), 100..110),
            (Unbounded, Included("n0002"), 0..3),
            (Excluded("n0100"), Excluded("n0101"), 0..0),
            (Excluded("n0299"), Unbounded, 0..0),
        ] {
            let mut rows = open(notes_between(lower, upper, 100), 1_000);
            assert_eq!(
                ids(pages(&mut rows, 64).unwrap()),
                expected.map(id).collect::<Vec<_>>()
            );
        }

        // A reader that has enough stops, and pays for what it read.
        let mut rows = open(every_note(100), 1_000);
        assert_eq!(rows.page(64).unwrap().len(), 64);
        let evidence = rows.finish().unwrap();
        assert_eq!(
            keys_of(&evidence, RuntimeReadAccessPath::CurrentRecords),
            64
        );
        assert!(evidence.keys_examined < 80, "{evidence:?}");

        let mut rows = open(every_note(100), 40);
        assert!(matches!(
            rows.page(64),
            Err(Error::RuntimeReadBudgetExceeded {
                limit: 40,
                observed: 41
            })
        ));
    });
}

#[test]
fn a_row_with_a_thousand_versions_is_proven_by_one_of_them() {
    on_both_stores(|engine| {
        define_tables(engine);
        for number in 0..1_000 {
            let word = format!("word-{number}");
            commit(engine, vec![note("old", &word, 100 + number, None)]);
        }
        for (word, start) in [("first", 100), ("second", 200)] {
            commit(engine, vec![note("young", word, start, None)]);
        }
        let mut proofs = Vec::new();
        for (id, word) in [("old", "word-999"), ("young", "second")] {
            assert_eq!(proven_word(engine, id, 5_000).as_deref(), Some(word));
            let read = proven(engine, id, 5_000).unwrap();
            assert_eq!(read.changes.len(), 1);
            let keys = |path| keys_of(&read.evidence, path);
            assert_eq!(keys(RuntimeReadAccessPath::CurrentRecords), 1);
            assert_eq!(keys(RuntimeReadAccessPath::RecordVersions), 1);
            proofs.push(keys(RuntimeReadAccessPath::AccumulatorProof));
        }
        // The proof grows with the whole store's history, not with the row's.
        assert!(proofs.iter().all(|keys| *keys <= 24), "{proofs:?}");
    });
}

#[test]
fn a_row_that_starts_later_is_answered_from_its_history() {
    on_both_stores(|engine| {
        define_tables(engine);
        commit(
            engine,
            vec![
                note("a", "one", 100, None),
                note("c", "three", 100, None),
                note("lease", "four", 100, Some(400)),
            ],
        );
        commit(
            engine,
            vec![note("a", "two", 900, None), note("b", "later", 900, None)],
        );
        // Written last, and it starts before the version it replaces.
        commit(engine, vec![note("c", "back", 50, None)]);

        let cases: [(u64, &[(&str, &str)]); 5] = [
            (60, &[("c", "back")]),
            (300, &[("a", "one"), ("c", "back"), ("lease", "four")]),
            (400, &[("a", "one"), ("c", "back")]),
            (899, &[("a", "one"), ("c", "back")]),
            (900, &[("a", "two"), ("b", "later"), ("c", "back")]),
        ];
        for (valid_at, expected) in cases {
            assert_eq!(rows(engine, every_note(valid_at)).unwrap(), owned(expected));
            for id in ["a", "b", "c", "lease", "never-written"] {
                let word = expected
                    .iter()
                    .find(|(shown, _)| *shown == id)
                    .map(|(_, word)| *word);
                assert_eq!(
                    proven_word(engine, id, valid_at).as_deref(),
                    word,
                    "{id} at {valid_at}"
                );
            }
        }
    });
}

#[test]
fn current_copies_answer_only_where_they_decide() {
    on_both_stores(|engine| {
        define_tables(engine);
        commit(
            engine,
            vec![note("a", "one", 100, None), note("b", "one", 100, None)],
        );
        let before = head(engine);
        commit(engine, vec![retire("b", 600)]);

        // Before the retirement "b" is visible and no copy says so.
        assert!(rows(engine, every_note(599)).is_err());
        assert_eq!(
            rows(engine, every_note(600)).unwrap(),
            owned(&[("a", "one")])
        );
        assert_eq!(proven_word(engine, "b", 599).as_deref(), Some("one"));
        assert_eq!(proven_word(engine, "b", 600), None);

        // A stamp behind the newest state is refused, whatever it asks for.
        let behind = |refused: Result<(), Error>| {
            assert!(
                matches!(
                    refused,
                    Err(Error::RuntimeConflict {
                        expected: 3,
                        actual: 4
                    })
                ),
                "{refused:?}"
            );
        };
        let runtime = engine.runtime();
        behind(
            runtime
                .read_current(&before, every_note(600), budget(100))
                .map(|_| ()),
        );
        behind(
            runtime
                .read_versioned(
                    &before,
                    &[RuntimeVersionedSource::Current {
                        model: RuntimeLogicalModel::Document,
                        reference: RuntimeRef::new("note", "a").unwrap(),
                        valid_at: 600,
                    }],
                    budget(100),
                )
                .map(|_| ()),
        );
        let table = CurrentTable::Records(kind("note"));
        let kept = |read: &ReadStamp| {
            runtime
                .read_versioned_with_table(
                    read,
                    &[RuntimeVersionedSource::Schema],
                    &table,
                    budget(100),
                )
                .unwrap()
                .1
        };
        assert_eq!(kept(&before), None);
        assert_eq!(kept(&head(engine)).unwrap().rows, 1);
    });
}

#[test]
fn a_captured_snapshot_keeps_its_rows_while_others_commit() {
    on_both_stores(|engine| {
        define_tables(engine);
        commit(
            engine,
            (0..6)
                .map(|number| note(&format!("n{number}"), "one", 100, None))
                .collect(),
        );
        let snapshot = SnapshotStore::capture(engine).unwrap();
        let read = head(&snapshot);
        let mut open = snapshot
            .runtime()
            .read_current(&read, every_note(700), budget(1_000))
            .unwrap();
        let first = open.page(2).unwrap();
        commit(
            engine,
            vec![note("n3", "two", 700, None), retire("n4", 700)],
        );

        // Another read of the same snapshot stands between two pages.
        assert_eq!(proven_word(&snapshot, "n3", 700).as_deref(), Some("one"));
        let rest = pages(&mut open, 2).unwrap().concat();
        let all = first.iter().map(shown).chain(rest).collect::<Vec<_>>();
        assert_eq!(all.len(), 6);
        assert!(all.iter().all(|(_, word)| word == "one"), "{all:?}");
        assert!(matches!(
            engine
                .runtime()
                .read_current(&read, every_note(700), budget(1_000)),
            Err(Error::RuntimeConflict { .. })
        ));
    });
}

/// Writes past every commit, as damage or an intruder would.
fn overwrite(engine: &dyn StorageEngine, key: &[u8], value: Option<Vec<u8>>) {
    let mut transaction = engine.begin_transaction().unwrap();
    match value {
        Some(value) => transaction.put(key.to_vec(), value).unwrap(),
        None => transaction.delete(key.to_vec()).unwrap(),
    }
    transaction.commit(Durability::Authoritative).unwrap();
}

#[test]
fn an_altered_copy_is_never_returned_as_a_row() {
    on_both_stores(|engine| {
        define_tables(engine);
        commit(
            engine,
            ["a", "b", "c"].map(|id| note(id, "one", 100, None)).into(),
        );
        let copy = serde_json::to_vec(&record("note", "b", "one", 100, None)).unwrap();
        let stored = engine
            .begin_transaction()
            .unwrap()
            .scan(&[0], &[u8::MAX; 64], usize::MAX)
            .unwrap();
        let (key, _) = stored
            .into_iter()
            .find(|(_, value)| *value == copy)
            .expect("the store holds the copy");
        let altered = |word| serde_json::to_vec(&record("note", "b", word, 100, None)).unwrap();
        let mismatch = |read: Result<(), Error>| {
            assert!(
                matches!(read, Err(Error::CurrentCopyMismatch(_))),
                "{read:?}"
            );
        };

        // Of the same length it passes for a row until the row is proven.
        overwrite(engine, &key, Some(altered("two")));
        assert_eq!(
            rows(engine, every_note(100)).unwrap(),
            owned(&[("a", "one"), ("b", "two"), ("c", "one")])
        );
        mismatch(proven(engine, "b", 100).map(|_| ()));

        // Longer, or gone, the pass over the whole table notices it too.
        for changed in [Some(altered("longer")), None] {
            overwrite(engine, &key, changed);
            mismatch(rows(engine, every_note(100)).map(|_| ()));
            mismatch(proven(engine, "b", 100).map(|_| ()));
        }
        overwrite(engine, &key, Some(copy));
        assert_eq!(proven_word(engine, "b", 100).as_deref(), Some("one"));
        assert_eq!(rows(engine, every_note(100)).unwrap().len(), 3);
    });
}
