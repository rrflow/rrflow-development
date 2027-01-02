use super::{
    public_runtime_commit, Invocation, InvocationCompletion, InvocationCredential, RrdEngine,
    RrdOperation, ServiceError,
};
use rrd_contract::{
    AbortTransaction, AuditDecision, AuditPhase, BeginTransaction, CanonicalId, CloseSession,
    CommitTransaction, CorrelationId, CreateSession, EnsureVectorCollection, NamedVectorDefinition,
    PreviewTransaction, RenewSession, RequestContext, ResourceId, ResourceKind, ResourcePath,
    SecurityAction, SessionLimits, TransactionMutation, TransactionState, VectorMemoryTier,
    VectorSearchMetric, VectorValueKind,
};
use rrflow_core::digest;
use rrflow_kv::{ControlTransition, StorageEngine};
use rrflow_security::{Principal, PrincipalKind, ResourceGrant, SecurityRepository, SecurityState};
use serde_json::Value;

const TOKEN_KEY: [u8; 32] = [7; 32];

fn id(value: &str) -> CorrelationId {
    CorrelationId::new(value).unwrap()
}

fn mutation_context(
    idempotency_key: &CorrelationId,
    request_id: &str,
    operation_id: &str,
) -> RequestContext {
    RequestContext {
        request_id: id(request_id),
        operation_id: id(operation_id),
        idempotency_key: Some(idempotency_key.clone()),
        deadline_unix_ms: None,
    }
}

fn instance() -> CanonicalId {
    CanonicalId::new("test-instance").unwrap()
}

fn isolated_engine() -> (tempfile::TempDir, RrdEngine) {
    let root = tempfile::tempdir().unwrap();
    let engine = RrdEngine::open(root.path(), instance(), TOKEN_KEY).unwrap();
    (root, engine)
}

fn session_request(idle_timeout_ms: u64, max_open_transactions: u16) -> CreateSession {
    CreateSession {
        limits: SessionLimits {
            idle_timeout_ms,
            absolute_timeout_ms: 10_000,
            max_open_transactions,
        },
    }
}

fn begin_request() -> BeginTransaction {
    BeginTransaction {
        scope: CanonicalId::new("claims").unwrap(),
        timeout_ms: 1_000,
    }
}

fn mutation(object: &str) -> TransactionMutation {
    TransactionMutation::AssertClaim {
        subject: CanonicalId::new("document-1").unwrap(),
        predicate: CanonicalId::new("contains").unwrap(),
        object: object.into(),
        valid_from: 1_000,
        tx_time: 1_000,
        producer: CanonicalId::new("test-runner").unwrap(),
        confidence: Some(0.9),
    }
}

fn commit_request(object: &str) -> CommitTransaction {
    let mutations = vec![mutation(object)];
    CommitTransaction {
        operation_sha256: digest::sha256_hex(&serde_json::to_vec(&mutations).unwrap()),
        mutations,
    }
}

mod attunement;
mod catalogue;
mod context;
mod current_state;
mod data_crud;
mod deployment_conformance;
mod developer_feature;
mod endpoint_configuration;
mod engram_control;
mod engram_organisation;
mod flight;
mod function;
mod host_session;
mod index_foundation;
mod installation;
mod memory;
mod metric;
mod project_configuration;
mod project_deletion;

mod installation_bootstrap;
mod installation_concurrency;
mod installation_recovery;
mod instance_registry;
mod knowledge;
mod lifecycle;
mod memory_engram;
mod native_inference;
mod observation_source;
mod observed_configuration;
mod query_admission;
mod query_parameters;
mod query_transaction;
mod reasoning_budget;
mod recovery;
mod security;
mod serving;
mod session_transactions;
mod storage_cursor;
mod subscription;
mod task;
mod transaction_stamp;
mod vector_index;
mod write_admission;
