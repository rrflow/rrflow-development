//! What a commit keeps for each table: numbers that counting the table again
//! finds too, and the valid times from which its current rows and its indexes
//! answer. A row's replacement, its retirement and its end all change what is
//! visible, whatever an index was told about them.
use rrflow_core::{
    digest, AuditEnvelope, DataTransaction, ProjectionId, RuntimeCommit, RuntimeLogicalModel,
    RuntimeMutation, RuntimePropertySchema, RuntimeRecord, RuntimeRecordSchema, RuntimeRef,
    RuntimeReferentialAction, RuntimeRelation, RuntimeRelationSchema, RuntimeRetirement,
    RuntimeSchemaRegistry, RuntimeType, RuntimeValue, RuntimeValueType, ScopeId,
};
use rrflow_kv::lexical::TermMatch;
use rrflow_kv::{
    ControlTransition, CurrentTable, IndexCommitBindingDefinition, IndexCommitBindingKind,
    IndexLookup, LexicalQuery, LexicalSearch, Repositories, RrflowKvStore, RuntimeReadBudget,
    StorageEngine, TableRecount, TableStatistics,
};
use rrflow_mx::RrflowMxStore;
use rrflow_tx::Durability;
use std::collections::{BTreeMap, BTreeSet};

fn scope() -> ScopeId {
    ScopeId::new("project:table-statistics").unwrap()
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

/// Commits at the head, returned as it was written.
fn commit(engine: &dyn StorageEngine, mutations: Vec<RuntimeMutation>) -> RuntimeCommit {
    let cursor = engine.runtime().cursor().unwrap();
    let commit = RuntimeCommit {
        scope: scope(),
        at: cursor + 1,
        actor: "test:table-statistics".into(),
        expected_cursor: cursor,
        mutations,
    };
    engine.runtime().commit(&commit).unwrap();
    commit
}

/// Notes with a word, and links between them that go when a note goes.
fn define_notes(engine: &dyn StorageEngine) -> RuntimeCommit {
    let mut schema = RuntimeSchemaRegistry::empty(1, "table statistics fixture");
    schema
        .define_record_table(
            kind("note"),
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
    schema
        .define_relation_table(
            kind("link"),
            RuntimeRelationSchema {
                from: BTreeSet::from([kind("note")]),
                to: BTreeSet::from([kind("note")]),
                on_delete_from: Some(RuntimeReferentialAction::Cascade),
                on_delete_to: Some(RuntimeReferentialAction::Cascade),
                ..RuntimeRelationSchema::default()
            },
        )
        .unwrap();
    commit(engine, vec![RuntimeMutation::Schema { registry: schema }])
}

/// A note from `start` on, until `end` when one is given.
fn note(id: &str, word: &str, start: u64, end: Option<u64>) -> RuntimeMutation {
    RuntimeMutation::Record {
        record: RuntimeRecord {
            reference: RuntimeRef::new("note", id).unwrap(),
            valid_from: start,
            valid_to: end,
            properties: BTreeMap::from([("word".into(), RuntimeValue::String(word.into()))]),
        },
    }
}

fn link(id: &str, from: &str, to: &str, start: u64) -> RuntimeMutation {
    RuntimeMutation::Relation {
        relation: RuntimeRelation {
            reference: RuntimeRef::new("link", id).unwrap(),
            from: RuntimeRef::new("note", from).unwrap(),
            to: RuntimeRef::new("note", to).unwrap(),
            valid_from: start,
            valid_to: None,
            properties: BTreeMap::new(),
        },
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

fn by_word() -> ProjectionId {
    ProjectionId::new("note-by-word").unwrap()
}

fn by_text() -> ProjectionId {
    ProjectionId::new("note-by-text").unwrap()
}

/// A scalar and a text index on the same field.
fn create_indexes(engine: &dyn StorageEngine) {
    engine
        .control()
        .commit_catalog_with_index_bindings(
            &scope(),
            1,
            &ControlTransition {
                key: format!("server/state/index-catalogue/{}", scope()),
                expected: None,
                replacement: Some(br#"{"contract":"table-statistics-test"}"#.to_vec()),
                at: 2,
                actor: "test:table-statistics".into(),
                action: "index_catalogue.installed".into(),
                request_id: "request-table-statistics".into(),
                operation_id: "operation-table-statistics".into(),
            },
            &[
                IndexCommitBindingDefinition {
                    id: by_text(),
                    record_kind: kind("note"),
                    fields: vec!["word".into()],
                    kind: IndexCommitBindingKind::Bm25,
                    configuration_sha256: digest::sha256_hex(b"note-by-text"),
                    lexical: Some(Default::default()),
                },
                IndexCommitBindingDefinition {
                    id: by_word(),
                    record_kind: kind("note"),
                    fields: vec!["word".into()],
                    kind: IndexCommitBindingKind::Scalar { unique: false },
                    configuration_sha256: digest::sha256_hex(b"note-by-word"),
                    lexical: None,
                },
            ],
        )
        .unwrap();
}

/// The notes the scalar index finds, or `None` when it does not answer for
/// that time.
fn by_scalar(engine: &dyn StorageEngine, word: &str, valid_at: u64) -> Option<Vec<String>> {
    let read = engine.runtime().read_stamp(&scope()).unwrap();
    match engine
        .runtime()
        .index_lookup(
            &read,
            &by_word(),
            &[RuntimeValue::String(word.into())],
            valid_at,
            100,
        )
        .unwrap()
    {
        IndexLookup::Records { references, .. } => Some(
            references
                .into_iter()
                .map(|reference| reference.id.to_string())
                .collect(),
        ),
        IndexLookup::NotApplicable(_) => None,
    }
}

/// The same from the text index, in the order of their identifiers.
fn by_search(engine: &dyn StorageEngine, word: &str, valid_at: u64) -> Option<Vec<String>> {
    let read = engine.runtime().read_stamp(&scope()).unwrap();
    match engine
        .runtime()
        .lexical_search(
            &read,
            LexicalQuery {
                index: &by_text(),
                text: word,
                terms: TermMatch::Any,
                valid_at,
                top_k: 100,
                max_keys: 10_000,
            },
        )
        .unwrap()
    {
        LexicalSearch::Hits { hits, .. } => {
            let mut ids = hits
                .into_iter()
                .map(|hit| hit.record.id.to_string())
                .collect::<Vec<_>>();
            ids.sort();
            Some(ids)
        }
        LexicalSearch::NotApplicable(_) => None,
    }
}

fn found(ids: &[&str]) -> Option<Vec<String>> {
    Some(ids.iter().map(ToString::to_string).collect())
}

#[test]
fn an_index_made_over_a_history_answers_only_from_the_newest_change_on() {
    on_both_stores(|engine| {
        define_notes(engine);
        commit(
            engine,
            vec![note("a", "one", 100, None), note("b", "one", 100, None)],
        );
        commit(engine, vec![note("a", "two", 200, None)]);
        commit(engine, vec![retire("b", 250)]);
        create_indexes(engine);

        // At 150 both notes still read "one"; the entries know neither.
        for lookup in [by_scalar, by_search] {
            assert_eq!(lookup(engine, "one", 150), None);
            assert_eq!(lookup(engine, "one", 249), None);
            assert_eq!(lookup(engine, "one", 250), found(&[]));
            assert_eq!(lookup(engine, "two", 250), found(&["a"]));
        }
    });
}

#[test]
fn a_note_written_and_retired_in_one_commit_is_not_lost_between_the_two() {
    on_both_stores(|engine| {
        define_notes(engine);
        create_indexes(engine);
        commit(engine, vec![note("kept", "one", 100, None)]);
        commit(
            engine,
            vec![note("brief", "one", 300, None), retire("brief", 400)],
        );

        for lookup in [by_scalar, by_search] {
            // Visible from 300 until 400, and in no entry.
            assert_eq!(lookup(engine, "one", 350), None);
            assert_eq!(lookup(engine, "one", 400), found(&["kept"]));
        }
    });
}

#[test]
fn a_note_with_an_end_does_not_switch_the_indexes_off_after_it() {
    on_both_stores(|engine| {
        define_notes(engine);
        create_indexes(engine);
        commit(
            engine,
            vec![
                note("open", "one", 100, None),
                note("lease", "one", 100, Some(500)),
            ],
        );

        // A scalar entry carries its interval, so it answers on both sides of
        // the end. The ranking counts documents, so it answers after it.
        assert_eq!(by_scalar(engine, "one", 450), found(&["lease", "open"]));
        assert_eq!(by_search(engine, "one", 450), None);
        for lookup in [by_scalar, by_search] {
            assert_eq!(lookup(engine, "one", 500), found(&["open"]));
            assert_eq!(lookup(engine, "one", 9_000), found(&["open"]));
        }

        // Without its end it is a document like any other again.
        commit(engine, vec![note("lease", "one", 600, None)]);
        for lookup in [by_scalar, by_search] {
            assert_eq!(lookup(engine, "one", 600), found(&["lease", "open"]));
        }
    });
}

fn notes() -> CurrentTable {
    CurrentTable::Records(kind("note"))
}

fn links() -> CurrentTable {
    CurrentTable::Relations(kind("link"))
}

fn recount(engine: &dyn StorageEngine, table: &CurrentTable) -> TableRecount {
    engine.runtime().recount_table(&scope(), table).unwrap()
}

/// What commits kept about every table, each found again by counting it from
/// its versions.
fn counted_again(engine: &dyn StorageEngine) -> BTreeMap<CurrentTable, TableStatistics> {
    let tables = engine.runtime().tables(&scope()).unwrap();
    for (table, kept) in &tables {
        let recount = recount(engine, table);
        assert!(recount.agrees(), "{recount:#?}");
        assert_eq!(recount.kept, *kept);
    }
    tables
}

/// Rows, copies, and the newest start, end and retirement.
type Kept = [u64; 5];

fn numbers(tables: &BTreeMap<CurrentTable, TableStatistics>, table: &CurrentTable) -> Kept {
    let kept = tables.get(table).copied().unwrap_or_default();
    [
        kept.rows,
        kept.copies,
        kept.newest_start,
        kept.newest_end,
        kept.newest_retirement,
    ]
}

/// Every kind of change a commit can make to a table, each with what it leaves
/// of the notes and of the links.
fn changes() -> Vec<(&'static str, Vec<RuntimeMutation>, Kept, Kept)> {
    let nothing = [0; 5];
    vec![
        (
            "three notes",
            vec![
                note("a", "one", 100, None),
                note("b", "one", 100, None),
                note("c", "one", 100, None),
            ],
            [3, 3, 100, 0, 0],
            nothing,
        ),
        (
            "a later version",
            vec![note("a", "much longer than before", 200, None)],
            [3, 3, 200, 0, 0],
            nothing,
        ),
        (
            "a version that starts before the one it replaces",
            vec![note("b", "two", 50, None)],
            [3, 3, 200, 0, 0],
            nothing,
        ),
        (
            "a retirement",
            vec![retire("c", 300)],
            [2, 2, 200, 0, 300],
            nothing,
        ),
        (
            "a second retirement of the same note, from an earlier time on",
            vec![retire("c", 150)],
            [2, 2, 200, 0, 300],
            nothing,
        ),
        (
            "a retirement dated far ahead",
            vec![retire("a", 9_000)],
            [1, 1, 200, 0, 9_000],
            nothing,
        ),
        (
            "a note and its retirement at once",
            vec![note("d", "one", 400, None), retire("d", 500)],
            [1, 1, 200, 0, 9_000],
            nothing,
        ),
        (
            "a retirement and the note again at once",
            vec![retire("b", 600), note("b", "three", 700, None)],
            [1, 1, 700, 0, 9_000],
            nothing,
        ),
        (
            "a note with an end",
            vec![note("lease", "one", 100, Some(500))],
            [1, 2, 700, 500, 9_000],
            nothing,
        ),
        (
            "the same note without its end",
            vec![note("lease", "one", 800, None)],
            [2, 2, 800, 0, 9_000],
            nothing,
        ),
        (
            "a note dated far ahead",
            vec![note("e", "one", 50_000, None)],
            [3, 3, 50_000, 0, 9_000],
            nothing,
        ),
        (
            "a link",
            vec![link("l", "b", "lease", 900)],
            [3, 3, 50_000, 0, 9_000],
            [1, 1, 900, 0, 0],
        ),
        (
            "the link the other way round",
            vec![link("l", "lease", "b", 950)],
            [3, 3, 50_000, 0, 9_000],
            [1, 1, 950, 0, 0],
        ),
        (
            "a note and the link that goes with it",
            vec![retire("lease", 1_000)],
            [2, 2, 50_000, 0, 9_000],
            [0, 0, 0, 0, 1_000],
        ),
    ]
}

/// A commit with the links that go with the notes it retires, as a
/// transaction resolves them.
fn commit_resolved(engine: &dyn StorageEngine, mutations: Vec<RuntimeMutation>) -> RuntimeCommit {
    let read = engine.runtime().read_stamp(&scope()).unwrap();
    let proposed = RuntimeCommit {
        scope: scope(),
        at: read.commit_cursor + 1,
        actor: "test:table-statistics".into(),
        expected_cursor: read.commit_cursor,
        mutations,
    };
    let (resolved, _) = engine
        .runtime()
        .resolve_relation_actions(
            &DataTransaction::new(read, proposed).unwrap(),
            RuntimeReadBudget::new(10_000).unwrap(),
        )
        .unwrap();
    commit(engine, resolved.mutations)
}

/// Makes every change, and returns the commits.
fn change_everything(engine: &dyn StorageEngine) -> Vec<RuntimeCommit> {
    let mut commits = vec![define_notes(engine)];
    for (_, mutations, _, _) in changes() {
        commits.push(commit_resolved(engine, mutations));
    }
    commits
}

#[test]
fn every_kind_of_change_leaves_the_numbers_a_recount_finds() {
    on_both_stores(|engine| {
        define_notes(engine);
        assert!(counted_again(engine).is_empty());
        for (change, mutations, notes_left, links_left) in changes() {
            commit_resolved(engine, mutations);
            let tables = counted_again(engine);
            assert_eq!(numbers(&tables, &notes()), notes_left, "{change}");
            assert_eq!(numbers(&tables, &links()), links_left, "{change}");
        }
        let tables = counted_again(engine);
        let cursor = engine.runtime().cursor().unwrap();
        // The last commit retired the note first and then its link.
        assert_eq!(tables[&notes()].changed_at, cursor - 1);
        assert_eq!(tables[&links()].changed_at, cursor);
    });
}

#[test]
fn a_reopened_and_a_restored_store_hold_the_same_numbers_and_answer_alike() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("kv");
    let store = RrflowKvStore::create_new(&path).unwrap();
    let commits = change_everything(&store);
    let kept = counted_again(&store);
    let audits = commits
        .iter()
        .map(|commit| store.runtime().audit(&commit.digest()).unwrap().unwrap())
        .collect::<Vec<AuditEnvelope>>();
    drop(store);

    let reopened = RrflowKvStore::open(&path).unwrap();
    assert_eq!(counted_again(&reopened), kept);

    let restored = RrflowKvStore::create_new(&directory.path().join("restored")).unwrap();
    for (commit, audit) in commits.iter().zip(&audits) {
        restored
            .restore_target()
            .replay_runtime_commit(commit, audit)
            .unwrap();
    }
    assert_eq!(counted_again(&restored), kept);

    for store in [&reopened, &restored] {
        create_indexes(store);
        for lookup in [by_scalar, by_search] {
            // Note "a" is retired from 9,000 on, and "e" starts at 50,000.
            assert_eq!(lookup(store, "three", 8_999), None);
            assert_eq!(lookup(store, "three", 49_999), None);
            assert_eq!(lookup(store, "three", 50_000), found(&["b"]));
        }
    }
}

/// A worker writes in a store of its own, and what it wrote is merged after
/// what the first store wrote meanwhile.
#[test]
fn a_merged_worker_store_leaves_the_numbers_a_recount_finds() {
    let main = RrflowMxStore::new();
    let worker = RrflowMxStore::new();
    for store in [&main, &worker] {
        define_notes(store);
        commit(
            store,
            vec![note("a", "one", 100, None), note("b", "one", 100, None)],
        );
    }
    let fork = main.runtime().read_stamp(&scope()).unwrap();
    assert_eq!(worker.runtime().read_stamp(&scope()).unwrap(), fork);
    let theirs = [
        commit(&worker, vec![note("a", "two", 300, None)]),
        commit_resolved(&worker, vec![retire("b", 400)]),
        commit(&worker, vec![note("w", "one", 500, Some(600))]),
    ];
    commit(&main, vec![note("m", "one", 200, None)]);

    let mut fold = main.runtime().fold(fork).unwrap();
    fold.check(&theirs).unwrap();
    for commit in &theirs {
        fold.apply(commit, |_| Ok::<_, rrflow_kv::Error>(Vec::new()))
            .unwrap();
    }
    assert_eq!(
        numbers(&counted_again(&main), &notes()),
        [2, 3, 500, 600, 400]
    );
}

/// A date far ahead stays what the table counts with until it is counted
/// again: it is an upper bound, and no single commit knows the next lower one.
#[test]
fn a_corrected_date_far_ahead_is_lowered_by_counting_again() {
    on_both_stores(|engine| {
        define_notes(engine);
        commit(
            engine,
            vec![note("a", "one", 100, None), note("b", "one", 7_000, None)],
        );
        commit(engine, vec![note("b", "one", 200, None)]);
        let recount = recount(engine, &notes());
        assert!(recount.agrees(), "{recount:#?}");
        assert_eq!(recount.kept.newest_start, 7_000);
        assert_eq!(recount.counted.newest_start, 200);
    });
}

/// Where the store holds `value`, and the value.
fn stored(engine: &dyn StorageEngine, is: impl Fn(&[u8]) -> bool) -> (Vec<u8>, Vec<u8>) {
    let rows = engine
        .begin_transaction()
        .unwrap()
        .scan(&[0], &[u8::MAX; 64], usize::MAX)
        .unwrap();
    let mut found = rows.into_iter().filter(|(_, value)| is(value));
    let row = found.next().expect("the store holds the value");
    assert!(found.next().is_none(), "the store holds it once");
    row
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
fn counting_again_finds_what_was_altered_in_the_store() {
    on_both_stores(|engine| {
        define_notes(engine);
        commit(
            engine,
            vec![note("a", "one", 100, None), note("b", "one", 100, None)],
        );
        commit(engine, vec![note("gone", "one", 100, None)]);
        let gone = match note("gone", "one", 100, None) {
            RuntimeMutation::Record { record } => serde_json::to_vec(&record).unwrap(),
            _ => unreachable!("a note is a record"),
        };
        let (gone_key, _) = stored(engine, |value| value == gone);
        commit_resolved(engine, vec![retire("gone", 200)]);
        let untouched = recount(engine, &notes());
        assert!(untouched.agrees(), "{untouched:#?}");

        let RuntimeMutation::Record { record } = note("a", "one", 100, None) else {
            unreachable!("a note is a record")
        };
        let copy = serde_json::to_vec(&record).unwrap();
        let (key, _) = stored(engine, |value| value == copy);
        let other_word = String::from_utf8(copy.clone())
            .unwrap()
            .replace("one", "two");
        for (key, altered, before, differs) in [
            (&key, Some(other_word.into_bytes()), Some(copy.clone()), "a"),
            (&key, None, Some(copy), "a"),
            (&gone_key, Some(gone), None, "gone"),
        ] {
            overwrite(engine, key, altered);
            let recount = recount(engine, &notes());
            assert!(!recount.agrees(), "{recount:#?}");
            assert_eq!(recount.differing, 1);
            assert_eq!(
                recount.first_differing,
                Some(RuntimeRef::new("note", differs).unwrap())
            );
            overwrite(engine, key, before);
        }

        let kept = serde_json::to_vec(&untouched.kept).unwrap();
        let (key, _) = stored(engine, |value| value == kept);
        let one_more = TableStatistics {
            rows: untouched.kept.rows + 1,
            ..untouched.kept
        };
        overwrite(engine, &key, Some(serde_json::to_vec(&one_more).unwrap()));
        let altered = recount(engine, &notes());
        assert!(!altered.agrees(), "{altered:#?}");
        assert_eq!(altered.differing, 0);
        assert_eq!(altered.counted, untouched.counted);
    });
}
