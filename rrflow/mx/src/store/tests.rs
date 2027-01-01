use super::*;

fn put(key: &str, value: &str) -> Write {
    (key.as_bytes().to_vec(), Some(value.as_bytes().to_vec()))
}

fn delete(key: &str) -> Write {
    (key.as_bytes().to_vec(), None)
}

#[test]
fn an_empty_write_set_publishes_nothing() {
    let store = RrflowMxStore::new();
    assert_eq!(store.publish(0, Vec::new()), Ok(None));
    assert_eq!(store.sequence(), 0);
}

#[test]
fn each_write_takes_the_next_sequence_in_order() {
    let store = RrflowMxStore::new();
    let published = store
        .publish(0, vec![put("a", "1"), put("b", "2")])
        .unwrap()
        .unwrap();
    assert_eq!(
        published,
        Published {
            first_sequence: 1,
            last_sequence: 2
        }
    );
    assert_eq!(store.sequence(), 2);
}

#[test]
fn a_reader_sees_the_newest_value_at_or_below_its_sequence() {
    let store = RrflowMxStore::new();
    store.publish(0, vec![put("a", "old")]).unwrap();
    store.publish(1, vec![put("a", "new")]).unwrap();
    assert_eq!(store.get(b"a", 0), None);
    assert_eq!(store.get(b"a", 1), Some(b"old".to_vec()));
    assert_eq!(store.get(b"a", 2), Some(b"new".to_vec()));
}

#[test]
fn a_delete_hides_the_key_from_later_readers_only() {
    let store = RrflowMxStore::new();
    store.publish(0, vec![put("a", "1")]).unwrap();
    store.publish(1, vec![delete("a")]).unwrap();
    assert_eq!(store.get(b"a", 1), Some(b"1".to_vec()));
    assert_eq!(store.get(b"a", 2), None);
    assert!(store.scan(b"a", b"b", 10, 2).is_empty());
}

#[test]
fn a_scan_is_ordered_and_excludes_its_end() {
    let store = RrflowMxStore::new();
    store
        .publish(0, vec![put("c", "3"), put("a", "1"), put("b", "2")])
        .unwrap();
    let keys: Vec<_> = store.scan(b"a", b"c", 10, 3).into_keys().collect();
    assert_eq!(keys, vec![b"a".to_vec(), b"b".to_vec()]);
}

#[test]
fn a_write_to_a_key_changed_after_the_snapshot_is_refused_whole() {
    let store = RrflowMxStore::new();
    store.publish(0, vec![put("a", "1")]).unwrap();
    let refused = store.publish(0, vec![put("b", "2"), put("a", "3")]);
    assert_eq!(
        refused,
        Err(Error::Conflict {
            snapshot_sequence: 0,
            conflicting_sequence: 1
        })
    );
    assert_eq!(store.sequence(), 1);
    assert_eq!(store.get(b"b", 1), None);
}

#[test]
fn writers_of_different_keys_do_not_conflict() {
    let store = RrflowMxStore::new();
    store.publish(0, vec![put("a", "1")]).unwrap();
    assert!(store.publish(0, vec![put("b", "2")]).is_ok());
}
