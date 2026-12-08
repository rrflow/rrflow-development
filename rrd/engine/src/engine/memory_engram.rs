use super::*;
use rrd_contract::{
    AssembleContext, ContextReadStamp, MemoryEngramPlan, MemoryWarp, PersistMemoryEngram,
    ProviderRepresentation, ResolveMemoryWarp, ResolveSeatIdentity, ResolvedMemoryWarp,
    SeatIdentity, MEMORY_PROVIDER_IDENTITY_KIND, MEMORY_REPRESENTS_KIND, MEMORY_SEAT_KIND,
};

impl RrdEngine {
    /// Builds canonical schema/record/relation mutations for one durable seat.
    /// The returned plan is committed through the existing authenticated data
    /// transaction API; this method creates no side registry or write path.
    #[allow(clippy::too_many_arguments)]
    pub fn plan_memory_engram(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &PersistMemoryEngram,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<MemoryEngramPlan> {
        self.authorize(
            session_id,
            token,
            SecurityAction::TransactionPreview,
            now,
            request_id,
            operation_id,
        )?;
        let scope = self.query_scope(&request.scope)?;
        let current = self.storage.runtime().schema(&scope)?;
        build_memory_engram_plan(request, current)
    }

    /// Resolves a stable `rrflow://` coordinate through the same context
    /// planner used by every other engine surface.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_memory_warp(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ResolveMemoryWarp,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<ResolvedMemoryWarp> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let (_, _, authorization) = self.authorize_resource_without_data_policy(
            session_id,
            token,
            SecurityAction::MemoryContextRead,
            &self.instance_resource(),
            now,
            request_id,
            operation_id,
        )?;
        self.query_scope(&request.scope)?;
        let warp = MemoryWarp::parse(&request.uri)
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        if warp.instance != self.instance {
            return Err(ServiceError::WrongScope);
        }
        let context = self.assemble_context_at(
            &AssembleContext {
                scope: request.scope.clone(),
                query: request.query.clone(),
                valid_at: request.valid_at,
                seeds: vec![warp.target.clone()],
                max_graph_depth: request.max_graph_depth,
                max_items: request.max_items,
                max_output_bytes: request.max_output_bytes,
                max_storage_keys: request.max_storage_keys,
            },
            authorization.as_ref(),
        )?;
        let expected = rrflow_core::result_identity::typed(
            rrflow_core::result_identity::ResultIdentityFamily::Record,
            &runtime_ref(&warp.target)?,
        );
        if !context.items.iter().any(|item| item.identity == expected) {
            return Err(ServiceError::MemoryTargetNotFound);
        }
        let resolved = ResolvedMemoryWarp {
            uri: warp.uri(),
            target: warp.target,
            context,
        };
        resolved
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        Ok(resolved)
    }

    /// Resolves a provider-independent seat as self only while at least one
    /// current provider identity represents it in the same temporal snapshot.
    #[allow(clippy::too_many_arguments)]
    pub fn resolve_seat_identity(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ResolveSeatIdentity,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<SeatIdentity> {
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
        let key_budget = usize::try_from(request.max_storage_keys)
            .map_err(|_| ServiceError::Query("seat key budget exceeds usize".into()))?;
        let RuntimeDataSnapshotRead {
            read,
            selected_versions,
            read_evidence,
            snapshot,
        } = self
            .storage
            .runtime()
            .data_snapshot(&scope, request.valid_at, key_budget)?;
        if snapshot.known_at_cursor != read.commit_cursor
            || snapshot.schema_revision != read.schema_revision.unwrap_or(0)
        {
            return Err(ServiceError::StorageConflict(
                "seat snapshot differs from its captured read stamp".into(),
            ));
        }

        let seat_reference =
            RuntimeRef::new(MEMORY_SEAT_KIND, request.seat_id.as_str()).map_err(core_contract)?;
        let seat = snapshot
            .records
            .iter()
            .find(|entry| entry.value.reference == seat_reference)
            .ok_or(ServiceError::MemoryTargetNotFound)?;
        let display_name = required_string(&seat.value.properties, "display_name")?;
        let purpose = required_string(&seat.value.properties, "purpose")?;
        let provider_records = snapshot
            .records
            .iter()
            .filter(|entry| entry.value.reference.kind.as_str() == MEMORY_PROVIDER_IDENTITY_KIND)
            .map(|entry| (entry.value.reference.clone(), &entry.value))
            .collect::<BTreeMap<_, _>>();
        let mut representations = Vec::new();
        for relation in snapshot.relations.iter().filter(|entry| {
            entry.value.reference.kind.as_str() == MEMORY_REPRESENTS_KIND
                && entry.value.to == seat_reference
        }) {
            let Some(provider_identity) = provider_records.get(&relation.value.from) else {
                return Err(ServiceError::Storage(
                    "seat representation references a missing provider identity".into(),
                ));
            };
            let provider =
                CanonicalId::new(required_string(&provider_identity.properties, "provider")?)
                    .map_err(|error| ServiceError::Storage(error.to_string()))?;
            let subject_sha256 = required_digest(&provider_identity.properties, "subject_sha256")?;
            representations.push(ProviderRepresentation {
                id: canonical(relation.value.reference.id.as_str())?,
                provider_identity: canonical(provider_identity.reference.id.as_str())?,
                provider,
                subject_sha256,
            });
        }
        representations.sort_by(|left, right| left.id.cmp(&right.id));
        if representations.is_empty() {
            return Err(ServiceError::SeatNotRepresented);
        }
        let identity = SeatIdentity {
            uri: MemoryWarp::new(
                self.instance.clone(),
                DataReference {
                    kind: canonical(MEMORY_SEAT_KIND)?,
                    id: request.seat_id.clone(),
                },
            )
            .uri(),
            seat_id: request.seat_id.clone(),
            display_name,
            purpose,
            representations,
            read: ContextReadStamp {
                runtime_manifest_sha256: read.manifest_id,
                runtime_cursor: read.commit_cursor,
                schema_revision: read.schema_revision,
                catalogue_revision: read.catalog_revision,
            },
            selected_versions,
            read_evidence: crate::runtime::public_read_evidence(read_evidence)?,
        };
        identity
            .validate()
            .map_err(|error| ServiceError::Storage(error.to_string()))?;
        Ok(identity)
    }
}

