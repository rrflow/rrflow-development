use rrflow_db::{DatabaseOptions, RrflowKvStore, StorageEngine};
use rrflow_tx::Durability;
use sha2::{Digest, Sha256};

fn page_hash(sequence: u64, ordinal: u64, key: &[u8], value: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"rrflow-storage-inspection-page-v1");
    for number in [sequence, ordinal, 1] {
        hash.update(number.to_be_bytes());
    }
    for bytes in [key, value] {
        hash.update((bytes.len() as u64).to_be_bytes());
        hash.update(bytes);
    }
    hash.finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[test]
fn retained_page_and_snapshot_survive_maintenance_and_source_cancellation() {
    let root = tempfile::tempdir().unwrap();
    let store = RrflowKvStore::open(&root.path().join("kv")).unwrap();
    let mut seed = store.begin_transaction().unwrap();
    for index in 0..16 {
        seed.put(format!("a{index:02}").into_bytes(), b"original".to_vec())
            .unwrap();
    }
    seed.commit(Durability::Authoritative).unwrap();
    store.flush(1).unwrap();
    let mut cursor = store.inspect_storage(1, 1024 * 1024).unwrap();
    let original = cursor.page().unwrap();
    assert_eq!(
        original.sha256,
        page_hash(original.sequence, 0, b"a00", b"original")
    );
    assert!(original.source_open);
    assert_eq!(
        store.physical_store_evidence().unwrap().active_read_views,
        Some(1)
    );
    let mut update = store.begin_transaction().unwrap();
    update.put(b"a00".to_vec(), b"updated".to_vec()).unwrap();
    update.delete(b"a01".to_vec()).unwrap();
    update.commit(Durability::Authoritative).unwrap();
    store.flush(2).unwrap();
    store.compact(3, 3).unwrap();
    store.garbage_collect(4, 4).unwrap();
    assert_eq!(cursor.page().unwrap(), original);
    cursor.advance(0).unwrap();
    let second = cursor.page().unwrap();
    assert_eq!(
        second.sha256,
        page_hash(original.sequence, 1, b"a01", b"original")
    );
    cursor.advance(0).unwrap(); // Lost-response retry must not skip a page.
    assert_eq!(cursor.page().unwrap(), second);
    assert!(cursor.advance(99).is_err());
    assert_eq!(cursor.page().unwrap(), second);
    cursor.cancel_source().unwrap();
    let retained = cursor.page().unwrap();
    assert_eq!(retained.sha256, second.sha256);
    assert!(!retained.source_open);
    let counters = store.physical_store_evidence().unwrap();
    assert_eq!(counters.active_read_views, Some(0));
    assert_eq!(counters.pinned_read_bytes, Some(0));
    assert!(counters.retained_projected_bytes.unwrap() > 0);
    store.garbage_collect(5, 5).unwrap();
    drop(store);
    assert_eq!(cursor.page().unwrap(), retained);
    drop(cursor);
    let reopened = RrflowKvStore::open(&root.path().join("kv")).unwrap();
    let read = reopened.begin_transaction().unwrap();
    assert_eq!(read.get(b"a00").unwrap(), Some(b"updated".to_vec()));
    assert_eq!(read.get(b"a01").unwrap(), None);
}

#[test]
fn inspection_admission_and_drop_release_native_owners() {
    let root = tempfile::tempdir().unwrap();
    let store = RrflowKvStore::open_with_options(
        &root.path().join("kv"),
        DatabaseOptions {
            active_read_views: 1,
            ..Default::default()
        },
    )
    .unwrap();
    let mut seed = store.begin_transaction().unwrap();
    for index in 0..16 {
        seed.put(format!("a{index:02}").into_bytes(), vec![7; 128])
            .unwrap();
    }
    seed.commit(Durability::Authoritative).unwrap();
    let cursor = store.inspect_storage(1, 4096).unwrap();
    assert!(store.inspect_storage(1, 4096).is_err());
    assert_eq!(
        store.physical_store_evidence().unwrap().active_read_views,
        Some(1)
    );
    drop(cursor);
    let counters = store.physical_store_evidence().unwrap();
    assert_eq!(counters.active_read_views, Some(0));
    assert_eq!(counters.retained_projected_bytes, Some(0));
    assert!(store.inspect_storage(0, 4096).is_err());
    assert!(store.inspect_storage(1, 0).is_err());
    drop(store.inspect_storage(1, 4096).unwrap());
    assert_eq!(
        store.physical_store_evidence().unwrap().active_read_views,
        Some(0)
    );
}

