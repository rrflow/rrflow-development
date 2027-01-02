use super::*;

pub type Result<T> = std::result::Result<T, ServiceError>;

#[derive(Debug)]
pub enum ServiceError {
    Contract(String),
    Engram(String),
    Storage(String),
    StorageConflict(String),
    /// A proven-absent transaction commit whose read cursor is no longer current.
    TransactionSnapshotStale {
        expected: u64,
        actual: u64,
    },
    StorageAdmission(String),
    AdmissionCancelled,
    SessionNotFound,
    Unauthenticated,
    SessionExpired,
    TransactionNotFound,
    TransactionExpired,
    TransactionClosed,
    TransactionQuota,
    RenewalQuota,
    IdempotencyConflict,
    InvocationInProgress,
    CommitInProgress,
    WrongScope,
    OperationDigestMismatch,
    Query(String),
    Inference(String),
    InferenceBusy,
    ReasoningBudgetStopped(ReasoningBudgetStop),
    ReasoningAttemptRecorded {
        outcome_sha256: Option<String>,
    },
    TaskAttemptInvalidated(rrd_contract::TaskAttemptInvalidation),
    EndpointCallFailed {
        reason: &'static str,
        execution_may_continue: bool,
    },
    InferenceCancelled {
        execution_may_continue: bool,
    },
    InferenceDeadlineExceeded {
        execution_may_continue: bool,
    },
    Vector(String),
    VectorPressure(String),
    /// Too many wrong passwords for one principal; the detail says how long to wait.
    SignInThrottled(String),
    Changefeed(String),
    Subscription(String),
    SubscriptionNotFound,
    SubscriptionExpired {
        requested: u64,
        retention_floor: u64,
        head: u64,
    },
    SubscriptionLeaseExpired,
    SubscriptionClosed,
    SubscriptionConnectionReplaced,
    SubscriptionBackpressure,
    Backup(String),
    Function(String),
    FunctionLimit(String),
    ConfigurationLimit(String),
    ConfigurationUnavailable(String),
    ConfigurationConflict(String),
    FunctionNotFound,
    FunctionCatalogueRevisionNotFound,
    MemoryTargetNotFound,
    FlightNotFound,
    TaskNotFound,
    TaskClosed,
    MemoryNotFound,
    MemoryClosed,
    /// A developer feature that is switched off was asked for.
    DeveloperFeatureOff(&'static str),
    SeatNotRepresented,
    Runtime(String),
    PermissionDenied,
    DeadlineExceeded,
    ProjectBindingMismatch,
    /// The currently observed project precondition differs from the accepted plan.
    AttunementSourceChanged,
    /// Another process holds the installed engram's single writer lock.
    EngramInUse(String),
    ClockUnavailable(ClockObservationFailure),
    ClockRollback {
        observed_at_unix_ms: u64,
        anchor_unix_ms: u64,
        maximum_rollback_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceErrorKind {
    InvalidArgument,
    NotFound,
    Unauthenticated,
    PermissionDenied,
    Conflict,
    FailedPrecondition,
    ResourceExhausted,
    DeadlineExceeded,
    Internal,
}

impl ServiceError {
    pub fn kind(&self) -> ServiceErrorKind {
        match self {
            Self::Contract(_)
            | Self::Changefeed(_)
            | Self::Subscription(_)
            | Self::Query(_)
            | Self::Inference(_)
            | Self::Function(_)
            | Self::Runtime(_)
            | Self::Vector(_)
            | Self::OperationDigestMismatch
            | Self::WrongScope => ServiceErrorKind::InvalidArgument,
            Self::SessionNotFound
            | Self::TransactionNotFound
            | Self::SubscriptionNotFound
            | Self::FunctionNotFound
            | Self::MemoryTargetNotFound
            | Self::FlightNotFound
            | Self::MemoryNotFound
            | Self::TaskNotFound => ServiceErrorKind::NotFound,
            Self::Unauthenticated => ServiceErrorKind::Unauthenticated,
            Self::PermissionDenied => ServiceErrorKind::PermissionDenied,
            Self::IdempotencyConflict
            | Self::InvocationInProgress
            | Self::ConfigurationConflict(_) => ServiceErrorKind::Conflict,
            Self::SessionExpired
            | Self::TransactionExpired
            | Self::TransactionClosed
            | Self::CommitInProgress
            | Self::SubscriptionExpired { .. }
            | Self::SubscriptionLeaseExpired
            | Self::SubscriptionClosed
            | Self::TaskClosed
            | Self::MemoryClosed
            | Self::DeveloperFeatureOff(_)
            | Self::SubscriptionConnectionReplaced
            | Self::FunctionCatalogueRevisionNotFound
            | Self::SeatNotRepresented
            | Self::ClockUnavailable(_)
            | Self::ClockRollback { .. }
            | Self::AdmissionCancelled
            | Self::InferenceCancelled { .. }
            | Self::ReasoningBudgetStopped(_)
            | Self::ReasoningAttemptRecorded { .. }
            | Self::TaskAttemptInvalidated(_)
            | Self::EndpointCallFailed { .. }
            | Self::ProjectBindingMismatch
            | Self::AttunementSourceChanged
            | Self::EngramInUse(_)
            | Self::ConfigurationUnavailable(_) => ServiceErrorKind::FailedPrecondition,
            Self::TransactionQuota
            | Self::StorageAdmission(_)
            | Self::InferenceBusy
            | Self::RenewalQuota
            | Self::SubscriptionBackpressure
            | Self::FunctionLimit(_)
            | Self::ConfigurationLimit(_)
            | Self::SignInThrottled(_)
            | Self::VectorPressure(_) => ServiceErrorKind::ResourceExhausted,
            Self::DeadlineExceeded | Self::InferenceDeadlineExceeded { .. } => {
                ServiceErrorKind::DeadlineExceeded
            }
            Self::StorageConflict(_) | Self::TransactionSnapshotStale { .. } => {
                ServiceErrorKind::Conflict
            }
            Self::Storage(_) | Self::Backup(_) | Self::Engram(_) => ServiceErrorKind::Internal,
        }
    }

    pub fn retryable(&self) -> bool {
        matches!(
            self,
            Self::StorageConflict(_) | Self::InvocationInProgress | Self::InferenceBusy
        )
    }
}

impl fmt::Display for ServiceError {
    /// A plain sentence for the person or client reading the refusal: the
    /// subject, then the detail. The HTTP `code` carries the error's kind.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (subject, detail): (&str, &str) = match self {
            Self::Contract(detail) => ("contract", detail),
            Self::Engram(detail) => ("engram", detail),
            Self::Storage(detail) => ("storage", detail),
            Self::StorageConflict(detail) => ("storage conflict", detail),
            Self::StorageAdmission(detail) => ("storage admission", detail),
            Self::Query(detail) => ("query", detail),
            Self::Inference(detail) => ("inference", detail),
            Self::Vector(detail) => ("vector", detail),
            Self::VectorPressure(detail) => ("vector pressure", detail),
            Self::SignInThrottled(detail) => ("sign-in throttled", detail),
            Self::Changefeed(detail) => ("changefeed", detail),
            Self::Subscription(detail) => ("subscription", detail),
            Self::Backup(detail) => ("backup", detail),
            Self::Function(detail) => ("function", detail),
            Self::FunctionLimit(detail) => ("function limit", detail),
            Self::ConfigurationLimit(detail) => ("configuration limit", detail),
            Self::ConfigurationUnavailable(detail) => ("configuration unavailable", detail),
            Self::ConfigurationConflict(detail) => ("configuration conflict", detail),
            Self::Runtime(detail) => ("runtime", detail),
            Self::EngramInUse(detail) => {
                return write!(f, "the installed engram is already open in another process ({detail})")
            }
            Self::TransactionSnapshotStale { expected, actual } => {
                return write!(
                    f,
                    "transaction snapshot is stale: read at cursor {expected}, current cursor {actual}"
                )
            }
            Self::ReasoningBudgetStopped(stop) => {
                return write!(f, "reasoning budget stopped: {}", words(stop))
            }
            Self::ReasoningAttemptRecorded { outcome_sha256 } => {
                return match outcome_sha256 {
                    Some(digest) => write!(f, "reasoning attempt already recorded with outcome {digest}"),
                    None => f.write_str("reasoning attempt already recorded"),
                }
            }
            Self::TaskAttemptInvalidated(reason) => {
                return write!(f, "task attempt invalidated: {}", words(reason))
            }
            Self::EndpointCallFailed { reason, execution_may_continue } => {
                return write!(f, "endpoint call failed: {reason}{}", continuing(*execution_may_continue))
            }
            Self::InferenceCancelled { execution_may_continue } => {
                return write!(f, "inference cancelled{}", continuing(*execution_may_continue))
            }
            Self::InferenceDeadlineExceeded { execution_may_continue } => {
                return write!(f, "inference deadline exceeded{}", continuing(*execution_may_continue))
            }
            Self::SubscriptionExpired { requested, retention_floor, head } => {
                return write!(
                    f,
                    "subscription cursor {requested} has expired: retained history starts at {retention_floor}, head is {head}"
                )
            }
            Self::ClockUnavailable(failure) => {
                return write!(f, "host clock is unavailable: {}", words(failure))
            }
            Self::ClockRollback {
                observed_at_unix_ms,
                anchor_unix_ms,
                maximum_rollback_ms,
            } => {
                return write!(
                    f,
                    "host clock rollback exceeds policy: observed {observed_at_unix_ms}, installation anchor {anchor_unix_ms}, maximum rollback {maximum_rollback_ms} ms"
                )
            }
            Self::AdmissionCancelled => return f.write_str("admission cancelled"),
            Self::SessionNotFound => return f.write_str("session not found"),
            Self::Unauthenticated => return f.write_str("unauthenticated"),
            Self::SessionExpired => return f.write_str("session expired"),
            Self::TransactionNotFound => return f.write_str("transaction not found"),
            Self::TransactionExpired => return f.write_str("transaction expired"),
            Self::TransactionClosed => return f.write_str("transaction closed"),
            Self::TransactionQuota => return f.write_str("transaction quota reached"),
            Self::RenewalQuota => return f.write_str("renewal quota reached"),
            Self::IdempotencyConflict => {
                return f.write_str("idempotency key is already bound to different content")
            }
            Self::InvocationInProgress => return f.write_str("invocation in progress"),
            Self::CommitInProgress => return f.write_str("commit in progress"),
            Self::WrongScope => return f.write_str("wrong scope"),
            Self::OperationDigestMismatch => return f.write_str("operation digest mismatch"),
            Self::InferenceBusy => return f.write_str("inference busy"),
            Self::SubscriptionNotFound => return f.write_str("subscription not found"),
            Self::SubscriptionLeaseExpired => return f.write_str("subscription lease expired"),
            Self::SubscriptionClosed => return f.write_str("subscription closed"),
            Self::SubscriptionConnectionReplaced => {
                return f.write_str("subscription connection replaced")
            }
            Self::SubscriptionBackpressure => return f.write_str("subscription backpressure"),
            Self::FunctionNotFound => return f.write_str("function not found"),
            Self::FunctionCatalogueRevisionNotFound => {
                return f.write_str("function catalogue revision not found")
            }
            Self::MemoryTargetNotFound => return f.write_str("memory target not found"),
            Self::FlightNotFound => return f.write_str("flight not found"),
            Self::TaskNotFound => return f.write_str("task not found"),
            Self::TaskClosed => return f.write_str("task closed"),
            Self::MemoryNotFound => return f.write_str("memory not found"),
            Self::MemoryClosed => return f.write_str("memory closed"),
            Self::DeveloperFeatureOff(key) => {
                return write!(f, "developer feature {key} is off")
            }
            Self::SeatNotRepresented => return f.write_str("seat not represented"),
            Self::PermissionDenied => return f.write_str("permission denied"),
            Self::DeadlineExceeded => return f.write_str("deadline exceeded"),
            Self::ProjectBindingMismatch => return f.write_str("project binding mismatch"),
            Self::AttunementSourceChanged => {
                return f.write_str("the project changed since the attunement plan was accepted")
            }
        };
        write!(f, "{subject}: {detail}")
    }
}

/// `StepLimit` as "step limit".
fn words(value: &impl fmt::Debug) -> String {
    let name = format!("{value:?}");
    let mut out = String::with_capacity(name.len() + 4);
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 {
            out.push(' ');
        }
        out.push(character.to_ascii_lowercase());
    }
    out
}

