//! The canonical storage port used by the RRFlow engine.
//!
//! The port owns only physical snapshot-transaction creation and access to the
//! concrete semantic repositories shared by persistent rrflowKV and volatile
//! rrflowMX. Repository code therefore defines claim, control, projection,
//! invocation, and runtime behavior once. Only rrflowKV adds WAL-backed
//! durability and physical storage evidence.
//!
//! Cache and external database adapters compose above this boundary. They may
//! accelerate or supply data, but they cannot become a second state authority.

use crate::error::{Error, Result};
use crate::keyspaces::Durability;
use crate::transaction::{
    validate_range, validate_read_key, StorageTransaction, TransactionCommit, TransactionRollback,
    TransactionWriteSet,
};
use rrflow_mx::RrflowMxStore;
use std::ops::Bound::{Excluded, Included};

/// `PhysicalStoreEvidence::evidence_level` of a backend without stable
/// physical counters.
pub const LOGICAL_ONLY_EVIDENCE: &str = "logical_only";
/// `PhysicalStoreEvidence::evidence_level` of rrflowKV's memtable, WAL,
/// maintenance, segment, page-cache, and segment I/O counters.
pub const RRFLOW_KV_COUNTER_EVIDENCE: &str = "rrflow_kv_counters";

/// A read-only physical counter snapshot used to attribute bounded storage
/// work to one logical operation. Counters are cumulative; callers difference
/// two snapshots taken immediately around the work. Backends without stable
/// physical counters return `logical_only` evidence instead of inventing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalStoreEvidence {
    pub backend: String,
    pub evidence_level: String,
    pub physical_sequence: Option<u64>,
    pub manifest_generation: Option<u64>,
    pub durable_sequence: Option<u64>,
    pub retained_mutable_bytes: Option<u64>,
    pub retained_projected_bytes: Option<u64>,
    pub retained_source_bytes: Option<u64>,
    pub peak_source_bytes: Option<u64>,
    pub denied_source_allocations: Option<u64>,

    pub checkpoint_entries: Option<u64>,
    pub checkpoint_limit: Option<u64>,
    pub native_transactions: Option<u64>,
    pub native_transaction_bytes: Option<u64>,
    pub active_read_views: Option<u64>,
    pub pinned_read_bytes: Option<u64>,
    pub memtable_versions: Option<u64>,
    pub memtable_bytes: Option<u64>,
    pub memtable_keys: Option<u64>,
    pub memtable_key_payload_bytes: Option<u64>,
    pub memtable_value_payload_bytes: Option<u64>,
    pub memtable_tombstones: Option<u64>,
    pub memtable_spilled_chains: Option<u64>,
    pub memtable_spilled_version_capacity: Option<u64>,
    pub memtable_version_record_bytes: Option<u64>,
    pub memtable_owned_bytes_lower_bound: Option<u64>,
    pub memtable_max_versions: Option<u64>,
    pub wal_payload_bytes: Option<u64>,
    pub wal_payload_max_bytes: Option<u64>,
    pub automatic_flushes: Option<u64>,
    pub maintenance_write_stalls: Option<u64>,
    pub failed_maintenance_flushes: Option<u64>,
    pub oversized_batches: Option<u64>,
    pub automatic_compactions: Option<u64>,
    pub failed_compactions: Option<u64>,
    pub compaction_input_bytes: Option<u64>,
    pub compaction_output_bytes: Option<u64>,
    pub peak_compaction_buffer_bytes: Option<u64>,
    pub l0_segment_count: Option<u64>,
    pub l0_compaction_trigger: Option<u64>,
    pub compaction_debt_segments: Option<u64>,
    pub compaction_target_segment_bytes: Option<u64>,
    pub segment_count: Option<u64>,
    pub segment_bytes: Option<u64>,
    pub cache_capacity_bytes: Option<u64>,
    pub cache_resident_bytes: Option<u64>,
    pub cache_entries: Option<u64>,
    pub cache_hits: Option<u64>,
    pub cache_misses: Option<u64>,
    pub cache_evictions: Option<u64>,
    pub page_loads: Option<u64>,
    pub page_bytes_read: Option<u64>,
    pub page_bytes_decoded: Option<u64>,
    pub page_bytes_borrowed: Option<u64>,
    pub page_bytes_allocated: Option<u64>,
    pub page_bytes_copied: Option<u64>,
    pub page_bytes_decompressed: Option<u64>,
    pub filter_checks: Option<u64>,
    pub filter_negatives: Option<u64>,
    pub segment_io_requested_mode: Option<String>,
    pub segment_io_mmap_segments: Option<u64>,
    pub segment_io_uring_segments: Option<u64>,
    pub segment_io_bounded_segments: Option<u64>,
    pub segment_io_fallbacks: Option<u64>,
    pub segment_io_last_fallback: Option<String>,
    pub segment_io_read_operations: Option<u64>,
    pub segment_io_mmap_reads: Option<u64>,
    pub segment_io_uring_reads: Option<u64>,
    pub segment_io_bounded_reads: Option<u64>,
    pub segment_io_bytes_read: Option<u64>,
    pub segment_io_max_request_bytes: Option<u64>,
    pub segment_io_peak_request_bytes: Option<u64>,
    pub segment_io_max_open_files: Option<u64>,
    pub segment_io_open_files: Option<u64>,
    pub segment_io_peak_open_files: Option<u64>,
    pub segment_io_handle_evictions: Option<u64>,
    pub segment_io_handle_reopens: Option<u64>,
    pub segment_io_handle_denials: Option<u64>,
}

