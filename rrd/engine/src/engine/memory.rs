//! Memories: governed, durable records of one thing worth remembering.
//!
//! A memory is one strict `rrflow-memory` record in the canonical runtime log:
//! one version when it is saved and a second, final version when it is closed.
//! The body is kept as given. A closed memory is never removed; it keeps its
//! body and gains the time it closed, the reason, and the memory that replaced
//! it when there is one. A save that replaces an open memory closes it in the
//! same commit, so there is no moment at which both or neither is current.
//!
//! Every write takes the writer slot before it reads, so memories saved by
//! several processes at the same moment queue behind one another and none is
//! refused for having raced another writer.

use super::flight::{public_read_stamp, read_budget};
use super::*;
use rrd_contract::{
    CloseMemory, ListMemories, MemoryPage, MemoryReadResult, MemoryRecord, MemoryResult,
    ReadMemory, SaveMemory, MEMORY_FORMAT_VERSION, MEMORY_KIND,
};
use rrflow_kv::{Repositories, RuntimeVersionedSource};
use std::collections::BTreeSet;

/// Write attempts before a persistent cursor race is reported as a conflict.
/// With the writer slot held the race is not expected; the bound stands so a
/// fault cannot loop.
const MAX_MEMORY_COMMIT_ATTEMPTS: u8 = 3;
/// Direct-read key budget for a write's own identity reads. A memory row has
/// at most two versions.
const MEMORY_WRITE_READ_KEYS: u64 = 4_096;

impl RrdEngine {
    /// Saves one memory. The same session and idempotency key name the same
    /// memory, so a replayed save returns the recorded row.
    pub fn save_memory(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &SaveMemory,
        context: &RequestContext,
        now: u64,
    ) -> Result<MemoryResult> {
        let (request_id, operation_id) =
            (context.request_id.as_str(), context.operation_id.as_str());
        let idempotency_key = context.idempotency_key.as_ref().ok_or_else(|| {
            ServiceError::Contract("saving a memory requires an idempotency key".into())
        })?;
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::MemoryWrite,
            now,
            request_id,
            operation_id,
        )?;
        let writer = session.principal_id;
        let scope = self.query_scope(&request.scope)?;
        let operation_sha256 = operation_digest(request)?;
        let memory_id = memory_id(&self.instance, session_id, idempotency_key)?;
        let reference = memory_reference(&memory_id)?;
        if request.replaces.as_ref() == Some(&memory_id) {
            return Err(ServiceError::Contract(
                "a memory does not replace itself".into(),
            ));
        }

