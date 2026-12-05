use super::*;

type Transaction<'a> = Box<dyn StorageTransaction<Error> + 'a>;

fn begin(store: &RrflowMxStore) -> Transaction<'_> {
    Box::new(MxTransaction::begin(store))
}

fn commit(store: &RrflowMxStore, writes: &[(&str, Option<&str>)]) {
    let mut transaction = begin(store);
    for (key, value) in writes {
        match value {
            Some(value) => transaction.put(key.as_bytes().to_vec(), value.as_bytes().to_vec()),
            None => transaction.delete(key.as_bytes().to_vec()),
        }
        .unwrap();
    }
    transaction.commit(Durability::Authoritative).unwrap();
}

#[test]
fn a_transaction_reads_its_own_writes_before_it_commits() {
    let store = RrflowMxStore::new();
    commit(&store, &[("a", Some("old")), ("b", Some("kept"))]);
    let mut transaction = begin(&store);
    transaction.put(b"a".to_vec(), b"new".to_vec()).unwrap();
    transaction.delete(b"b".to_vec()).unwrap();
    assert_eq!(transaction.get(b"a").unwrap(), Some(b"new".to_vec()));
    assert_eq!(transaction.get(b"b").unwrap(), None);
    let rows = transaction.scan(b"a", b"z", 10).unwrap();
    assert_eq!(rows, vec![(b"a".to_vec(), b"new".to_vec())]);
}

#[test]
fn a_reader_keeps_its_snapshot_while_another_transaction_commits() {
    let store = RrflowMxStore::new();
    commit(&store, &[("a", Some("1"))]);
    let reader = begin(&store);
    commit(&store, &[("a", Some("2"))]);
    assert_eq!(reader.get(b"a").unwrap(), Some(b"1".to_vec()));
    assert_eq!(begin(&store).get(b"a").unwrap(), Some(b"2".to_vec()));
}

#[test]
fn the_second_writer_of_a_key_is_refused_and_publishes_nothing() {
    let store = RrflowMxStore::new();
    let mut first = begin(&store);
    let mut second = begin(&store);
    first.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    second.put(b"a".to_vec(), b"2".to_vec()).unwrap();
    second.put(b"b".to_vec(), b"2".to_vec()).unwrap();
    first.commit(Durability::Authoritative).unwrap();
    let refused = second.commit(Durability::Authoritative);
    assert!(matches!(
        refused,
        Err(Error::Conflict {
            snapshot_sequence: 0,
            conflicting_sequence: 1
        })
    ));
    assert_eq!(begin(&store).get(b"b").unwrap(), None);
}

#[test]
fn a_commit_reports_one_sequence_per_write() {
    let store = RrflowMxStore::new();
    let mut transaction = begin(&store);
    transaction.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    transaction.put(b"b".to_vec(), b"2".to_vec()).unwrap();
    let receipt = transaction.commit(Durability::Buffered).unwrap();
    assert_eq!(
        receipt,
        TransactionCommit {
            snapshot_sequence: 0,
            mutation_count: 2,
            first_sequence: Some(1),
            last_sequence: Some(2),
        }
    );
    let read_only = begin(&store).commit(Durability::Authoritative).unwrap();
    assert_eq!(
        (read_only.mutation_count, read_only.first_sequence),
        (0, None)
    );
}

#[test]
fn a_rollback_discards_the_writes() {
    let store = RrflowMxStore::new();
    let mut transaction = begin(&store);
    transaction.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    let rollback = transaction.rollback().unwrap();
    assert_eq!(rollback.discarded_mutations, 1);
    assert_eq!(store.sequence(), 0);
}

#[test]
fn a_measuring_transaction_cannot_commit() {
    let store = RrflowMxStore::new();
    let mut transaction = begin(&store);
    transaction.measure_only().unwrap();
    transaction.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    assert!(transaction.staged_encoded_bytes() > 0);
    assert!(matches!(
        transaction.commit(Durability::Authoritative),
        Err(Error::MeasuringCommit)
    ));
}

#[test]
fn a_reverse_scan_and_an_existence_check_see_the_same_snapshot_as_a_forward_scan() {
    let store = RrflowMxStore::new();
    commit(
        &store,
        &[("a", Some("1")), ("b", Some("2")), ("c", Some("3"))],
    );
    let mut transaction = begin(&store);
    transaction.delete(b"b".to_vec()).unwrap();
    transaction.put(b"d".to_vec(), b"4".to_vec()).unwrap();
    let backward = transaction.scan_reverse(b"a", b"z", 2).unwrap();
    assert_eq!(
        backward,
        vec![
            (b"d".to_vec(), b"4".to_vec()),
            (b"c".to_vec(), b"3".to_vec())
        ]
    );
    let mut forward = transaction.scan(b"a", b"z", 10).unwrap();
    forward.reverse();
    assert_eq!(transaction.scan_reverse(b"a", b"z", 10).unwrap(), forward);
    assert!(transaction.contains_key(b"d").unwrap());
    assert!(!transaction.contains_key(b"b").unwrap());
    assert!(begin(&store).contains_key(b"b").unwrap());
}
