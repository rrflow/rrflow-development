//! The artifact of a built index: decoding it and reading its rows.

use super::*;
use rrflow_kv::Repositories;

/// The index a plan chose, with what its artifact must say about itself.
pub(super) struct MaterializedIndex {
    pub(super) id: rrflow_core::ProjectionId,
    pub(super) kind: IndexKind,
    pub(super) generation: u64,
    pub(super) source_cursor: u64,
    pub(super) schema_revision: u64,
    /// The valid time it was built at.
    pub(super) valid_at: u64,
    pub(super) config_digest: String,
    pub(super) artifact_digest: String,
    pub(super) artifact_rows: u64,
}

impl MaterializedIndex {
    pub(super) fn load<E: StorageEngine>(
        &self,
        engine: &E,
        stamp: &rrflow_core::ReadStamp,
        shape: &PlanShape,
        budget: RuntimeReadBudget,
    ) -> Result<LoadedAccess> {
        let id = &self.id;
        // Built at another valid time, it shows the same rows only while
        // nothing in its table starts or ends between the two.
        let same_time = self.valid_at == shape.valid_at;
        let (validation, kept) = match table_of(&shape.source).filter(|_| !same_time) {
            Some(table) => engine.runtime().read_versioned_with_table(
                stamp,
                &[RuntimeVersionedSource::Schema],
                &table,
                budget,
            )?,
            None => {
                let schema = [RuntimeVersionedSource::Schema];
                (
                    engine.runtime().read_versioned(stamp, &schema, budget)?,
                    None,
                )
            }
        };
        if !built_holds(self.valid_at, shape.valid_at, kept.as_ref()) {
            return Err(declined(engine, stamp, id)?);
        }
        let name = index_artifact_name(&stamp.scope, id, self.generation, &self.artifact_digest);
        let bytes = engine
            .projections()
            .get(&name)?
            .ok_or_else(|| Error::Integrity(format!("index artifact {id} is missing")))?;
        if rrflow_core::digest::sha256_hex(&bytes) != self.artifact_digest {
            return Err(Error::Integrity(format!(
                "index artifact {id} digest does not verify"
            )));
        }
        // The artifact's first rows are the answer only when nothing after
        // the read filters, reorders or counts them.
        let row_limit = if shape.filters.is_empty()
            && shape.conditions.is_empty()
            && shape.order.is_empty()
            && !shape.projection.is_aggregate()
            && !matches!(self.kind, IndexKind::Bm25 { .. })
            && shape.join.is_none()
        {
            shape
                .limit
                .map(|limit| limit.saturating_add(shape.offset.unwrap_or(0)))
        } else {
            None
        };
        let artifact = decode_index_artifact_for_read(&bytes, row_limit)?;
        if artifact.scope != stamp.scope
            || artifact.definition.id != *id
            || artifact.definition.kind != self.kind
            || artifact.definition.source != shape.source
            || artifact.definition.config_digest()? != self.config_digest
            || artifact.generation != self.generation
            || artifact.source_cursor != self.source_cursor
            || artifact.read_cursor > shape.known_at_cursor
            || artifact.schema_revision != self.schema_revision
            || artifact.valid_at != self.valid_at
            || artifact.total_rows
                != usize::try_from(self.artifact_rows)
                    .map_err(|_| Error::Budget("index artifact rows exceed usize".into()))?
        {
            return Err(Error::Integrity(format!(
                "index artifact {id} does not satisfy the physical plan"
            )));
        }
        Ok(LoadedAccess {
            rows: artifact.rows,
            right_rows: None,
            bm25: artifact.bm25,
            ranked: None,
            nearest: None,
            selected_versions: 0,
            read_evidence: validation.evidence,
        })
    }
}

struct LoadedIndexArtifact {
    scope: rrflow_core::ScopeId,
    definition: IndexDefinition,
    generation: u64,
    source_cursor: u64,
    read_cursor: u64,
    schema_revision: u64,
    valid_at: u64,
    rows: Vec<QueryRow>,
    total_rows: usize,
    bm25: Option<Bm25Artifact>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexArtifactEnvelope<'a> {
    contract_version: u16,
    result_identity_version: u16,
    scope: rrflow_core::ScopeId,
    definition: IndexDefinition,
    generation: u64,
    source_cursor: u64,
    read_cursor: u64,
    schema_revision: u64,
    valid_at: u64,
    #[serde(borrow)]
    rows: &'a RawValue,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    bm25: Option<Bm25Artifact>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    analytics: Option<crate::IndexAnalyticsArtifact>,
    maintenance: IndexMaintenanceEvidence,
}