        let mut permit = self.admit_transaction(request, request_id, operation_id)?;
        for _ in 0..MAX_MEMORY_COMMIT_ATTEMPTS {
            let read = self.storage.runtime().read_stamp(&scope)?;
            let current_schema = self.storage.runtime().schema(&scope)?;
            if current_schema.as_ref().map(|schema| schema.revision) != read.schema_revision {
                continue;
            }
            let registered = current_schema.as_ref().is_some_and(|schema| {
                schema
                    .records
                    .keys()
                    .any(|kind| kind.as_str() == MEMORY_KIND)
            });
            if registered {
                let existing = self.read_memory_versions(
                    &read,
                    &request.scope,
                    &reference,
                    MEMORY_WRITE_READ_KEYS,
                )?;
                if let Some(memory) = existing.memory {
                    if memory.operation_sha256 != operation_sha256 {
                        return Err(ServiceError::IdempotencyConflict);
                    }
                    return Ok(MemoryResult {
                        memory,
                        idempotent_replay: true,
                    });
                }
            }

            let mut mutations = Vec::with_capacity(3);
            let mut registry = current_schema
                .clone()
                .unwrap_or_else(|| RuntimeSchemaRegistry::empty(1, "install the memory table"));
            if register_memory_schema(&mut registry)? {
                if let Some(current) = &current_schema {
                    registry.revision = current.revision.checked_add(1).ok_or_else(|| {
                        ServiceError::Contract("runtime schema revision overflowed".into())
                    })?;
                    registry.migration = "install the memory table".into();
                }
                mutations.push(RuntimeMutation::Schema { registry });
            }
            // The memory this one replaces closes in the same commit.
            if let Some(replaced_id) = &request.replaces {
                let replaced_reference = memory_reference(replaced_id)?;
                let replaced = if registered {
                    self.read_memory_versions(
                        &read,
                        &request.scope,
                        &replaced_reference,
                        MEMORY_WRITE_READ_KEYS,
                    )?
                    .memory
                } else {
                    None
                }
                .ok_or(ServiceError::MemoryNotFound)?;
                if replaced.is_closed() {
                    return Err(ServiceError::MemoryClosed);
                }
                let closed = MemoryRecord {
                    closed_at_unix_ms: Some(now.max(replaced.recorded_at_unix_ms)),
                    closed_reason: Some("replaced".into()),
                    replaced_by: Some(memory_id.clone()),
                    known_at_cursor: read.commit_cursor + 1 + mutations.len() as u64,
                    ..replaced
                };
                closed
                    .validate()
                    .map_err(|error| ServiceError::Contract(error.to_string()))?;
                mutations.push(memory_mutation(&replaced_reference, &closed));
            }
            let memory_cursor = read.commit_cursor + 1 + mutations.len() as u64;
            let memory = MemoryRecord {
                format_version: MEMORY_FORMAT_VERSION,
                memory_id: memory_id.clone(),
                scope: request.scope.clone(),
                kind: request.kind.clone(),
                body: request.body.clone(),
                source: request.source.clone(),
                writer: writer.clone(),
                true_from_unix_ms: request.true_from_unix_ms.unwrap_or(now),
                recorded_at_unix_ms: now,
                replaces: request.replaces.clone(),
                closed_at_unix_ms: None,
                closed_reason: None,
                replaced_by: None,
                idempotency_key: idempotency_key.clone(),
                operation_sha256: operation_sha256.clone(),
                memory_cursor,
                known_at_cursor: memory_cursor,
            };
            memory
                .validate()
                .map_err(|error| ServiceError::Contract(error.to_string()))?;
            mutations.push(memory_mutation(&reference, &memory));
            let commit = memory_commit(&scope, session_id, now, &read, mutations);
            if self.commit_memory(&commit, memory_cursor, &mut permit)? {
                return Ok(MemoryResult {
                    memory,
                    idempotent_replay: false,
                });
            }
        }
        Err(ServiceError::StorageConflict(format!(
            "memory save lost the runtime cursor race in all {MAX_MEMORY_COMMIT_ATTEMPTS} attempts"
        )))
    }

    /// Closes an open memory and keeps it. Closing a memory again with the same
    /// reason replays the close; any other close of a closed memory fails.
    pub fn close_memory(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &CloseMemory,
        context: &RequestContext,
        now: u64,
    ) -> Result<MemoryResult> {
        let (request_id, operation_id) =
            (context.request_id.as_str(), context.operation_id.as_str());
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::MemoryWrite,
            now,
            request_id,
            operation_id,
        )?;
        let scope = self.query_scope(&request.scope)?;
        let reference = memory_reference(&request.memory_id)?;

        let mut permit = self.admit_transaction(request, request_id, operation_id)?;
        for _ in 0..MAX_MEMORY_COMMIT_ATTEMPTS {
            let read = self.storage.runtime().read_stamp(&scope)?;
            let current_schema = self.storage.runtime().schema(&scope)?;
            if current_schema.as_ref().map(|schema| schema.revision) != read.schema_revision {
                continue;
            }
            if !current_schema.as_ref().is_some_and(|schema| {
                schema
                    .records
                    .keys()
                    .any(|kind| kind.as_str() == MEMORY_KIND)
            }) {
                return Err(ServiceError::MemoryNotFound);
            }
            let current = self
                .read_memory_versions(&read, &request.scope, &reference, MEMORY_WRITE_READ_KEYS)?
                .memory
                .ok_or(ServiceError::MemoryNotFound)?;
            if current.is_closed() {
                if current.closed_reason == request.reason && current.replaced_by.is_none() {
                    return Ok(MemoryResult {
                        memory: current,
                        idempotent_replay: true,
                    });
                }
                return Err(ServiceError::MemoryClosed);
            }
            let closed_cursor = read.commit_cursor + 1;
            let memory = MemoryRecord {
                closed_at_unix_ms: Some(now.max(current.recorded_at_unix_ms)),
                closed_reason: request.reason.clone(),
                known_at_cursor: closed_cursor,
                ..current
            };
            memory
                .validate()
                .map_err(|error| ServiceError::Contract(error.to_string()))?;
            let mutations = vec![memory_mutation(&reference, &memory)];
            let commit = memory_commit(&scope, session_id, now, &read, mutations);
            if self.commit_memory(&commit, closed_cursor, &mut permit)? {
                return Ok(MemoryResult {
                    memory,
                    idempotent_replay: false,
                });
            }
        }
        Err(ServiceError::StorageConflict(format!(
            "memory close lost the runtime cursor race in all {MAX_MEMORY_COMMIT_ATTEMPTS} attempts"
        )))
    }

    /// Bounded page of memories in the order they were saved, at one read stamp.
    pub fn list_memories(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ListMemories,
        context: &RequestContext,
        now: u64,
    ) -> Result<MemoryPage> {
        let (request_id, operation_id) =
            (context.request_id.as_str(), context.operation_id.as_str());
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::MemoryContextRead,
            now,
            request_id,
            operation_id,
        )?;
        let scope = self.query_scope(&request.scope)?;
        let read = self.storage.runtime().read_stamp(&scope)?;
        let direct = self.storage.runtime().read_versioned(
            &read,
            &[RuntimeVersionedSource::Records {
                kind: Some(memory_kind()?),
            }],
            read_budget(request.max_storage_keys)?,
        )?;
        let selected_versions = version_count(direct.changes.len())?;
        let mut rows = BTreeMap::<RuntimeRef, MemoryVersions>::new();
        for change in &direct.changes {
            let RuntimeMutation::Record { record } = &change.mutation else {
                continue;
            };
            rows.entry(record.reference.clone())
                .or_default()
                .observe(change.cursor, record);
        }
        let mut memories = rows
            .into_values()
            .filter(|versions| versions.first_cursor > request.after_cursor)
            .map(|versions| versions.memory(&request.scope))
            .collect::<Result<Vec<_>>>()?;
        memories.retain(|memory| {
            (request.include_closed || !memory.is_closed())
                && request
                    .kind
                    .as_ref()
                    .is_none_or(|kind| *kind == memory.kind)
        });
        memories.sort_by_key(|memory| memory.memory_cursor);
        let limit = usize::from(request.limit);
        let truncated = memories.len() > limit;
        memories.truncate(limit);
        let page = MemoryPage {
            scope: request.scope.clone(),
            read: public_read_stamp(&read),
            requested_after_cursor: request.after_cursor,
            memories,
            truncated,
            selected_versions,
            read_evidence: crate::runtime::public_read_evidence(direct.evidence)?,
        };
        page.validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        Ok(page)
    }

    /// One memory, open or closed, at one read stamp.
    pub fn read_memory(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ReadMemory,
        context: &RequestContext,
        now: u64,
    ) -> Result<MemoryReadResult> {
        let (request_id, operation_id) =
            (context.request_id.as_str(), context.operation_id.as_str());
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::MemoryContextRead,
            now,
            request_id,
            operation_id,
        )?;
        let scope = self.query_scope(&request.scope)?;
        let read = self.storage.runtime().read_stamp(&scope)?;
        let versions = self.read_memory_versions(
            &read,
            &request.scope,
            &memory_reference(&request.memory_id)?,
            request.max_storage_keys,
        )?;
        let result = MemoryReadResult {
            memory: versions.memory.ok_or(ServiceError::MemoryNotFound)?,
            read: public_read_stamp(&read),
            selected_versions: versions.selected_versions,
            read_evidence: versions.read_evidence,
        };
        result
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        Ok(result)
    }

    /// The row's own identity history at one stamp: at most two versions.
    fn read_memory_versions(
        &self,
        read: &ReadStamp,
        scope: &str,
        reference: &RuntimeRef,
        max_storage_keys: u64,
    ) -> Result<MemoryRead> {
        let direct = self.storage.runtime().read_versioned(
            read,
            &[RuntimeVersionedSource::Identity {
                model: RuntimeLogicalModel::GraphNode,
                reference: reference.clone(),
            }],
            read_budget(max_storage_keys)?,
        )?;
        let mut versions = MemoryVersions::default();
        for change in &direct.changes {
            if let RuntimeMutation::Record { record } = &change.mutation {
                if record.reference == *reference {
                    versions.observe(change.cursor, record);
                }
            }
        }
        Ok(MemoryRead {
            memory: if versions.first_cursor == 0 {
                None
            } else {
                Some(versions.memory(scope)?)
            },
            selected_versions: version_count(direct.changes.len())?,
            read_evidence: crate::runtime::public_read_evidence(direct.evidence)?,
        })
    }

    /// Commits one memory write under the writer slot the caller holds.
    /// `Ok(false)` reports a lost cursor race the caller retries.
    fn commit_memory(
        &self,
        commit: &RuntimeCommit,
        last_cursor: u64,
        permit: &mut super::transaction_admission::TransactionPermit<'_>,
    ) -> Result<bool> {
        let last_offset = commit.mutations.len() as u64 - 1;
        commit.validate().map_err(core_contract)?;
        permit.charge(
            commit,
            self.engram_configuration
                .storage
                .transaction_admission_bytes,
        )?;
        match self.storage.runtime().commit(commit) {
            Ok(outcome) => {
                if outcome.first_cursor + last_offset != last_cursor {
                    return Err(ServiceError::Storage(format!(
                        "memory record cursor {last_cursor} disagrees with commit cursor {}",
                        outcome.first_cursor + last_offset
                    )));
                }
                Ok(true)
            }
            Err(rrflow_kv::Error::RuntimeConflict { .. }) => Ok(false),
            Err(error) => Err(error.into()),
        }
    }
}

