use super::document_conflicts::{link, linked_scope, retire};
use super::*;
use rrflow_kv::ControlTransition;

const NO_CONTROL: fn(&rrflow_core::RuntimeCommitOutcome) -> Result<Vec<ControlTransition>, Error> =
    |_| Ok(Vec::new());

/// A store and a second one with the same history: what a fork is.
fn forked(name: &str) -> (RrflowMxStore, RrflowMxStore, ScopeId, ReadStamp) {
    let main = RrflowMxStore::new();
    let worker = RrflowMxStore::new();
    let scope = linked_scope(&main.runtime(), name);
    linked_scope(&worker.runtime(), name);
    let fork = main.runtime().read_stamp(&scope).unwrap();
    assert_eq!(worker.runtime().read_stamp(&scope).unwrap(), fork);
    (main, worker, scope, fork)
}

/// Commits in the worker, returned in the order it wrote them.
fn written(worker: &RrflowMxStore, commits: Vec<RuntimeCommit>) -> Vec<RuntimeCommit> {
    for commit in &commits {
        worker.runtime().commit(commit).unwrap();
    }
    commits
}

/// The record again, as a later version of it.
fn described(scope: &ScopeId, expected_cursor: u64, id: &str, valid_from: u64) -> RuntimeCommit {
    let mut commit = item(scope, expected_cursor, id);
    let RuntimeMutation::Record { record } = &mut commit.mutations[0] else {
        unreachable!("item is a record fixture")
    };
    record.valid_from = valid_from;
    commit
}

/// A worker writes in a store of its own while the store it forked from goes
/// on. What it wrote is brought back whole: a record, the same record again,
/// a relation to it and an event, after everything the first store wrote.
#[test]
fn what_a_worker_wrote_in_its_own_store_folds_into_the_store_it_forked_from() {
    let (main, worker, scope, fork) = forked("instance:fold");
    let theirs = written(
        &worker,
        vec![
            item(&scope, 4, "w"),
            described(&scope, 5, "w", 150),
            RuntimeCommit {
                expected_cursor: 6,
                ..link(&fork, "a-w", "a", "w").commit
            },
            pulse(&scope, 7),
        ],
    );
    assert_eq!(worker.runtime().cursor().unwrap(), 8);
    // The first store did not wait.
    main.runtime().commit(&item(&scope, 4, "m-one")).unwrap();
    main.runtime().commit(&item(&scope, 5, "m-two")).unwrap();

    let mut fold = main.runtime().fold(fork).unwrap();
    fold.check(&theirs).unwrap();
    assert_eq!(
        main.runtime().cursor().unwrap(),
        6,
        "a check writes nothing"
    );
    for commit in &theirs {
        fold.apply(commit, NO_CONTROL).unwrap();
    }
    assert_eq!(main.runtime().cursor().unwrap(), 10);

    let changes = main
        .runtime()
        .changes_since(6, 10, Some(&scope))
        .unwrap()
        .changes;
    let kinds: Vec<_> = changes
        .iter()
        .map(|change| match &change.mutation {
            RuntimeMutation::Record { record } => {
                format!("record {} {}", record.reference.id, record.valid_from)
            }
            RuntimeMutation::Relation { relation } => {
                format!("relation {}", relation.reference.id)
            }
            RuntimeMutation::Event { .. } => "event".into(),
            other => format!("{other:?}"),
        })
        .collect();
    assert_eq!(
        kinds,
        ["record w 102", "record w 150", "relation a-w", "event"],
        "in the order the worker wrote them, after what the first store wrote"
    );
    // Folded history is ordinary history: a reader's stamp at the new head
    // authenticates, and a later writer builds on it.
    let head = main.runtime().read_stamp(&scope).unwrap();
    main.runtime().validate_read_stamp(&head).unwrap();
    main.runtime().commit(&item(&scope, 10, "after")).unwrap();
}

/// Both stores wrote the same record after the fork. Neither saw the other:
/// the fold is refused at that commit, and the first store is left as it was.
#[test]
fn a_record_written_in_both_stores_since_the_fork_refuses_the_fold() {
    let (main, worker, scope, fork) = forked("instance:fold-conflict");
    let theirs = written(
        &worker,
        vec![item(&scope, 4, "w"), described(&scope, 5, "b", 150)],
    );
    main.runtime()
        .commit(&described(&scope, 4, "b", 160))
        .unwrap();

    let mut fold = main.runtime().fold(fork).unwrap();
    let (place, error) = fold.check(&theirs).unwrap_err();
    assert_eq!(place, 1, "the second commit is the one that conflicts");
    assert!(matches!(error, Error::RuntimeConflict { .. }), "{error}");
    assert_eq!(main.runtime().cursor().unwrap(), 5);
    // Applied without the check, the same commit is refused the same way.
    fold.apply(&theirs[0], NO_CONTROL).unwrap();
    assert!(matches!(
        fold.apply(&theirs[1], NO_CONTROL),
        Err(Error::RuntimeConflict { .. })
    ));
    assert_eq!(main.runtime().cursor().unwrap(), 6);
}

