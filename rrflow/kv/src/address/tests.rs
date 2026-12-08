use super::*;
use crate::key_codec::{KeyFamily, KeyPart};
use rrflow_mx::RrflowMxStore;

fn address(namespace: &str, project: &str) -> StoreAddress {
    StoreAddress::new(namespace, project).unwrap()
}

fn key(name: &str) -> Vec<u8> {
    KeyCodec.encode(
        KeyAddress::GLOBAL,
        KeyFamily::System,
        &[KeyPart::U8(1), KeyPart::Text(name)],
    )
}

fn put(engine: &dyn StorageEngine, name: &str, value: &[u8]) {
    let mut transaction = engine.begin_transaction().unwrap();
    transaction.put(key(name), value.to_vec()).unwrap();
    transaction.commit(Durability::Authoritative).unwrap();
}

fn everything(engine: &dyn StorageEngine) -> Rows {
    engine
        .begin_transaction()
        .unwrap()
        .scan(&[0x00], &[0xff, 0xff], 1_000)
        .unwrap()
}

#[test]
fn a_name_that_is_not_plain_cannot_be_built() {
    for refused in [
        "",
        "A",
        "a b",
        "-a",
        "_a",
        "a/b",
        "a.b",
        "é",
        &"a".repeat(65),
    ] {
        assert!(StoreAddress::new(refused, "p").is_err(), "{refused:?}");
        assert!(StoreAddress::new("n", refused).is_err(), "{refused:?}");
    }
    for accepted in ["a", "0", "team-1", "my_project", &"a".repeat(64)] {
        assert!(
            StoreAddress::new(accepted, accepted).is_ok(),
            "{accepted:?}"
        );
    }
}

#[test]
fn no_address_begins_with_another() {
    let heads = [
        address("a", "b"),
        address("a", "bc"),
        address("ab", "c"),
        address("a", "b-"),
        address("abcdefgh", "i"),
        address("abcdefghi", "j"),
    ]
    .map(|address| AddressRange::new(&address).unwrap().head);
    for (index, head) in heads.iter().enumerate() {
        for (other_index, other) in heads.iter().enumerate() {
            if index != other_index {
                assert!(!other.starts_with(head), "{index} begins {other_index}");
            }
        }
    }
}

#[test]
fn a_stored_key_carries_its_namespace_and_project() {
    let store = RrflowMxStore::new();
    put(&store, "shared", b"store");
    let project = AddressedEngine::new(&store, address("team", "app")).unwrap();
    put(&project, "mine", b"project");

    let decoded: Vec<_> = everything(&store)
        .into_iter()
        .map(|(key, value)| (KeyCodec.decode(&key).unwrap(), value))
        .collect();
    assert_eq!(decoded.len(), 2);
    // The store's own key sorts first: an empty address is below every name.
    assert_eq!(
        (
            decoded[0].0.tenant.as_deref(),
            decoded[0].0.scope.as_deref()
        ),
        (None, None)
    );
    assert_eq!(decoded[0].1, b"store");
    assert_eq!(
        (
            decoded[1].0.tenant.as_deref(),
            decoded[1].0.scope.as_deref()
        ),
        (Some("team"), Some("app"))
    );
    assert_eq!(decoded[1].0.family, KeyFamily::System);
    assert_eq!(decoded[1].1, b"project");
}

#[test]
fn a_project_reads_scans_and_deletes_only_its_own_keys() {
    let store = RrflowMxStore::new();
    let first = AddressedEngine::new(&store, address("team", "app")).unwrap();
    let second = AddressedEngine::new(&store, address("team", "app-2")).unwrap();
    let other_namespace = AddressedEngine::new(&store, address("team-2", "app")).unwrap();
    put(&store, "k", b"store");
    put(&first, "k", b"first");
    put(&second, "k", b"second");
    put(&second, "only-second", b"second");

    let read = |engine: &dyn StorageEngine, name: &str| {
        engine.begin_transaction().unwrap().get(&key(name)).unwrap()
    };
    assert_eq!(read(&store, "k").as_deref(), Some(b"store".as_slice()));
    assert_eq!(read(&first, "k").as_deref(), Some(b"first".as_slice()));
    assert_eq!(read(&second, "k").as_deref(), Some(b"second".as_slice()));
    assert_eq!(read(&other_namespace, "k"), None);
    assert_eq!(read(&first, "only-second"), None);

    // A scan over every possible key stays inside the project, and names
    // each key as the caller wrote it.
    assert_eq!(everything(&first), vec![(key("k"), b"first".to_vec())]);
    assert_eq!(
        everything(&second),
        vec![
            (key("k"), b"second".to_vec()),
            (key("only-second"), b"second".to_vec())
        ]
    );
    assert!(everything(&other_namespace).is_empty());
    let reverse = second
        .begin_transaction()
        .unwrap()
        .scan_reverse(&[0x00], &[0xff, 0xff], 1)
        .unwrap();
    assert_eq!(reverse, vec![(key("only-second"), b"second".to_vec())]);

    let mut transaction = first.begin_transaction().unwrap();
    assert!(transaction.contains_key(&key("k")).unwrap());
    assert_eq!(transaction.size_of(&key("k")).unwrap(), Some(5));
    assert_eq!(
        transaction.take(&key("k")).unwrap().as_deref(),
        Some(b"first".as_slice())
    );
    transaction.delete(key("only-second")).unwrap();
    transaction.commit(Durability::Authoritative).unwrap();
    assert!(everything(&first).is_empty());
    assert_eq!(everything(&second).len(), 2);
    assert_eq!(read(&store, "k").as_deref(), Some(b"store".as_slice()));
}

#[test]
fn a_key_outside_the_key_format_is_refused() {
    let store = RrflowMxStore::new();
    let project = AddressedEngine::new(&store, address("team", "app")).unwrap();
    let mut transaction = project.begin_transaction().unwrap();
    assert!(transaction.put(b"raw".to_vec(), Vec::new()).is_err());
    assert!(transaction.get(b"raw").is_err());
    assert!(transaction.delete(b"raw".to_vec()).is_err());
    // A key already carrying an address is not in the unaddressed form
    // either, so one project cannot name another's key.
    let foreign = AddressRange::new(&address("team", "other"))
        .unwrap()
        .stored(&key("k"))
        .unwrap();
    assert!(transaction.get(&foreign).is_err());
    assert!(transaction.put(foreign, Vec::new()).is_err());
}

#[test]
fn an_address_is_written_as_two_names_and_checked_when_read_back() {
    let written = serde_json::to_string(&address("team", "app")).unwrap();
    assert_eq!(written, r#"{"namespace":"team","project":"app"}"#);
    assert_eq!(
        serde_json::from_str::<StoreAddress>(&written).unwrap(),
        address("team", "app")
    );
    assert_eq!(address("team", "app").to_string(), "team::app");
    for refused in [
        r#"{"namespace":"Team","project":"app"}"#,
        r#"{"namespace":"team","project":""}"#,
        r#"{"namespace":"team","project":"app","extra":1}"#,
        r#"{"namespace":"team"}"#,
    ] {
        assert!(
            serde_json::from_str::<StoreAddress>(refused).is_err(),
            "{refused}"
        );
    }
}
