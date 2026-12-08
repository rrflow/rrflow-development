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
use rrflow_mx::RrflowMxStore;
use rrflow_tx::{MxTransaction, StorageTransaction};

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
    fn begin_transaction(&self) -> Result<Box<dyn StorageTransaction<Error> + '_>>;

    fn physical_store_evidence(&self) -> Result<PhysicalStoreEvidence> {
        Ok(PhysicalStoreEvidence::logical_only("unspecified"))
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
    fn begin_transaction(&self) -> Result<Box<dyn StorageTransaction<Error> + '_>> {
        Ok(Box::new(MxTransaction::begin(self)))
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
    fn begin_transaction(&self) -> Result<Box<dyn StorageTransaction<crate::Error> + '_>> {
        self.engine().begin_transaction()
    }

    fn physical_store_evidence(&self) -> Result<PhysicalStoreEvidence> {
        self.engine().physical_store_evidence()
    }
}