/// The worker related two records; the first store removed one of them since.
/// A relation is judged against what is known now, so the fold is refused.
#[test]
fn a_relation_to_a_record_removed_since_the_fork_refuses_the_fold() {
    let (main, worker, _, fork) = forked("instance:fold-integrity");
    let theirs = written(&worker, vec![link(&fork, "a-c", "a", "c").commit]);
    main.runtime()
        .commit_data_transaction(&retire(&fork, RuntimeLogicalModel::Relational, "item", "c"))
        .unwrap();

    let fold = main.runtime().fold(fork).unwrap();
    let (place, _) = fold.check(&theirs).unwrap_err();
    assert_eq!(place, 0);
    assert_eq!(main.runtime().cursor().unwrap(), 5);
}

/// A fold starts from a read of this store. A stamp of another history, even
/// at the same cursor, is not one.
#[test]
fn a_fork_that_is_not_this_stores_history_is_refused() {
    let (main, _, scope, _) = forked("instance:fold-foreign");
    let other = RrflowMxStore::new();
    let foreign_scope = linked_scope(&other.runtime(), "instance:fold-foreign");
    other
        .runtime()
        .commit(&item(&foreign_scope, 4, "elsewhere"))
        .unwrap();
    main.runtime().commit(&item(&scope, 4, "here")).unwrap();
    let foreign = other.runtime().read_stamp(&scope).unwrap();
    assert!(main.runtime().fold(foreign).is_err());
}

/// The worker changed the schema and then wrote with it. Its own schema
/// commit is not another writer's; a schema change in the first store is.
#[test]
fn a_fold_carries_its_own_schema_change_and_refuses_another() {
    let (main, worker, scope, fork) = forked("instance:fold-schema");
    let mut registry = worker.runtime().schema(&scope).unwrap().unwrap();
    registry.revision += 1;
    registry
        .define_record_table(
            RuntimeType::new("note").unwrap(),
            RuntimeLogicalModel::Document,
            RuntimeRecordSchema::default(),
        )
        .unwrap();
    let mut schema = item(&scope, 4, "unused");
    schema.mutations = vec![RuntimeMutation::Schema {
        registry: registry.clone(),
    }];
    let mut note = item(&scope, 5, "unused");
    note.mutations = vec![RuntimeMutation::Record {
        record: RuntimeRecord {
            reference: RuntimeRef::new("note", "first").unwrap(),
            valid_from: 102,
            valid_to: None,
            properties: RuntimeProperties::new(),
        },
    }];
    let theirs = written(&worker, vec![schema.clone(), note]);
    main.runtime().commit(&item(&scope, 4, "m-one")).unwrap();

    let mut fold = main.runtime().fold(fork.clone()).unwrap();
    fold.check(&theirs).unwrap();
    for commit in &theirs {
        fold.apply(commit, NO_CONTROL).unwrap();
    }
    assert_eq!(
        main.runtime().schema(&scope).unwrap().unwrap().revision,
        registry.revision
    );

    // A second worker forked at the same place, with no schema change of its
    // own, now meets a schema the first store did not have at the fork.
    let late = main.runtime().fold(fork).unwrap();
    let (place, error) = late.check(&[item(&scope, 4, "late")]).unwrap_err();
    assert_eq!(place, 0);
    assert!(matches!(error, Error::RuntimeConflict { .. }), "{error}");
}

/// The worker recorded the same event twice. Read at the fork the two
/// commits are the same bytes; both are still the worker's, and both arrive.
#[test]
fn the_same_event_written_twice_by_a_worker_arrives_twice() {
    let (main, worker, scope, fork) = forked("instance:fold-twice");
    let theirs = written(&worker, vec![pulse(&scope, 4), pulse(&scope, 5)]);
    main.runtime().commit(&item(&scope, 4, "m-one")).unwrap();

    let mut fold = main.runtime().fold(fork).unwrap();
    fold.check(&theirs).unwrap();
    for commit in &theirs {
        fold.apply(commit, NO_CONTROL).unwrap();
    }
    let events = main
        .runtime()
        .changes_since(5, 10, Some(&scope))
        .unwrap()
        .changes
        .into_iter()
        .filter(|change| matches!(change.mutation, RuntimeMutation::Event { .. }))
        .count();
    assert_eq!(events, 2);
    let head = main.runtime().read_stamp(&scope).unwrap();
    main.runtime().validate_read_stamp(&head).unwrap();
}
