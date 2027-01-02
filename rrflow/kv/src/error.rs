//! rrflowKV, rrflowMX, archive, and object-storage errors.

use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// Native read admission. Durable callers still need outcome reconciliation.
    ProjectedReadLimit {
        resource: rrflow_lsm::ProjectedReadResource,
        limit: u64,
        observed: u64,
    },
    SegmentHandleLimit {
        limit: usize,
        observed: usize,
    },
    SourcePageLimit {
        limit: usize,
        observed: usize,
    },
    /// Known checkpoint admission denial before a new publication.
    CheckpointLimit {
        limit: usize,
        observed: usize,
    },
    TransactionLimit {
        resource: rrflow_lsm::TransactionResource,
        limit: usize,
        observed: usize,
    },
    DiskAdmission {
        available: u64,
        required: u64,
        reserve: u64,
    },
    /// Propagated from the substrate.
    Substrate(String),
    /// An earlier build made the store, in a format this build does not read.
    EarlierStoreFormat {
        found: u64,
        current: u64,
    },
    /// Another handle already holds the database's single writer lock, so
    /// the engram is open in another process. Carries the lock's display path.
    ActiveWriter(String),
    /// Known admission rejection before this batch's domain publication.
    WriteBatchLimit {
        resource: rrflow_lsm::WriteBatchResource,
        limit: u64,
        observed: u64,
    },
    /// Maintenance pressure before the incoming batch is appended.
    RecoveryLimit {
        resource: rrflow_lsm::RecoveryResource,
        limit: u64,
        observed: u64,
    },
    ReclamationPending,
    ReclamationLimit {
        resource: rrflow_lsm::ReclamationResource,
        limit: u64,
        observed: u64,
    },
    MaintenanceLimit {
        resource: rrflow_lsm::MaintenanceResource,
        limit: u64,
        observed: u64,
    },
    /// Active mutable-state admission or read-only WAL materialization exceeded
    /// a process-local native limit. This does not classify unknown I/O errors.
    MutableLimit {
        resource: rrflow_lsm::MutableResource,
        limit: usize,
        observed: usize,
    },
    /// Claim encoding or decoding failed.
    Codec(String),
    /// Propagated from the kernel.
    Core(rrflow_core::Error),
    /// Sequence allocation overflowed. Reported rather than saturated, so that
    /// overflow cannot degrade into silent key reuse. `SPEC.md` §11 correction 2.
    SequenceOverflow,
    /// A recorded watermark was not a valid sequence value.
    CorruptWatermark(String),
    /// A projection was halted by grounding (`SPEC.md` §8.3) and refuses reads
    /// and rebuilds until an operator resets it.
    Quarantined(String),
    /// Optimistic concurrency rejected a writer that observed an older head.
    RuntimeConflict {
        expected: u64,
        actual: u64,
    },
    /// Snapshot isolation rejected a transaction because a key in its write
    /// set changed after the transaction began.
    TransactionConflict {
        snapshot_sequence: u64,
        conflicting_sequence: u64,
    },
    /// One accepted client idempotency key was rebound to different content.
    IdempotencyConflict(String),
    /// A control-plane transition observed different materialized state.
    ControlConflict(String),
    /// A relation or event named a record that is not present in its scope.
    DanglingRuntimeReference(String),
    /// A catalogue-bound retirement named no live value at its effective time.
    RuntimeTargetNotFound(String),
    /// A typed write was attempted before its scope installed a registry.
    RuntimeSchemaMissing(String),
    /// A schema update skipped or repeated a persisted revision.
    RuntimeSchemaConflict {
        expected: u64,
        actual: u64,
    },
    /// A schema-bound native index rejected an invalid definition or write.
    IndexConstraint(String),
    /// Governed-function catalogue or receipt state failed closed.
    FunctionConstraint(String),
    /// A leased snapshot is not present in the authoritative snapshot catalog.
    SnapshotNotFound(String),
    /// A leased snapshot was presented after its expiration instant.
    SnapshotExpired {
        id: String,
        expired_at: u64,
    },
    /// A caller supplied fields that do not match the persisted snapshot with
    /// the same identity.
    SnapshotMismatch(String),
    /// A stamped transaction read names a cursor that is not retained.
    ReadStampUnavailable(String),
    /// A stamped transaction read does not match the retained hash/schema state.
    ReadStampMismatch(String),
    /// A table's current copies, or what commits keep about them, are not what
    /// its versions say.
    CurrentCopyMismatch(String),
    /// A direct semantic read would examine more keys than its declared bound.
    RuntimeReadBudgetExceeded {
        limit: u64,
        observed: u64,
    },
    /// A complete log entry cannot fit the declared cold-history input budget.
    ColdHistorySourceLimit {
        limit: u64,
        observed: u64,
    },
    /// A cooperative cold-history source scan reached its deadline.
    ColdHistorySourceDeadline,
    /// Object-tier I/O or capability error.
    Object(String),
    /// A transport-classified remote failure that the bounded object retry
    /// policy may repeat. All other errors fail immediately.
    RemoteObjectTransient(String),
    /// Logical archive export, validation, or restore failed closed.
    Archive(String),
    /// A referenced immutable object is absent.
    ObjectMissing(String),
    /// Stored bytes do not match their content address.
    ObjectCorrupt {
        expected: String,
        actual: String,
    },
    /// Stored bytes match the digest but not the committed length evidence.
    ObjectLengthMismatch {
        expected: u64,
        actual: u64,
    },
    /// Deterministic failure-injection boundary used by crash tests.
    FaultInjected(&'static str),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Substrate(m) => write!(f, "substrate: {m}"),
            Error::EarlierStoreFormat { found, current } => write!(
                f,
                "this store was made by an earlier build: its format is {}, and this build reads {}. \
                 No build converts a store before a release, so it has to be made again. That loses \
                 what sessions wrote into it, such as memories, a worker's commits that were not \
                 merged, and the use of its physical backups",
                format_name(*found),
                format_name(*current)
            ),
            Error::ActiveWriter(path) => write!(f, "the database already has an active writer: {path}"),
            Error::ProjectedReadLimit { resource, limit, observed } => write!(f, "projected-read {} limit {limit} would be exceeded by {observed}", resource.as_str()),
            Error::SegmentHandleLimit { limit, observed } => write!(f, "segment open-file limit {limit} would be exceeded by {observed}"),
            Error::SourcePageLimit { limit, observed } => write!(f, "source page allocation limit {limit} would be exceeded by {observed}"),
            Error::CheckpointLimit { limit, observed } => write!(f, "checkpoint entry limit {limit} would be exceeded by {observed}"),
            Error::TransactionLimit { resource, limit, observed } => write!(f, "transaction {} limit {limit} would be exceeded by {observed}", resource.as_str()),
            Error::WriteBatchLimit { resource, limit, observed } => write!(
                f, "write batch {} limit {limit} would be exceeded by {observed}", resource.as_str()
            ),
            Error::RecoveryLimit { resource, limit, observed } => write!(f, "recovery {} limit {limit} would be exceeded by {observed}", resource.as_str()),
            Error::ReclamationPending => write!(f, "bounded reclamation has remaining work; retry before admitting another write"),
            Error::ReclamationLimit { resource, limit, observed } => write!(f, "reclamation {} limit {limit} would be exceeded by {observed}", resource.as_str()),
            Error::DiskAdmission { available, required, reserve } => write!(f, "disk admission requires {required} bytes including {reserve} recovery reserve; observed {available}"),
            Error::MaintenanceLimit { resource, limit, observed } => write!(f, "maintenance {} limit {limit} would be exceeded by {observed}", resource.as_str()),
            Error::MutableLimit { resource, limit, observed } => write!(
                f, "mutable {} limit {limit} would be exceeded by {observed}", resource.as_str()
            ),
            Error::Codec(m) => write!(f, "claim codec: {m}"),
            Error::Core(e) => write!(f, "core: {e}"),
            Error::SequenceOverflow => write!(f, "sequence allocation overflowed"),
            Error::CorruptWatermark(m) => write!(f, "corrupt sequence watermark: {m}"),
            Error::Quarantined(m) => write!(f, "quarantined: {m}"),
            Error::RuntimeConflict { expected, actual } => write!(
                f,
                "runtime commit conflict: expected cursor {expected}, actual cursor {actual}"
            ),
            Error::TransactionConflict {
                snapshot_sequence,
                conflicting_sequence,
            } => write!(
                f,
                "storage transaction conflict: snapshot sequence {snapshot_sequence}, conflicting write sequence {conflicting_sequence}"
            ),
            Error::IdempotencyConflict(key) => {
                write!(
                    f,
                    "idempotency key is already bound to different content: {key}"
                )
            }
            Error::ControlConflict(key) => write!(f, "control state changed concurrently: {key}"),
            Error::DanglingRuntimeReference(reference) => {
                write!(f, "dangling runtime reference: {reference}")
            }
            Error::RuntimeTargetNotFound(reference) => {
                write!(f, "runtime retirement target is not live: {reference}")
            }
            Error::RuntimeSchemaMissing(scope) => {
                write!(f, "runtime schema is not installed for scope {scope}")
            }
            Error::RuntimeSchemaConflict { expected, actual } => write!(
                f,
                "runtime schema conflict: expected revision {expected}, actual revision {actual}"
            ),
            Error::IndexConstraint(message) => write!(f, "index constraint: {message}"),
            Error::FunctionConstraint(message) => {
                write!(f, "governed-function constraint: {message}")
            }
            Error::SnapshotNotFound(id) => write!(f, "runtime snapshot not found: {id}"),
            Error::SnapshotExpired { id, expired_at } => {
                write!(f, "runtime snapshot {id} expired at {expired_at}")
            }
            Error::SnapshotMismatch(id) => {
                write!(
                    f,
                    "runtime snapshot {id} does not match the persisted lease"
                )
            }
            Error::ReadStampUnavailable(id) => {
                write!(f, "runtime read stamp is not retained: {id}")
            }
            Error::ReadStampMismatch(id) => {
                write!(f, "runtime read stamp does not match retained state: {id}")
            }
            Error::CurrentCopyMismatch(message) => write!(f, "current copy mismatch: {message}"),
            Error::RuntimeReadBudgetExceeded { limit, observed } => write!(
                f,
                "runtime versioned read exceeded key budget {limit}: observed {observed}"
            ),
            Error::ColdHistorySourceLimit { limit, observed } => write!(
                f,
                "cold history source exceeded serialized-byte budget {limit}: observed {observed}"
            ),
            Error::ColdHistorySourceDeadline => write!(f, "cold history source deadline exceeded"),
            Error::Object(message) => write!(f, "object store: {message}"),
            Error::RemoteObjectTransient(message) => {
                write!(f, "transient remote object store: {message}")
            }
            Error::Archive(message) => write!(f, "logical archive: {message}"),
            Error::ObjectMissing(digest) => write!(f, "object missing: {digest}"),
            Error::ObjectCorrupt { expected, actual } => write!(
                f,
                "object corrupt: expected digest {expected}, actual digest {actual}"
            ),
            Error::ObjectLengthMismatch { expected, actual } => write!(
                f,
                "object length mismatch: expected {expected}, actual {actual}"
            ),
            Error::FaultInjected(point) => write!(f, "failure injected at {point}"),
        }
    }
}

