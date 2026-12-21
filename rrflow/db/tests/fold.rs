//! Two stores on disk: one a worker's copy of the other. Each writes without
//! the other; the worker's store is then folded into the first.

use rrflow_core::{
    RuntimeCommit, RuntimeLogicalModel, RuntimeMutation, RuntimeProperties, RuntimeRecord,
    RuntimeRecordSchema, RuntimeRef, RuntimeSchemaRegistry, RuntimeType, ScopeId,
};
use rrflow_db::{
    check_fold, export_logical_archive, fold, fold_progress, fork_of, record_fork,
    restore_logical_archive_to_new_root, FoldRefusal,
};
use rrflow_kv::{Repositories, RrflowKvStore};
use std::path::Path;

fn scope() -> ScopeId {
    ScopeId::new("instance:fold-test").unwrap()
}

fn put(store: &RrflowKvStore, id: &str, valid_from: u64) {
    store
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope(),
            at: 200,
            actor: "agent:fold-test".into(),
            expected_cursor: store.runtime().cursor().unwrap(),
            mutations: vec![RuntimeMutation::Record {
                record: RuntimeRecord {
                    reference: RuntimeRef::new("note", id).unwrap(),
                    valid_from,
                    valid_to: None,
                    properties: RuntimeProperties::new(),
                },
            }],
        })
        .unwrap();
}

/// A first store with a schema and one note.
fn first(root: &Path) -> RrflowKvStore {
    let store = RrflowKvStore::open(root).unwrap();
    let mut registry = RuntimeSchemaRegistry::empty(1, "fold test");
    registry
        .define_record_table(
            RuntimeType::new("note").unwrap(),
            RuntimeLogicalModel::Document,
            RuntimeRecordSchema::default(),
        )
        .unwrap();
    store
        .runtime()
        .commit(&RuntimeCommit {
            scope: scope(),
            at: 100,
            actor: "agent:fold-test".into(),
            expected_cursor: 0,
            mutations: vec![RuntimeMutation::Schema { registry }],
        })
        .unwrap();
    put(&store, "shared", 100);
    store
}

/// A worker's store: a copy of the first at its head, recording the fork.
fn worker(first: &RrflowKvStore, directory: &Path, name: &str) -> RrflowKvStore {
    let archive = directory.join(format!("{name}.rrd-archive"));
    let root = directory.join(name);
    export_logical_archive(first, &archive).unwrap();
    restore_logical_archive_to_new_root(&archive, &root, 300).unwrap();
    let store = RrflowKvStore::open(&root).unwrap();
    record_fork(first, &store, name, &[scope()], 300).unwrap();
    store
}

fn notes(store: &RrflowKvStore) -> Vec<String> {
    let cursor = store.runtime().cursor().unwrap();
    let mut ids: Vec<String> = store
        .runtime()
        .changes_since(0, cursor as usize, Some(&scope()))
        .unwrap()
        .changes
        .into_iter()
        .filter_map(|change| match change.mutation {
            RuntimeMutation::Record { record } => Some(record.reference.id.to_string()),
            _ => None,
        })
        .collect();
    ids.sort();
    ids.dedup();
    ids
}

/// Two workers and the first store each write what the others do not. Both
/// workers fold in; the first store then holds everything, and survives being
/// closed and opened.
#[test]
fn two_workers_write_in_their_own_stores_and_fold_into_one() {
    let directory = tempfile::tempdir().unwrap();
    let main_root = directory.path().join("main");
    let main = first(&main_root);
    let a = worker(&main, directory.path(), "worker-a");
    let b = worker(&main, directory.path(), "worker-b");
    assert_eq!(fork_of(&a).unwrap().unwrap().cursor, 2);

    put(&a, "a-one", 100);
    put(&a, "a-one", 150);
    put(&a, "a-two", 100);
    put(&b, "b-one", 100);
    put(&main, "main-one", 100);

    let would = check_fold(&a, &main).unwrap();
    assert_eq!((would.commits, would.mutations), (3, 3));
    assert_eq!(
        main.runtime().cursor().unwrap(),
        3,
        "a check writes nothing"
    );
    assert!(fold_progress(&main, "worker-a").unwrap().is_none());

    let folded_a = fold(&a, &main, 400).unwrap();
    assert_eq!(
        (
            folded_a.cursor_before,
            folded_a.cursor_after,
            folded_a.commits
        ),
        (3, 6, 3)
    );
    let folded_b = fold(&b, &main, 410).unwrap();
    assert_eq!((folded_b.cursor_before, folded_b.cursor_after), (6, 7));
    assert_eq!(
        notes(&main),
        ["a-one", "a-two", "b-one", "main-one", "shared"]
    );

    // Folding again finds nothing left; a worker that goes on writing folds
    // only what is new.
    let again = fold(&a, &main, 420).unwrap();
    assert_eq!((again.commits, again.already_folded), (0, 3));
    assert_eq!(main.runtime().cursor().unwrap(), 7);
    put(&a, "a-three", 100);
    let more = fold(&a, &main, 430).unwrap();
    assert_eq!(
        (more.commits, more.already_folded, more.cursor_after),
        (1, 3, 8)
    );
    let progress = fold_progress(&main, "worker-a").unwrap().unwrap();
    assert_eq!((progress.worker_cursor, progress.commits), (6, 4));

    drop(main);
    let reopened = RrflowKvStore::open(&main_root).unwrap();
    assert_eq!(reopened.runtime().cursor().unwrap(), 8);
    assert_eq!(
        notes(&reopened),
        ["a-one", "a-three", "a-two", "b-one", "main-one", "shared"]
    );
    // What was folded is ordinary history: it exports like any other.
    export_logical_archive(&reopened, &directory.path().join("after.rrd-archive")).unwrap();
}

/// The worker and the first store both rewrote the same note. The fold is
/// refused naming the worker's commit, and the first store is left as it was,
/// the worker's other notes included.
#[test]
fn a_note_rewritten_in_both_stores_refuses_the_whole_fold() {
    let directory = tempfile::tempdir().unwrap();
    let main = first(&directory.path().join("main"));
    let a = worker(&main, directory.path(), "worker-a");
    put(&a, "a-one", 100);
    put(&a, "shared", 150);
    put(&main, "shared", 160);

    for attempt in [check_fold(&a, &main), fold(&a, &main, 400)] {
        match attempt {
            Err(FoldRefusal::Conflict { worker_cursor, .. }) => assert_eq!(worker_cursor, 4),
            other => panic!("expected a conflict at the worker's cursor 4, got {other:?}"),
        }
    }
    assert_eq!(main.runtime().cursor().unwrap(), 3);
    assert_eq!(notes(&main), ["shared"]);
    assert!(fold_progress(&main, "worker-a").unwrap().is_none());
}

/// A store that is nobody's worker has nothing to fold.
#[test]
fn a_store_that_records_no_fork_is_not_folded() {
    let directory = tempfile::tempdir().unwrap();
    let main = first(&directory.path().join("main"));
    let other = first(&directory.path().join("other"));
    assert!(matches!(
        fold(&other, &main, 400),
        Err(FoldRefusal::Unsupported(_))
    ));
}
