use super::*;

#[test]
fn the_last_write_to_a_key_is_the_one_staged() {
    let mut writes = TransactionWriteSet::default();
    writes.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    writes.put(b"a".to_vec(), b"2".to_vec()).unwrap();
    writes.delete(b"b".to_vec()).unwrap();
    assert_eq!(writes.len(), 2);
    assert_eq!(writes.get(b"a"), Some(Some(&b"2"[..])));
    assert_eq!(writes.get(b"b"), Some(None));
    assert_eq!(writes.get(b"c"), None);
}

#[test]
fn replacing_a_value_resizes_the_batch_instead_of_adding_to_it() {
    let mut once = TransactionWriteSet::default();
    once.put(b"a".to_vec(), b"22".to_vec()).unwrap();
    let mut twice = TransactionWriteSet::default();
    twice.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    twice.put(b"a".to_vec(), b"22".to_vec()).unwrap();
    assert_eq!(once.encoded_len(), twice.encoded_len());
}

#[test]
fn a_transaction_becomes_measuring_only_before_its_first_write() {
    let mut fresh = TransactionWriteSet::default();
    fresh.measure_only().unwrap();
    assert!(fresh.is_measuring());

    let mut written = TransactionWriteSet::default();
    written.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    assert!(matches!(
        written.measure_only(),
        Err(Error::MeasuringAfterWrite)
    ));
}

#[test]
fn an_empty_or_zero_limit_range_is_refused() {
    assert!(matches!(
        validate_range(b"b", b"a", 1),
        Err(Error::EmptyRange)
    ));
    assert!(matches!(
        validate_range(b"a", b"a", 1),
        Err(Error::EmptyRange)
    ));
    assert!(matches!(
        validate_range(b"a", b"b", 0),
        Err(Error::ZeroLimit)
    ));
    assert!(validate_range(b"a", b"b", 1).is_ok());
}

#[test]
fn the_batch_holds_one_mutation_per_key() {
    let mut writes = TransactionWriteSet::default();
    writes.put(b"a".to_vec(), b"1".to_vec()).unwrap();
    writes.delete(b"b".to_vec()).unwrap();
    assert_eq!(writes.into_batch().unwrap().operations().len(), 2);
}