/// One memory write at its read stamp, by the session that asked for it.
fn memory_commit(
    scope: &ScopeId,
    session_id: &CorrelationId,
    now: u64,
    read: &ReadStamp,
    mutations: Vec<RuntimeMutation>,
) -> RuntimeCommit {
    RuntimeCommit {
        scope: scope.clone(),
        at: now,
        actor: format!("session:{}", session_id.as_str()),
        expected_cursor: read.commit_cursor,
        mutations,
    }
}

struct MemoryRead {
    memory: Option<MemoryRecord>,
    selected_versions: u64,
    read_evidence: rrd_contract::ReadEvidence,
}

/// The versions of one memory row seen at a read stamp. The first version
/// fixes the order of saving; the latest version is the current projection.
#[derive(Default)]
struct MemoryVersions {
    first_cursor: u64,
    latest_cursor: u64,
    latest: Option<RuntimeRecord>,
}

impl MemoryVersions {
    fn observe(&mut self, cursor: u64, record: &RuntimeRecord) {
        if self.first_cursor == 0 || cursor < self.first_cursor {
            self.first_cursor = cursor;
        }
        if cursor >= self.latest_cursor {
            self.latest_cursor = cursor;
            self.latest = Some(record.clone());
        }
    }

    fn memory(self, scope: &str) -> Result<MemoryRecord> {
        let latest = self
            .latest
            .ok_or_else(|| ServiceError::Storage("memory row has no version".into()))?;
        public_memory(&latest, scope, self.first_cursor, self.latest_cursor)
    }
}