fn continuing(execution_may_continue: bool) -> &'static str {
    if execution_may_continue {
        " (execution may continue)"
    } else {
        ""
    }
}

impl std::error::Error for ServiceError {}

impl From<rrflow_kv::Error> for ServiceError {
    fn from(value: rrflow_kv::Error) -> Self {
        let message = value.to_string();
        match value {
            // Owner exhaustion or source-page pressure can obstruct an already
            // published commit. Only a proven-absent outcome permits rejection.
            rrflow_kv::Error::TransactionLimit { .. }
            | rrflow_kv::Error::SegmentHandleLimit { .. }
            | rrflow_kv::Error::SourcePageLimit { .. }
            | rrflow_kv::Error::ProjectedReadLimit { .. } => Self::Storage(message),
            rrflow_kv::Error::WriteBatchLimit { .. }
            | rrflow_kv::Error::MutableLimit { .. }
            | rrflow_kv::Error::MaintenanceLimit { .. }
            | rrflow_kv::Error::DiskAdmission { .. }
            | rrflow_kv::Error::CheckpointLimit { .. }
            | rrflow_kv::Error::RecoveryLimit { .. }
            | rrflow_kv::Error::ReclamationPending
            | rrflow_kv::Error::ReclamationLimit { .. } => Self::StorageAdmission(message),
            rrflow_kv::Error::RuntimeReadBudgetExceeded { .. } => Self::ConfigurationLimit(message),
            rrflow_kv::Error::IndexConstraint(_) => Self::Query(message),
            rrflow_kv::Error::ActiveWriter(_) => Self::EngramInUse(message),
            rrflow_kv::Error::RuntimeConflict { .. }
            | rrflow_kv::Error::RuntimeSchemaConflict { .. }
            | rrflow_kv::Error::IdempotencyConflict(_)
            | rrflow_kv::Error::ControlConflict(_)
            | rrflow_kv::Error::ReadStampMismatch(_) => Self::StorageConflict(message),
            _ => Self::Storage(message),
        }
    }
}

