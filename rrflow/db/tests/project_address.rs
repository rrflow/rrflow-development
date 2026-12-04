//! Two projects in one store: each has its own runtime log, cursor and claim
//! sequence, on rrflowMX and on disk, and the store's own range is untouched.

use rrflow_core::{Claim, Predicate, Producer, RuntimeCommit, RuntimeMutation, ScopeId, Subject};
use rrflow_db::{AddressedEngine, Repositories, RrflowKvStore, StorageEngine, StoreAddress};
use rrflow_mx::RrflowMxStore;

fn claim_commit(expected_cursor: u64, subject: &str) -> RuntimeCommit {
    RuntimeCommit {
        scope: ScopeId::new("instance:shared-store").unwrap(),
        at: 10,
        actor: "agent:test".into(),
        expected_cursor,
        mutations: vec![RuntimeMutation::Claim {
            claim: Claim::new(
                Subject::new(subject).unwrap(),
                Predicate::new("status").unwrap(),
                "verified",
                10,
                10,
                Producer {
                    actor: "agent:test".into(),
                    on_behalf_of: None,
                    session: None,
                },
            ),
        }],
    }
}

fn subjects(engine: &dyn StorageEngine) -> Vec<String> {
    let page = engine.runtime().changes_since(0, 100, None).unwrap();
    assert!(page.changes.iter().all(|change| change.verify_digest()));
    page.changes
        .iter()
        .map(|change| serde_json::to_string(change).unwrap())
        .collect()
}

fn assert_two_projects_share_one_store(store: &dyn StorageEngine) {
    let first = AddressedEngine::new(store, StoreAddress::new("team", "app").unwrap()).unwrap();
    let second = AddressedEngine::new(store, StoreAddress::new("team", "site").unwrap()).unwrap();

    // Both begin at cursor zero: neither sees the other's log.
    let outcome = first.runtime().commit(&claim_commit(0, "first-a")).unwrap();
    assert_eq!((outcome.first_cursor, outcome.last_cursor), (1, 1));
    let outcome = second
        .runtime()
        .commit(&claim_commit(0, "second-a"))
        .unwrap();
    assert_eq!((outcome.first_cursor, outcome.last_cursor), (1, 1));
    assert_eq!(outcome.first_claim_sequence, Some(1));

    // A second commit in one project moves only that project's cursor.
    let outcome = first.runtime().commit(&claim_commit(1, "first-b")).unwrap();
    assert_eq!(outcome.last_cursor, 2);
    assert_eq!(first.runtime().cursor().unwrap(), 2);
    assert_eq!(second.runtime().cursor().unwrap(), 1);
    assert_eq!(first.claims().sequence().unwrap(), 2);
    assert_eq!(second.claims().sequence().unwrap(), 1);

    // A commit that expects the other project's cursor is refused.
    assert!(second
        .runtime()
        .commit(&claim_commit(2, "second-b"))
        .is_err());

    // Each log holds only its own changes.
    let first_log = subjects(&first);
    let second_log = subjects(&second);
    assert_eq!(first_log.len(), 2);
    assert_eq!(second_log.len(), 1);
    assert!(first_log.iter().all(|change| change.contains("first-")));
    assert!(second_log[0].contains("second-a"));
    assert!(first_log.iter().all(|change| !change.contains("second-")));

    // The store's own range, with no address, holds nothing of either.
    assert_eq!(store.runtime().cursor().unwrap(), 0);
    assert_eq!(store.claims().sequence().unwrap(), 0);
    assert!(subjects(store).is_empty());

    // The store can still be written with no address, apart from both.
    store.runtime().commit(&claim_commit(0, "store-a")).unwrap();
    assert_eq!(store.runtime().cursor().unwrap(), 1);
    assert_eq!(first.runtime().cursor().unwrap(), 2);
    assert_eq!(second.runtime().cursor().unwrap(), 1);
}

#[test]
fn two_projects_keep_their_own_logs_in_memory() {
    assert_two_projects_share_one_store(&RrflowMxStore::new());
}

#[test]
fn two_projects_keep_their_own_logs_on_disk_across_a_reopen() {
    let root = tempfile::tempdir().unwrap();
    {
        let store = RrflowKvStore::open(root.path()).unwrap();
        assert_two_projects_share_one_store(&store);
    }
    let store = RrflowKvStore::open(root.path()).unwrap();
    let first = AddressedEngine::new(&store, StoreAddress::new("team", "app").unwrap()).unwrap();
    let second = AddressedEngine::new(&store, StoreAddress::new("team", "site").unwrap()).unwrap();
    let third = AddressedEngine::new(&store, StoreAddress::new("team", "new").unwrap()).unwrap();
    assert_eq!(first.runtime().cursor().unwrap(), 2);
    assert_eq!(second.runtime().cursor().unwrap(), 1);
    assert_eq!(third.runtime().cursor().unwrap(), 0);
    assert_eq!(store.runtime().cursor().unwrap(), 1);
    assert_eq!(subjects(&first).len(), 2);
    assert_eq!(subjects(&second).len(), 1);

    // Each project's stamp validates in its own project after the reopen.
    let scope = ScopeId::new("instance:shared-store").unwrap();
    let stamp = first.runtime().read_stamp(&scope).unwrap();
    first.runtime().validate_read_stamp(&stamp).unwrap();
    first.runtime().commit(&claim_commit(2, "first-c")).unwrap();
    assert_eq!(second.runtime().cursor().unwrap(), 1);
}