/// Deterministic identity: one session and one idempotency key name exactly
/// one memory, so a replayed save finds its row without a receipt store.
fn memory_id(
    instance: &CanonicalId,
    session_id: &CorrelationId,
    idempotency_key: &CorrelationId,
) -> Result<CanonicalId> {
    let identity = digest::sha256_hex(
        format!(
            "rrd-memory-v1\0{}\0{}\0{}",
            instance.as_str(),
            session_id.as_str(),
            idempotency_key.as_str()
        )
        .as_bytes(),
    );
    CanonicalId::new(format!("memory-{identity}"))
        .map_err(|error| ServiceError::Contract(error.to_string()))
}

fn memory_reference(memory_id: &CanonicalId) -> Result<RuntimeRef> {
    RuntimeRef::new(MEMORY_KIND, memory_id.as_str()).map_err(core_contract)
}

fn memory_kind() -> Result<RuntimeType> {
    RuntimeType::new(MEMORY_KIND).map_err(core_contract)
}

/// Installs the canonical memory record table. The caller owns the revision
/// bump because that compare-and-swap belongs to its read stamp.
fn register_memory_schema(registry: &mut RuntimeSchemaRegistry) -> Result<bool> {
    use RuntimeValueType::{Digest, String as Text, Unsigned};
    let required = RuntimePropertySchema::required;
    let optional = RuntimePropertySchema::optional;
    registry
        .define_record_table(
            memory_kind()?,
            RuntimeLogicalModel::GraphNode,
            RuntimeRecordSchema {
                properties: [
                    ("format_version", required(Unsigned)),
                    ("kind", required(Text)),
                    ("body", required(Text)),
                    ("source", optional(Text)),
                    ("writer", optional(Text)),
                    ("true_from_unix_ms", required(Unsigned)),
                    ("recorded_at_unix_ms", required(Unsigned)),
                    ("replaces", optional(Text)),
                    ("closed_at_unix_ms", optional(Unsigned)),
                    ("closed_reason", optional(Text)),
                    ("replaced_by", optional(Text)),
                    ("idempotency_key", required(Text)),
                    ("operation_sha256", required(Digest)),
                ]
                .into_iter()
                .map(|(name, rule)| (name.to_owned(), rule))
                .collect(),
                allow_additional_properties: false,
                unique_properties: BTreeSet::new(),
            },
        )
        .map_err(core_contract)
}