/// Pure canonical memory-engram planner used by both authenticated previews
/// and the cold-start transaction. It performs no authentication or I/O.
pub(crate) fn build_memory_engram_plan(
    request: &PersistMemoryEngram,
    current: Option<RuntimeSchemaRegistry>,
) -> Result<MemoryEngramPlan> {
    request
        .validate()
        .map_err(|error| ServiceError::Contract(error.to_string()))?;
    let (schema, schema_changed) = memory_engram_schema(current)?;
    let mut mutations = Vec::with_capacity(2 + request.representations.len() * 2);
    if schema_changed {
        mutations.push(TransactionMutation::PutSchema {
            schema: public_schema(&schema),
        });
    }
    mutations.push(TransactionMutation::PutRecord {
        reference: DataReference {
            kind: canonical(MEMORY_SEAT_KIND)?,
            id: request.seat.id.clone(),
        },
        valid_from: request.valid_from,
        valid_to: None,
        properties: BTreeMap::from([
            (
                "display_name".into(),
                QueryValue::String(request.seat.display_name.clone()),
            ),
            (
                "purpose".into(),
                QueryValue::String(request.seat.purpose.clone()),
            ),
        ]),
    });
    let mut representations = request.representations.clone();
    representations.sort_by(|left, right| left.id.cmp(&right.id));
    for representation in representations {
        let provider_reference = DataReference {
            kind: canonical(MEMORY_PROVIDER_IDENTITY_KIND)?,
            id: representation.provider_identity,
        };
        mutations.push(TransactionMutation::PutRecord {
            reference: provider_reference.clone(),
            valid_from: request.valid_from,
            valid_to: None,
            properties: BTreeMap::from([
                (
                    "provider".into(),
                    QueryValue::String(representation.provider.to_string()),
                ),
                (
                    "subject_sha256".into(),
                    QueryValue::Digest(representation.subject_sha256),
                ),
            ]),
        });
        mutations.push(TransactionMutation::PutRelation {
            reference: DataReference {
                kind: canonical(MEMORY_REPRESENTS_KIND)?,
                id: representation.id,
            },
            from: provider_reference,
            to: DataReference {
                kind: canonical(MEMORY_SEAT_KIND)?,
                id: request.seat.id.clone(),
            },
            valid_from: request.valid_from,
            valid_to: None,
            properties: BTreeMap::new(),
        });
    }
    let plan = MemoryEngramPlan {
        operation_sha256: transaction_operation_sha256(&mutations),
        mutations,
    };
    plan.validate()
        .map_err(|error| ServiceError::Contract(error.to_string()))?;
    Ok(plan)
}

