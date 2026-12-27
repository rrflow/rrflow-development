//! Developer features: switched in the engine, used only with permission.
//!
//! A feature's switch is one `rrflow-developer-feature` record, written with
//! the principal and time of the change, so every client of this engine sees
//! the same value. A feature nobody changed is at its catalogue baseline and
//! has no record. Use and refusal are counted per feature in the process, so
//! what a feature costs and how often it is reached can be read beside it.

use super::flight::read_budget;
use super::*;
use rrd_contract::{
    DeveloperFeature, DeveloperFeaturePage, DeveloperFeatureResult, DeveloperFeatureState,
    ListDeveloperFeatures, RequestContext, SetDeveloperFeature, DEVELOPER_FEATURE_KIND,
};
use rrflow_kv::{Repositories, RuntimeVersionedSource};
use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU64, Ordering};

const FEATURES: usize = DeveloperFeature::ALL.len();
const MAX_FEATURE_COMMIT_ATTEMPTS: u8 = 3;
/// A feature row has one version per change; this bounds a read of them all.
const FEATURE_READ_KEYS: u64 = 65_536;
/// Every version of a feature row covers all of valid time: the runtime
/// cursor, not valid time, says which is current.
const FEATURE_VALID_FROM: u64 = 1;

/// What the process has counted for each feature since it started.
#[derive(Debug, Default)]
pub(in crate::engine) struct FeatureUse {
    used: [AtomicU64; FEATURES],
    refused: [AtomicU64; FEATURES],
    last_used_at: [AtomicU64; FEATURES],
}

#[derive(Debug, Clone)]
struct StoredFeature {
    enabled: bool,
    revision: u64,
    changed_at: u64,
    changed_by: Option<CanonicalId>,
}