impl From<rrflow_engram::Error> for ServiceError {
    fn from(value: rrflow_engram::Error) -> Self {
        Self::Engram(value.to_string())
    }
}

impl From<rrflow_security::Error> for ServiceError {
    fn from(value: rrflow_security::Error) -> Self {
        match value {
            rrflow_security::Error::Unauthenticated | rrflow_security::Error::PrincipalNotFound => {
                Self::Unauthenticated
            }
            rrflow_security::Error::PermissionDenied | rrflow_security::Error::NotInitialized => {
                Self::PermissionDenied
            }
            rrflow_security::Error::Invalid(message) => Self::Contract(message),
            rrflow_security::Error::IdempotencyConflict
            | rrflow_security::Error::AlreadyInitialized => Self::IdempotencyConflict,
            rrflow_security::Error::Store(error) => Self::from(error),
        }
    }
}

impl From<rrflow_cld::Error> for ServiceError {
    fn from(error: rrflow_cld::Error) -> Self {
        match error {
            rrflow_cld::Error::Budget(message) => Self::ConfigurationLimit(message),
            rrflow_cld::Error::DeadlineExceeded(_) => Self::DeadlineExceeded,
            other => Self::Storage(other.to_string()),
        }
    }
}

impl From<rrflow_ql::Error> for ServiceError {
    fn from(error: rrflow_ql::Error) -> Self {
        match error {
            rrflow_ql::Error::StorageAdmission(message) => Self::StorageAdmission(message),
            rrflow_ql::Error::Budget(message) => Self::ConfigurationLimit(message),
            rrflow_ql::Error::DeadlineExceeded(_) => Self::DeadlineExceeded,
            rrflow_ql::Error::Conflict(message) => Self::StorageConflict(message),
            other => Self::Query(other.to_string()),
        }
    }
}

/// Preserve the existing query error surface while carrying native admission
/// through storage reads that precede the query pipeline.
pub(super) fn query_storage_error(error: rrflow_kv::Error) -> ServiceError {
    match error {
        rrflow_kv::Error::SegmentHandleLimit { .. }
        | rrflow_kv::Error::SourcePageLimit { .. }
        | rrflow_kv::Error::ProjectedReadLimit { .. } => {
            ServiceError::StorageAdmission(error.to_string())
        }
        other => ServiceError::Query(other.to_string()),
    }
}

/// Known read-only acquisition can report pressure without asserting a durable
/// effect was rejected. Durable callers must use the ordinary conversion.
pub(super) fn storage_read_error(error: rrflow_kv::Error) -> ServiceError {
    match error {
        rrflow_kv::Error::SegmentHandleLimit { .. }
        | rrflow_kv::Error::SourcePageLimit { .. }
        | rrflow_kv::Error::ProjectedReadLimit { .. } => {
            ServiceError::StorageAdmission(error.to_string())
        }
        other => ServiceError::from(other),
    }
}