/// The engine-owned memory engram tables, written in rrflowQL.
const MEMORY_ENGRAM_SCHEMA: &str = "\
TABLE rrflow-seat graph_node (display_name string REQUIRED, purpose string REQUIRED);
TABLE rrflow-provider-identity graph_node (provider string REQUIRED, subject_sha256 digest REQUIRED);
TABLE rrflow-represents graph_relation FROM rrflow-provider-identity TO rrflow-seat UNIQUE PAIR MAX OUT 1;
";

fn memory_engram_schema(
    current: Option<RuntimeSchemaRegistry>,
) -> Result<(RuntimeSchemaRegistry, bool)> {
    let expected = rrflow_ql::parse_schema(MEMORY_ENGRAM_SCHEMA, 1, "memory engram tables")
        .map_err(core_contract)?;
    let mut registry =
        current.unwrap_or_else(|| RuntimeSchemaRegistry::empty(0, "memory engram bootstrap"));
    let mut changed = false;
    for (kind, table) in expected.tables {
        changed |= install_exact(&mut registry.tables, kind, table, "table")?;
    }
    for (kind, record) in expected.records {
        changed |= install_exact(&mut registry.records, kind, record, "record schema")?;
    }
    for (kind, relation) in expected.relations {
        changed |= install_exact(&mut registry.relations, kind, relation, "relation schema")?;
    }
    if changed {
        registry.revision = registry.revision.checked_add(1).ok_or_else(|| {
            ServiceError::Contract("memory engram schema revision overflowed".into())
        })?;
        registry.migration = "install rrflow memory engram v1".into();
    }
    Ok((registry, changed))
}

fn install_exact<T: PartialEq>(
    entries: &mut BTreeMap<RuntimeType, T>,
    kind: RuntimeType,
    expected: T,
    description: &str,
) -> Result<bool> {
    match entries.get(&kind) {
        Some(existing) if existing == &expected => Ok(false),
        Some(_) => Err(ServiceError::StorageConflict(format!(
            "memory engram {description} {} conflicts with the canonical definition",
            kind.as_str()
        ))),
        None => {
            entries.insert(kind, expected);
            Ok(true)
        }
    }
}

pub(super) fn canonical(value: &str) -> Result<CanonicalId> {
    CanonicalId::new(value).map_err(|error| ServiceError::Contract(error.to_string()))
}

pub(super) fn required_string(properties: &RuntimeProperties, name: &str) -> Result<String> {
    match properties.get(name) {
        Some(RuntimeValue::String(value)) => Ok(value.clone()),
        _ => Err(ServiceError::Storage(format!(
            "memory engram record lacks string property {name}"
        ))),
    }
}

pub(super) fn required_digest(properties: &RuntimeProperties, name: &str) -> Result<String> {
    match properties.get(name) {
        Some(RuntimeValue::Digest(value)) => Ok(value.clone()),
        _ => Err(ServiceError::Storage(format!(
            "memory engram record lacks digest property {name}"
        ))),
    }
}