impl PhysicalStoreEvidence {
    pub fn logical_only(backend: impl Into<String>) -> Self {
        Self {
            backend: backend.into(),
            evidence_level: LOGICAL_ONLY_EVIDENCE.into(),
            physical_sequence: None,
            manifest_generation: None,
            durable_sequence: None,
            retained_mutable_bytes: None,
            retained_projected_bytes: None,
            retained_source_bytes: None,
            peak_source_bytes: None,
            denied_source_allocations: None,

            checkpoint_entries: None,
            checkpoint_limit: None,
            native_transactions: None,
            native_transaction_bytes: None,
            active_read_views: None,
            pinned_read_bytes: None,
            memtable_versions: None,
            memtable_bytes: None,
            memtable_keys: None,
            memtable_key_payload_bytes: None,
            memtable_value_payload_bytes: None,
            memtable_tombstones: None,
            memtable_spilled_chains: None,
            memtable_spilled_version_capacity: None,
            memtable_version_record_bytes: None,
            memtable_owned_bytes_lower_bound: None,
            memtable_max_versions: None,
            wal_payload_bytes: None,
            wal_payload_max_bytes: None,
            automatic_flushes: None,
            maintenance_write_stalls: None,
            failed_maintenance_flushes: None,
            oversized_batches: None,
            automatic_compactions: None,
            failed_compactions: None,
            compaction_input_bytes: None,
            compaction_output_bytes: None,
            peak_compaction_buffer_bytes: None,
            l0_segment_count: None,
            l0_compaction_trigger: None,
            compaction_debt_segments: None,
            compaction_target_segment_bytes: None,
            segment_count: None,
            segment_bytes: None,
            cache_capacity_bytes: None,
            cache_resident_bytes: None,
            cache_entries: None,
            cache_hits: None,
            cache_misses: None,
            cache_evictions: None,
            page_loads: None,
            page_bytes_read: None,
            page_bytes_decoded: None,
            page_bytes_borrowed: None,
            page_bytes_allocated: None,
            page_bytes_copied: None,
            page_bytes_decompressed: None,
            filter_checks: None,
            filter_negatives: None,
            segment_io_requested_mode: None,
            segment_io_mmap_segments: None,
            segment_io_uring_segments: None,
            segment_io_bounded_segments: None,
            segment_io_fallbacks: None,
            segment_io_last_fallback: None,
            segment_io_read_operations: None,
            segment_io_mmap_reads: None,
            segment_io_uring_reads: None,
            segment_io_bounded_reads: None,
            segment_io_bytes_read: None,
            segment_io_max_request_bytes: None,
            segment_io_peak_request_bytes: None,
            segment_io_max_open_files: None,
            segment_io_open_files: None,
            segment_io_peak_open_files: None,
            segment_io_handle_evictions: None,
            segment_io_handle_reopens: None,
            segment_io_handle_denials: None,
        }
    }
}