/// One version of a memory row. Both versions cover the memory's whole valid
/// life; the runtime cursor, not valid time, records when a close became known.
fn memory_mutation(reference: &RuntimeRef, memory: &MemoryRecord) -> RuntimeMutation {
    let text = |value: &str| RuntimeValue::String(value.to_owned());
    let mut properties = RuntimeProperties::from([
        (
            "format_version".to_owned(),
            RuntimeValue::Unsigned(u64::from(memory.format_version)),
        ),
        ("kind".to_owned(), text(memory.kind.as_str())),
        ("body".to_owned(), text(&memory.body)),
        (
            "true_from_unix_ms".to_owned(),
            RuntimeValue::Unsigned(memory.true_from_unix_ms),
        ),
        (
            "recorded_at_unix_ms".to_owned(),
            RuntimeValue::Unsigned(memory.recorded_at_unix_ms),
        ),
        (
            "idempotency_key".to_owned(),
            text(memory.idempotency_key.as_str()),
        ),
        (
            "operation_sha256".to_owned(),
            RuntimeValue::Digest(memory.operation_sha256.clone()),
        ),
    ]);
    let optional = [
        ("source", memory.source.clone()),
        (
            "writer",
            memory.writer.as_ref().map(|id| id.as_str().to_owned()),
        ),
        (
            "replaces",
            memory.replaces.as_ref().map(|id| id.as_str().to_owned()),
        ),
        ("closed_reason", memory.closed_reason.clone()),
        (
            "replaced_by",
            memory.replaced_by.as_ref().map(|id| id.as_str().to_owned()),
        ),
    ];
    for (name, value) in optional {
        if let Some(value) = value {
            properties.insert(name.to_owned(), RuntimeValue::String(value));
        }
    }
    if let Some(closed_at) = memory.closed_at_unix_ms {
        properties.insert(
            "closed_at_unix_ms".to_owned(),
            RuntimeValue::Unsigned(closed_at),
        );
    }
    RuntimeMutation::Record {
        record: RuntimeRecord {
            reference: reference.clone(),
            valid_from: memory.recorded_at_unix_ms,
            valid_to: None,
            properties,
        },
    }
}