fn decode_index_artifact_for_read(
    bytes: &[u8],
    row_limit: Option<usize>,
) -> Result<LoadedIndexArtifact> {
    let envelope: IndexArtifactEnvelope<'_> = serde_json::from_slice(bytes)?;
    if envelope.contract_version != INDEX_ARTIFACT_CONTRACT_VERSION {
        return Err(Error::Integrity(format!(
            "unsupported index artifact contract version {}",
            envelope.contract_version
        )));
    }
    if envelope.result_identity_version != RESULT_IDENTITY_VERSION {
        return Err(Error::Integrity(format!(
            "unsupported index result identity version {}",
            envelope.result_identity_version
        )));
    }
    envelope.definition.validate()?;
    if envelope.generation == 0
        || envelope.source_cursor == 0
        || envelope.read_cursor < envelope.source_cursor
    {
        return Err(Error::Integrity(
            "index artifact generation/source cursor/read cursor are invalid".into(),
        ));
    }
    if envelope.maintenance.source_cursor != envelope.source_cursor
        || (envelope.maintenance.mode != "full_build"
            && envelope.maintenance.mode != "incremental_reconciliation")
    {
        return Err(Error::Integrity(
            "index maintenance evidence does not cover this artifact".into(),
        ));
    }
    match (
        &envelope.definition.kind,
        &envelope.bm25,
        &envelope.analytics,
    ) {
        (IndexKind::Scalar | IndexKind::Geo | IndexKind::MaterializedView, None, None) => {}
        (IndexKind::Count | IndexKind::AggregateCount, None, Some(analytics)) => {
            validate_count_analytics(&envelope.definition, analytics)?;
        }
        (IndexKind::Bm25 { config }, Some(artifact), None) => {
            artifact.validate()?;
            if &artifact.config != config
                || artifact.source_cursor != envelope.source_cursor
                || artifact.schema_revision != envelope.schema_revision
                || artifact.valid_at != envelope.valid_at
            {
                return Err(Error::Integrity(
                    "BM25 artifact coordinates differ from the containing query index".into(),
                ));
            }
        }
        _ => {
            return Err(Error::Integrity(
                "query index kind and specialized artifact disagree".into(),
            ))
        }
    }
    let (rows, total_rows) = decode_index_rows(envelope.rows.get(), row_limit)?;
    if total_rows > 1_000_000 {
        return Err(Error::Integrity("index artifact row limit exceeded".into()));
    }
    Ok(LoadedIndexArtifact {
        scope: envelope.scope,
        definition: envelope.definition,
        generation: envelope.generation,
        source_cursor: envelope.source_cursor,
        read_cursor: envelope.read_cursor,
        schema_revision: envelope.schema_revision,
        valid_at: envelope.valid_at,
        rows,
        total_rows,
        bm25: envelope.bm25,
    })
}

fn decode_index_rows(rows_json: &str, row_limit: Option<usize>) -> Result<(Vec<QueryRow>, usize)> {
    let mut deserializer = serde_json::Deserializer::from_str(rows_json);
    let seed = RowCollector { row_limit };
    let (rows, total) = seed.deserialize(&mut deserializer)?;
    deserializer.end()?;
    Ok((rows, total))
}

struct RowCollector {
    row_limit: Option<usize>,
}

impl<'de> DeserializeSeed<'de> for RowCollector {
    type Value = (Vec<QueryRow>, usize);

    fn deserialize<D>(self, deserializer: D) -> std::result::Result<Self::Value, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        deserializer.deserialize_seq(RowCollectorVisitor {
            row_limit: self.row_limit,
        })
    }
}

struct RowCollectorVisitor {
    row_limit: Option<usize>,
}

impl<'de> Visitor<'de> for RowCollectorVisitor {
    type Value = (Vec<QueryRow>, usize);

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("an array of query rows")
    }

    fn visit_seq<A>(self, mut seq: A) -> std::result::Result<Self::Value, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut rows = Vec::new();
        let mut total = 0usize;
        let mut previous_identity: Option<String> = None;
        while self.row_limit.is_none_or(|limit| rows.len() < limit) {
            let Some(row) = seq.next_element::<QueryRow>()? else {
                return Ok((rows, total));
            };
            total = total.saturating_add(1);
            if previous_identity
                .as_ref()
                .is_some_and(|previous| previous >= &row.identity)
            {
                return Err(serde::de::Error::custom(
                    "index artifact row identities must be unique and sorted",
                ));
            }
            previous_identity = Some(row.identity.clone());
            rows.push(row);
        }
        while seq.next_element::<IgnoredAny>()?.is_some() {
            total = total.saturating_add(1);
        }
        Ok((rows, total))
    }
}

fn validate_count_analytics(
    definition: &IndexDefinition,
    analytics: &crate::IndexAnalyticsArtifact,
) -> Result<()> {
    if matches!(definition.kind, IndexKind::Count) && !analytics.groups.is_empty() {
        return Err(Error::Integrity(
            "a count index cannot contain groups".into(),
        ));
    }
    if matches!(definition.kind, IndexKind::AggregateCount) {
        let grouped_total = analytics.groups.iter().try_fold(0_u64, |sum, group| {
            if group.values.len() != definition.fields.len() || group.count == 0 {
                return Err(Error::Integrity("grouped-count entry is invalid".into()));
            }
            sum.checked_add(group.count)
                .ok_or_else(|| Error::Integrity("grouped-count total overflow".into()))
        })?;
        if grouped_total != analytics.total_count {
            return Err(Error::Integrity(
                "grouped-count total does not match its groups".into(),
            ));
        }
    }
    Ok(())
}