pub trait StorageEngine: Send + Sync {
    fn begin_transaction(&self) -> Result<Box<dyn StorageTransaction + '_>>;

    fn physical_store_evidence(&self) -> Result<PhysicalStoreEvidence> {
        Ok(PhysicalStoreEvidence::logical_only("unspecified"))
    }
}

/// The transaction contract over rrflowMX, the process-local store of
/// `rrflow-mx`. Nothing written through it survives the process.
struct RrflowMxTransaction<'a> {
    store: &'a RrflowMxStore,
    snapshot_sequence: u64,
    writes: TransactionWriteSet,
}

impl StorageTransaction for RrflowMxTransaction<'_> {
    fn snapshot_sequence(&self) -> u64 {
        self.snapshot_sequence
    }

    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        validate_read_key(key)?;
        if let Some(value) = self.writes.get(key) {
            return Ok(value.map(<[u8]>::to_vec));
        }
        Ok(self.store.get(key, self.snapshot_sequence))
    }

    fn scan(&self, start: &[u8], end: &[u8], limit: usize) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        validate_range(start, end, limit)?;
        let mut visible = self.store.scan(start, end, self.snapshot_sequence);
        for (key, value) in self
            .writes
            .mutations()
            .range::<[u8], _>((Included(start), Excluded(end)))
        {
            match value {
                Some(value) => {
                    visible.insert(key.clone(), value.clone());
                }
                None => {
                    visible.remove(key.as_slice());
                }
            }
        }
        Ok(visible.into_iter().take(limit).collect())
    }

    fn contains_key(&self, key: &[u8]) -> Result<bool> {
        Ok(self.get(key)?.is_some())
    }

    fn size_of(&self, key: &[u8]) -> Result<Option<u64>> {
        Ok(self.get(key)?.map(|value| value.len() as u64))
    }

    fn scan_reverse(
        &self,
        start: &[u8],
        end: &[u8],
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        // The reference answer: every visible row of the range, read backward.
        let mut rows = self.scan(start, end, usize::MAX)?;
        rows.reverse();
        rows.truncate(limit);
        Ok(rows)
    }

    fn put(&mut self, key: Vec<u8>, value: Vec<u8>) -> Result<()> {
        self.writes.put(key, value)
    }

    fn delete(&mut self, key: Vec<u8>) -> Result<()> {
        self.writes.delete(key)
    }

    fn measure_only(&mut self) -> Result<()> {
        self.writes.measure_only()
    }

    fn staged_encoded_bytes(&self) -> usize {
        self.writes.encoded_len()
    }

    fn is_measuring(&self) -> bool {
        self.writes.is_measuring()
    }

    fn commit(self: Box<Self>, _durability: Durability) -> Result<TransactionCommit> {
        if self.writes.is_measuring() {
            return Err(Error::Substrate(
                "a measuring transaction cannot commit".into(),
            ));
        }
        let Self {
            store,
            snapshot_sequence,
            writes,
        } = *self;
        let mutation_count = writes.len();
        if mutation_count == 0 {
            tracing::debug!(
                target: "rrflow_db::transaction",
                storage_profile = "rrflow_mx",
                snapshot_sequence,
                mutation_count,
                outcome = "read_only",
                "storage transaction committed without a write"
            );
            return Ok(TransactionCommit {
                snapshot_sequence,
                mutation_count,
                first_sequence: None,
                last_sequence: None,
            });
        }
        let staged = writes
            .into_batch()?
            .into_operations()
            .into_iter()
            .map(|operation| match operation {
                rrflow_lsm::Mutation::Put { key, value } => (key, Some(value)),
                rrflow_lsm::Mutation::Delete { key } => (key, None),
            })
            .collect();
        let published = match store.publish(snapshot_sequence, staged) {
            Ok(published) => published.expect("a non-empty write set publishes"),
            Err(rrflow_mx::Error::Conflict {
                snapshot_sequence,
                conflicting_sequence,
            }) => {
                tracing::warn!(
                    target: "rrflow_db::transaction",
                    storage_profile = "rrflow_mx",
                    snapshot_sequence,
                    conflicting_sequence,
                    mutation_count,
                    outcome = "conflict",
                    "storage transaction commit denied"
                );
                return Err(Error::TransactionConflict {
                    snapshot_sequence,
                    conflicting_sequence,
                });
            }
            Err(rrflow_mx::Error::SequenceOverflow) => return Err(Error::SequenceOverflow),
        };
        let (first_sequence, last_sequence) = (published.first_sequence, published.last_sequence);
        tracing::debug!(
            target: "rrflow_db::transaction",
            storage_profile = "rrflow_mx",
            snapshot_sequence,
            mutation_count,
            first_sequence,
            last_sequence,
            outcome = "committed",
            "storage transaction committed"
        );
        Ok(TransactionCommit {
            snapshot_sequence,
            mutation_count,
            first_sequence: Some(first_sequence),
            last_sequence: Some(last_sequence),
        })
    }

    fn rollback(self: Box<Self>) -> Result<TransactionRollback> {
        let outcome = TransactionRollback {
            snapshot_sequence: self.snapshot_sequence,
            discarded_mutations: self.writes.len(),
        };
        tracing::debug!(
            target: "rrflow_db::transaction",
            storage_profile = "rrflow_mx",
            snapshot_sequence = outcome.snapshot_sequence,
            discarded_mutations = outcome.discarded_mutations,
            outcome = "rolled_back",
            "storage transaction rolled back"
        );
        Ok(outcome)
    }
}