/// Projects one stored row. A memory row carries no scope property: the scope
/// is the runtime scope it was committed in, which every reader names.
fn public_memory(
    record: &RuntimeRecord,
    scope: &str,
    memory_cursor: u64,
    known_at_cursor: u64,
) -> Result<MemoryRecord> {
    let properties = &record.properties;
    let malformed =
        |reason: &str| ServiceError::Storage(format!("memory row is malformed: {reason}"));
    let unsigned = |name: &str| match properties.get(name) {
        Some(RuntimeValue::Unsigned(value)) => Ok(*value),
        _ => Err(malformed(&format!("{name} is missing or not unsigned"))),
    };
    let text = |name: &str| match properties.get(name) {
        Some(RuntimeValue::String(value)) => Ok(value.clone()),
        _ => Err(malformed(&format!("{name} is missing or not text"))),
    };
    let optional_text = |name: &str| match properties.get(name) {
        None => Ok(None),
        Some(RuntimeValue::String(value)) => Ok(Some(value.clone())),
        Some(_) => Err(malformed(&format!("{name} is not text"))),
    };
    let id = |value: String| CanonicalId::new(value).map_err(|error| malformed(&error.to_string()));
    let format_version = u16::try_from(unsigned("format_version")?)
        .map_err(|_| malformed("format_version exceeds u16"))?;
    if format_version != MEMORY_FORMAT_VERSION {
        return Err(malformed(&format!(
            "unsupported memory format version {format_version}"
        )));
    }
    let memory = MemoryRecord {
        format_version,
        memory_id: id(record.reference.id.as_str().to_owned())?,
        scope: scope.to_owned(),
        kind: id(text("kind")?)?,
        body: text("body")?,
        source: optional_text("source")?,
        writer: optional_text("writer")?.map(id).transpose()?,
        true_from_unix_ms: unsigned("true_from_unix_ms")?,
        recorded_at_unix_ms: unsigned("recorded_at_unix_ms")?,
        replaces: optional_text("replaces")?.map(id).transpose()?,
        closed_at_unix_ms: match properties.get("closed_at_unix_ms") {
            None => None,
            Some(RuntimeValue::Unsigned(value)) => Some(*value),
            Some(_) => return Err(malformed("closed_at_unix_ms is not unsigned")),
        },
        closed_reason: optional_text("closed_reason")?,
        replaced_by: optional_text("replaced_by")?.map(id).transpose()?,
        idempotency_key: CorrelationId::new(text("idempotency_key")?)
            .map_err(|error| malformed(&error.to_string()))?,
        operation_sha256: match properties.get("operation_sha256") {
            Some(RuntimeValue::Digest(value)) => value.clone(),
            _ => return Err(malformed("operation_sha256 is missing or not a digest")),
        },
        memory_cursor,
        known_at_cursor,
    };
    memory
        .validate()
        .map_err(|error| malformed(&error.to_string()))?;
    Ok(memory)
}

fn version_count(count: usize) -> Result<u64> {
    u64::try_from(count)
        .map_err(|_| ServiceError::Storage("selected memory versions exceed u64".into()))
}