/// A store's format number as it is written in the records: `RRKV0002`.
fn format_name(format: u64) -> String {
    String::from_utf8_lossy(&format.to_be_bytes()).into_owned()
}

impl std::error::Error for Error {}

impl From<rrflow_lsm::Error> for Error {
    fn from(value: rrflow_lsm::Error) -> Self {
        match value {
            rrflow_lsm::Error::ProjectedReadLimit {
                resource,
                limit,
                observed,
            } => Self::ProjectedReadLimit {
                resource,
                limit,
                observed,
            },
            rrflow_lsm::Error::SegmentHandleLimit { limit, observed } => {
                Self::SegmentHandleLimit { limit, observed }
            }
            rrflow_lsm::Error::SourcePageLimit { limit, observed } => {
                Self::SourcePageLimit { limit, observed }
            }
            rrflow_lsm::Error::RecoveryLimit {
                resource,
                limit,
                observed,
            } => Self::RecoveryLimit {
                resource,
                limit,
                observed,
            },
            rrflow_lsm::Error::ReclamationPending => Self::ReclamationPending,
            rrflow_lsm::Error::ReclamationLimit {
                resource,
                limit,
                observed,
            } => Self::ReclamationLimit {
                resource,
                limit,
                observed,
            },
            rrflow_lsm::Error::CheckpointLimit { limit, observed } => {
                Self::CheckpointLimit { limit, observed }
            }
            rrflow_lsm::Error::TransactionLimit {
                resource,
                limit,
                observed,
            } => Self::TransactionLimit {
                resource,
                limit,
                observed,
            },
            rrflow_lsm::Error::DiskAdmission {
                available,
                required,
                reserve,
            } => Self::DiskAdmission {
                available,
                required,
                reserve,
            },
            rrflow_lsm::Error::MaintenanceLimit {
                resource,
                limit,
                observed,
            } => Self::MaintenanceLimit {
                resource,
                limit,
                observed,
            },
            rrflow_lsm::Error::MutableLimit {
                resource,
                limit,
                observed,
            } => Self::MutableLimit {
                resource,
                limit,
                observed,
            },
            rrflow_lsm::Error::WriteBatchLimit {
                resource,
                limit,
                observed,
            } => Self::WriteBatchLimit {
                resource,
                limit,
                observed,
            },
            rrflow_lsm::Error::TransactionConflict {
                snapshot_sequence,
                conflicting_sequence,
            } => Error::TransactionConflict {
                snapshot_sequence,
                conflicting_sequence,
            },
            rrflow_lsm::Error::DatabaseWriterLock { path } => {
                Error::ActiveWriter(path.display().to_string())
            }
            other => Error::Substrate(other.to_string()),
        }
    }
}

impl From<rrflow_tx::Error> for Error {
    fn from(value: rrflow_tx::Error) -> Self {
        match value {
            rrflow_tx::Error::Conflict {
                snapshot_sequence,
                conflicting_sequence,
            } => Self::TransactionConflict {
                snapshot_sequence,
                conflicting_sequence,
            },
            rrflow_tx::Error::SequenceOverflow => Self::SequenceOverflow,
            rrflow_tx::Error::Format(error) => Self::from(error),
            other => Self::Substrate(other.to_string()),
        }
    }
}

impl From<rrflow_core::Error> for Error {
    fn from(value: rrflow_core::Error) -> Self {
        Error::Core(value)
    }
}

impl From<crate::key_codec::KeyCodecError> for Error {
    fn from(value: crate::key_codec::KeyCodecError) -> Self {
        Error::Codec(value.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Error::Codec(value.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(value: std::io::Error) -> Self {
        Error::Object(value.to_string())
    }
}