pub(crate) fn validate_idempotency(key: &str, digest: &str) -> Result<()> {
    if key.is_empty()
        || key.len() > 128
        || !key
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b':'))
    {
        return Err(Error::Substrate("invalid idempotency key".into()));
    }
    if digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err(Error::Substrate(
            "operation digest must be lowercase SHA-256".into(),
        ));
    }
    Ok(())
}

impl StorageEngine for RrflowMxStore {
    fn begin_transaction(&self) -> Result<Box<dyn StorageTransaction + '_>> {
        let snapshot_sequence = self.sequence();
        tracing::debug!(
            target: "rrflow_db::transaction",
            storage_profile = "rrflow_mx",
            snapshot_sequence,
            outcome = "begun",
            "storage transaction began"
        );
        Ok(Box::new(RrflowMxTransaction {
            store: self,
            snapshot_sequence,
            writes: TransactionWriteSet::default(),
        }))
    }

    fn physical_store_evidence(&self) -> Result<PhysicalStoreEvidence> {
        Ok(PhysicalStoreEvidence::logical_only("rrflow_mx"))
    }
}

/// One composition-root-owned RRFlow storage profile.
///
/// The upper engine composition root selects the profile once: rrflowKV is
/// persistent and rrflowMX is process-local. This enum owns no selection
/// heuristics and cannot open storage on its own.
pub enum StorageProfile {
    RrflowMx(RrflowMxStore),
    RrflowKv(Box<crate::RrflowKvStore>),
}

impl StorageProfile {
    pub fn rrflow_mx() -> Self {
        Self::RrflowMx(RrflowMxStore::new())
    }

    pub fn rrflow_kv(store: crate::RrflowKvStore) -> Self {
        Self::RrflowKv(Box::new(store))
    }

    pub fn as_rrflow_kv(&self) -> Option<&crate::RrflowKvStore> {
        match self {
            Self::RrflowMx(_) => None,
            Self::RrflowKv(store) => Some(store.as_ref()),
        }
    }

    pub fn backend_name(&self) -> &'static str {
        match self {
            Self::RrflowMx(_) => "rrflow_mx",
            Self::RrflowKv(_) => "rrflow_kv",
        }
    }

    fn engine(&self) -> &(dyn StorageEngine + Send + Sync) {
        match self {
            Self::RrflowMx(engine) => engine,
            Self::RrflowKv(engine) => engine.as_ref(),
        }
    }
}

impl StorageEngine for StorageProfile {
    fn begin_transaction(&self) -> Result<Box<dyn StorageTransaction + '_>> {
        self.engine().begin_transaction()
    }

    fn physical_store_evidence(&self) -> Result<PhysicalStoreEvidence> {
        self.engine().physical_store_evidence()
    }
}