#[test]
fn full_range_inspection_denies_excess_pins_without_leaking_owners() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("kv");
    let store = RrflowKvStore::open(&path).unwrap();
    let mut seed = store.begin_transaction().unwrap();
    seed.put(b"retained".to_vec(), b"acknowledged".to_vec())
        .unwrap();
    seed.commit(Durability::Authoritative).unwrap();
    store.flush(1).unwrap();
    drop(store);

    let store = RrflowKvStore::open_with_options(
        &path,
        DatabaseOptions {
            pinned_read_bytes: 1,
            ..Default::default()
        },
    )
    .unwrap();
    match store.inspect_storage(1, 4096) {
        Err(rrflow_db::Error::ProjectedReadLimit {
            resource: rrflow_lsm::ProjectedReadResource::PinnedBytes,
            limit,
            observed,
        }) => {
            assert_eq!(limit, 1);
            assert!(observed > limit);
        }
        Err(other) => panic!("unexpected inspection error: {other}"),
        Ok(_) => panic!("full-range inspection exceeded the pin limit without denial"),
    }
    let owners = store.physical_store_evidence().unwrap();
    assert_eq!(owners.active_read_views, Some(0));
    assert_eq!(owners.pinned_read_bytes, Some(0));
    assert_eq!(owners.retained_projected_bytes, Some(0));
    drop(store);

    let reopened = RrflowKvStore::open(&path).unwrap();
    let read = reopened.begin_transaction().unwrap();
    assert_eq!(
        read.get(b"retained").unwrap(),
        Some(b"acknowledged".to_vec())
    );
}

#[test]
fn bounded_inspection_retains_snapshot_under_pin_cap_and_maintenance() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("kv");
    let store = RrflowKvStore::open(&path).unwrap();
    let mut first = store.begin_transaction().unwrap();
    for key in [b"a00".as_slice(), b"a01".as_slice()] {
        first.put(key.to_vec(), b"original".to_vec()).unwrap();
    }
    first.commit(Durability::Authoritative).unwrap();
    store.flush(1).unwrap();
    let first_bytes = store
        .physical_store_evidence()
        .unwrap()
        .segment_bytes
        .unwrap();
    let mut second = store.begin_transaction().unwrap();
    for key in [b"z00".as_slice(), b"z01".as_slice()] {
        second.put(key.to_vec(), b"other".to_vec()).unwrap();
    }
    second.commit(Durability::Authoritative).unwrap();
    store.flush(2).unwrap();
    let all_bytes = store
        .physical_store_evidence()
        .unwrap()
        .segment_bytes
        .unwrap();
    assert!(all_bytes > first_bytes && first_bytes > 0);
    drop(store);

    let store = RrflowKvStore::open_with_options(
        &path,
        DatabaseOptions {
            pinned_read_bytes: first_bytes,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(matches!(
        store.inspect_storage(1, 4096),
        Err(rrflow_db::Error::ProjectedReadLimit {
            resource: rrflow_lsm::ProjectedReadResource::PinnedBytes,
            ..
        })
    ));
    let mut cursor = store
        .inspect_storage_range(1, 4096, b"a".to_vec(), b"b".to_vec())
        .unwrap();
    let before = cursor.page().unwrap();
    assert_eq!(
        before.sha256,
        page_hash(before.sequence, 0, b"a00", b"original")
    );
    assert!(before.source_open);
    assert_eq!(
        store.physical_store_evidence().unwrap().pinned_read_bytes,
        Some(first_bytes)
    );
    let mut update = store.begin_transaction().unwrap();
    update.put(b"a00".to_vec(), b"updated".to_vec()).unwrap();
    update.delete(b"a01".to_vec()).unwrap();
    update.commit(Durability::Authoritative).unwrap();
    store.flush(3).unwrap();
    store.compact(4, 4).unwrap();
    store.garbage_collect(5, 5).unwrap();
    assert_eq!(cursor.page().unwrap(), before);
    cursor.advance(0).unwrap();
    let next = cursor.page().unwrap();
    assert_eq!(
        next.sha256,
        page_hash(before.sequence, 1, b"a01", b"original")
    );
    cursor.advance(0).unwrap();
    assert_eq!(cursor.page().unwrap(), next);
    cursor.cancel_source().unwrap();
    assert!(!cursor.page().unwrap().source_open);
    assert_eq!(cursor.page().unwrap().sha256, next.sha256);
    assert_eq!(
        store.physical_store_evidence().unwrap().pinned_read_bytes,
        Some(0)
    );
    assert!(
        store
            .physical_store_evidence()
            .unwrap()
            .retained_projected_bytes
            .unwrap()
            > 0
    );
    drop(cursor);
    assert_eq!(
        store
            .physical_store_evidence()
            .unwrap()
            .retained_projected_bytes,
        Some(0)
    );
    drop(store);
    let reopened = RrflowKvStore::open(&path).unwrap();
    let read = reopened.begin_transaction().unwrap();
    assert_eq!(read.get(b"a00").unwrap(), Some(b"updated".to_vec()));
    assert_eq!(read.get(b"a01").unwrap(), None);
}