impl RrdEngine {
    pub fn list_developer_features(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ListDeveloperFeatures,
        context: &RequestContext,
        now: u64,
    ) -> Result<DeveloperFeaturePage> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::DeveloperFeatureUse,
            now,
            context.request_id.as_str(),
            context.operation_id.as_str(),
        )?;
        let scope = self.query_scope(&request.scope)?;
        let stored = self.stored_developer_features(&scope)?;
        let page = DeveloperFeaturePage {
            scope: request.scope.clone(),
            features: DeveloperFeature::ALL
                .into_iter()
                .map(|feature| self.developer_feature_state(feature, stored.get(&feature)))
                .collect(),
        };
        page.validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        Ok(page)
    }

    pub fn set_developer_feature(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &SetDeveloperFeature,
        context: &RequestContext,
        now: u64,
    ) -> Result<DeveloperFeatureResult> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        let (request_id, operation_id) =
            (context.request_id.as_str(), context.operation_id.as_str());
        let (_, session) = self.authorize(
            session_id,
            token,
            SecurityAction::DeveloperFeatureAdmin,
            now,
            request_id,
            operation_id,
        )?;
        let scope = self.query_scope(&request.scope)?;
        let feature = request.feature;
        let reference =
            RuntimeRef::new(DEVELOPER_FEATURE_KIND, feature.key()).map_err(core_contract)?;

        let mut permit = self.admit_transaction(request, request_id, operation_id)?;
        for _ in 0..MAX_FEATURE_COMMIT_ATTEMPTS {
            let read = self.storage.runtime().read_stamp(&scope)?;
            let current_schema = self.storage.runtime().schema(&scope)?;
            if current_schema.as_ref().map(|schema| schema.revision) != read.schema_revision {
                continue;
            }
            let stored = self.stored_developer_features_at(&read, current_schema.as_ref())?;
            let current = stored.get(&feature);
            if current.map_or(0, |stored| stored.revision) != request.expected_revision {
                return Err(ServiceError::StorageConflict(format!(
                    "developer feature {} changed since revision {}",
                    feature.key(),
                    request.expected_revision
                )));
            }
            let enabled_now = current.map_or(feature.enabled_by_default(), |stored| stored.enabled);
            if enabled_now == request.enabled {
                return Ok(DeveloperFeatureResult {
                    feature: self.developer_feature_state(feature, current),
                    changed: false,
                });
            }

            let mut mutations = Vec::with_capacity(2);
            let mut registry = current_schema.clone().unwrap_or_else(|| {
                RuntimeSchemaRegistry::empty(1, "install the developer feature table")
            });
            if register_feature_schema(&mut registry)? {
                if let Some(current) = &current_schema {
                    registry.revision = current.revision.checked_add(1).ok_or_else(|| {
                        ServiceError::Contract("runtime schema revision overflowed".into())
                    })?;
                    registry.migration = "install the developer feature table".into();
                }
                mutations.push(RuntimeMutation::Schema { registry });
            }
            let revision = read.commit_cursor + 1 + mutations.len() as u64;
            let mut properties = RuntimeProperties::from([
                (
                    "enabled".to_owned(),
                    RuntimeValue::Unsigned(u64::from(request.enabled)),
                ),
                ("changed_at_unix_ms".to_owned(), RuntimeValue::Unsigned(now)),
            ]);
            if let Some(principal) = &session.principal_id {
                properties.insert(
                    "changed_by".to_owned(),
                    RuntimeValue::String(principal.as_str().to_owned()),
                );
            }
            mutations.push(RuntimeMutation::Record {
                record: RuntimeRecord {
                    reference: reference.clone(),
                    valid_from: FEATURE_VALID_FROM,
                    valid_to: None,
                    properties,
                },
            });
            let commit = RuntimeCommit {
                scope: scope.clone(),
                at: now,
                actor: format!("session:{}", session_id.as_str()),
                expected_cursor: read.commit_cursor,
                mutations,
            };
            commit.validate().map_err(core_contract)?;
            permit.charge(
                &commit,
                self.engram_configuration
                    .storage
                    .transaction_admission_bytes,
            )?;
            match self.storage.runtime().commit(&commit) {
                Ok(_) => {
                    let stored = StoredFeature {
                        enabled: request.enabled,
                        revision,
                        changed_at: now,
                        changed_by: session.principal_id.clone(),
                    };
                    return Ok(DeveloperFeatureResult {
                        feature: self.developer_feature_state(feature, Some(&stored)),
                        changed: true,
                    });
                }
                Err(rrflow_kv::Error::RuntimeConflict { .. }) => continue,
                Err(error) => return Err(error.into()),
            }
        }
        Err(ServiceError::StorageConflict(format!(
            "the developer feature change lost the runtime cursor race in all {MAX_FEATURE_COMMIT_ATTEMPTS} attempts"
        )))
    }

    /// Refuses the call unless the feature is on, and counts either outcome.
    /// The caller has already been authorized for `DeveloperFeatureUse`.
    pub(in crate::engine) fn require_developer_feature(
        &self,
        scope: &ScopeId,
        feature: DeveloperFeature,
        now: u64,
    ) -> Result<()> {
        let enabled = self
            .stored_developer_features(scope)?
            .get(&feature)
            .map_or(feature.enabled_by_default(), |stored| stored.enabled);
        let counted = &self.developer_feature_use;
        if !enabled {
            counted.refused[feature.index()].fetch_add(1, Ordering::Relaxed);
            return Err(ServiceError::DeveloperFeatureOff(feature.key()));
        }
        counted.used[feature.index()].fetch_add(1, Ordering::Relaxed);
        counted.last_used_at[feature.index()].store(now, Ordering::Relaxed);
        Ok(())
    }

    fn stored_developer_features(
        &self,
        scope: &ScopeId,
    ) -> Result<BTreeMap<DeveloperFeature, StoredFeature>> {
        let read = self.storage.runtime().read_stamp(scope)?;
        let schema = self.storage.runtime().schema(scope)?;
        self.stored_developer_features_at(&read, schema.as_ref())
    }

    /// The latest version of each feature row at one read stamp.
    fn stored_developer_features_at(
        &self,
        read: &ReadStamp,
        schema: Option<&RuntimeSchemaRegistry>,
    ) -> Result<BTreeMap<DeveloperFeature, StoredFeature>> {
        let mut stored = BTreeMap::new();
        if !schema.is_some_and(|schema| {
            schema
                .records
                .keys()
                .any(|kind| kind.as_str() == DEVELOPER_FEATURE_KIND)
        }) {
            return Ok(stored);
        }
        let direct = self.storage.runtime().read_versioned(
            read,
            &[RuntimeVersionedSource::Records {
                kind: Some(RuntimeType::new(DEVELOPER_FEATURE_KIND).map_err(core_contract)?),
            }],
            read_budget(FEATURE_READ_KEYS)?,
        )?;
        for change in &direct.changes {
            let RuntimeMutation::Record { record } = &change.mutation else {
                continue;
            };
            let Some(feature) = DeveloperFeature::ALL
                .into_iter()
                .find(|feature| feature.key() == record.reference.id.as_str())
            else {
                // A row for a feature this build no longer knows is left alone.
                continue;
            };
            if stored
                .get(&feature)
                .is_some_and(|known: &StoredFeature| known.revision > change.cursor)
            {
                continue;
            }
            let unsigned = |name: &str| match record.properties.get(name) {
                Some(RuntimeValue::Unsigned(value)) => Ok(*value),
                _ => Err(ServiceError::Storage(format!(
                    "developer feature row is malformed: {name} is missing or not unsigned"
                ))),
            };
            let changed_by = match record.properties.get("changed_by") {
                Some(RuntimeValue::String(value)) => Some(
                    CanonicalId::new(value.clone())
                        .map_err(|error| ServiceError::Storage(error.to_string()))?,
                ),
                _ => None,
            };
            stored.insert(
                feature,
                StoredFeature {
                    enabled: unsigned("enabled")? != 0,
                    revision: change.cursor,
                    changed_at: unsigned("changed_at_unix_ms")?,
                    changed_by,
                },
            );
        }
        Ok(stored)
    }

    fn developer_feature_state(
        &self,
        feature: DeveloperFeature,
        stored: Option<&StoredFeature>,
    ) -> DeveloperFeatureState {
        let counted = &self.developer_feature_use;
        let last = counted.last_used_at[feature.index()].load(Ordering::Relaxed);
        DeveloperFeatureState {
            feature,
            summary: feature.summary().to_owned(),
            phase: feature.phase(),
            enabled: stored.map_or(feature.enabled_by_default(), |stored| stored.enabled),
            enabled_by_default: feature.enabled_by_default(),
            revision: stored.map_or(0, |stored| stored.revision),
            changed_at_unix_ms: stored.map(|stored| stored.changed_at),
            changed_by: stored.and_then(|stored| stored.changed_by.clone()),
            uses_since_start: counted.used[feature.index()].load(Ordering::Relaxed),
            refused_since_start: counted.refused[feature.index()].load(Ordering::Relaxed),
            last_used_at_unix_ms: (last != 0).then_some(last),
        }
    }
}

fn register_feature_schema(registry: &mut RuntimeSchemaRegistry) -> Result<bool> {
    use RuntimeValueType::{String as Text, Unsigned};
    registry
        .define_record_table(
            RuntimeType::new(DEVELOPER_FEATURE_KIND).map_err(core_contract)?,
            RuntimeLogicalModel::LifecycleRecord,
            RuntimeRecordSchema {
                properties: [
                    ("enabled", RuntimePropertySchema::required(Unsigned)),
                    (
                        "changed_at_unix_ms",
                        RuntimePropertySchema::required(Unsigned),
                    ),
                    ("changed_by", RuntimePropertySchema::optional(Text)),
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
