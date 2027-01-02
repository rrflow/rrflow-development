//! Loading each read path's rows within the budget.

use super::*;
use rrflow_kv::Repositories;

/// How a plan's rows are reached.
pub(super) enum Access {
    /// Every row is loaded, then evaluated.
    Load(ReadPath),
    /// Pages of current copies are evaluated as they are read.
    CurrentRows(CurrentSource),
    /// The number of rows commits keep is the answer.
    TableStatistics(CurrentTable),
}

impl Access {
    pub(super) fn from_plan(plan: &PhysicalPlan, shape: &PlanShape) -> Result<Self> {
        let contract = &plan.explanation.contract;
        if contract.read_manifest != plan.logical.read.manifest_id
            || contract.scope != plan.logical.read.scope.as_str()
            || contract.valid_at != shape.valid_at
            || contract.known_at_cursor != shape.known_at_cursor
            || contract.source_cursor != plan.logical.source_cursor
            || contract.schema_revision != plan.logical.schema_revision
            || contract.authorization_boundary != format!("scope:{}", plan.logical.read.scope)
            || contract.read_budget_unit != "physical_keys_examined"
        {
            return Err(Error::Integrity(
                "logical plan, read stamp, and execution contract disagree".into(),
            ));
        }
        let selected = plan
            .explanation
            .candidates
            .iter()
            .filter(|candidate| candidate.selected)
            .collect::<Vec<_>>();
        if selected.len() != 1 || !selected[0].exact {
            return Err(Error::Integrity(
                "physical plan must report exactly one exact selected path".into(),
            ));
        }
        let access = match plan.operators.as_slice() {
            [access @ PhysicalOperator::TableStatisticsRead { .. }] => access,
            [access, PhysicalOperator::DataFusionEvaluate] => access,
            _ => {
                return Err(Error::Integrity(
                    "physical plan must contain one authoritative access path followed by DataFusion evaluation"
                        .into(),
                ))
            }
        };
        if contract.read_authentication != read_authentication(access, &shape.projection) {
            return Err(Error::Integrity(
                "execution contract names another proof than its access path gives".into(),
            ));
        }
        let mismatch = || {
            Error::Integrity("physical access path does not match the stamped logical query".into())
        };
        // The newest state answers for one table and nothing walked or ranked
        // by distance.
        let one_table = shape.join.is_none() && shape.nearest.is_none();
        let traversals = std::iter::once(&shape.source)
            .chain(shape.join.as_ref().map(|join| &join.source))
            .filter_map(TraversalPlan::from_source)
            .collect::<Vec<_>>();
        match access {
            PhysicalOperator::VersionedRead {
                sources,
                exact,
                stable_order,
            } if *exact
                && traversals.is_empty()
                && stable_order == "global_cursor"
                && sources == &plan.logical.version_sources
                && selected[0].name
                    == if matches!(
                        sources.as_slice(),
                        [RuntimeVersionedSource::Identity { .. }
                            | RuntimeVersionedSource::Current { .. }]
                    ) {
                        "versioned_identity_read"
                    } else if matches!(
                        sources.as_slice(),
                        [RuntimeVersionedSource::IdentityRange { .. }]
                    ) {
                        "versioned_identity_range_read"
                    } else if matches!(
                        sources.as_slice(),
                        [RuntimeVersionedSource::Adjacency { .. }]
                    ) {
                        "versioned_adjacency_read"
                    } else {
                        "versioned_source_read"
                    } =>
            {
                Ok(Self::Load(ReadPath::Versioned {
                    sources: sources.clone(),
                }))
            }
            PhysicalOperator::CurrentRowsRead {
                model,
                sources,
                exact,
                stable_order,
            } if *exact
                && one_table
                && traversals.is_empty()
                && stable_order == "identity_ascending"
                && sources == &plan.logical.version_sources
                && selected[0].name
                    == if matches!(
                        sources.as_slice(),
                        [RuntimeVersionedSource::IdentityRange { .. }]
                    ) {
                        "current_identity_range_read"
                    } else {
                        "current_rows_read"
                    } =>
            {
                CurrentSource::of(*model, &shape.source, sources)
                    .map(Self::CurrentRows)
                    .ok_or_else(mismatch)
            }
            PhysicalOperator::TableStatisticsRead {
                sources,
                exact,
                stable_order,
            } if *exact
                && one_table
                && stable_order == "single_row"
                && sources == &plan.logical.version_sources
                && sources == &version_sources_for_sources(std::slice::from_ref(&shape.source))
                && selected[0].name == "table_statistics_read" =>
            {
                table_of(&shape.source)
                    .map(Self::TableStatistics)
                    .ok_or_else(mismatch)
            }
            PhysicalOperator::AdjacencyTraversal {
                sources,
                exact,
                stable_order,
            } if *exact
                && !traversals.is_empty()
                && stable_order == "global_cursor"
                && sources == &plan.logical.version_sources
                && selected[0].name == "adjacency_traversal"
                && traversals.iter().all(|traversal| {
                    sources
                        .iter()
                        .any(|source| match (source, &traversal.start) {
                            (
                                RuntimeVersionedSource::Identity { model, reference },
                                WalkStart::One(start),
                            ) => model.is_record_like() && reference == start,
                            (RuntimeVersionedSource::Records { kind }, start) => {
                                kind.as_ref().is_none_or(|kind| kind == start.kind())
                            }
                            _ => false,
                        })
                }) =>
            {
                Ok(Self::Load(ReadPath::Adjacency {
                    sources: sources.clone(),
                    traversals,
                }))
            }
            PhysicalOperator::CommitIndexRead {
                id,
                probe,
                model,
                exact,
                stable_order,
            } if *exact
                && traversals.is_empty()
                && one_table
                && stable_order
                    == if matches!(probe, crate::plan::CommitIndexProbe::Bm25 { .. }) {
                        "bm25_score_desc_identity_ascending"
                    } else {
                        "global_cursor"
                    }
                && selected[0].name == format!("commit_index:{id}") =>
            {
                Ok(Self::Load(ReadPath::CommitIndex {
                    id: id.clone(),
                    probe: probe.clone(),
                    model: *model,
                }))
            }
            PhysicalOperator::MaterializedIndex {
                id,
                kind,
                generation,
                source_cursor,
                schema_revision,
                valid_at,
                config_digest,
                artifact_digest,
                artifact_rows,
                exact,
                stable_order,
            } if *source_cursor == plan.logical.source_cursor
                && *schema_revision == plan.logical.schema_revision
                && *exact
                && stable_order
                    == if matches!(kind, IndexKind::Bm25 { .. }) {
                        "bm25_score_desc_identity_ascending"
                    } else {
                        "identity_ascending"
                    }
                && selected[0].name == format!("index:{id}") =>
            {
                Ok(Self::Load(ReadPath::Index(MaterializedIndex {
                    id: id.clone(),
                    kind: kind.clone(),
                    generation: *generation,
                    source_cursor: *source_cursor,
                    schema_revision: *schema_revision,
                    valid_at: *valid_at,
                    config_digest: config_digest.clone(),
                    artifact_digest: artifact_digest.clone(),
                    artifact_rows: *artifact_rows,
                })))
            }
            _ => Err(mismatch()),
        }
    }
}

impl ReadPath {
    pub(super) fn load<E: StorageEngine>(
        &self,
        engine: &E,
        stamp: &rrflow_core::ReadStamp,
        shape: &PlanShape,
        budget: RuntimeReadBudget,
        max_input_rows: usize,
    ) -> Result<LoadedAccess> {
        let selected = match self {
            Self::Versioned { sources } => {
                if matches!(
                    sources.as_slice(),
                    [RuntimeVersionedSource::Adjacency { .. }]
                ) {
                    let mut expanded = false;
                    engine.runtime().read_versioned_expanding(
                        stamp,
                        sources,
                        budget,
                        &mut |changes| {
                            if std::mem::replace(&mut expanded, true) {
                                return Vec::new();
                            }
                            // An adjacency entry names an identity, not its final
                            // temporal state. Later endpoint moves and retirements
                            // outside this adjacency must still govern visibility.
                            changes
                                .iter()
                                .filter_map(|change| match &change.mutation {
                                    RuntimeMutation::Relation { relation } => {
                                        Some(relation.reference.clone())
                                    }
                                    RuntimeMutation::Retire { retirement }
                                        if retirement.model
                                            == rrflow_core::RuntimeLogicalModel::GraphRelation =>
                                    {
                                        Some(retirement.reference.clone())
                                    }
                                    _ => None,
                                })
                                .collect::<std::collections::BTreeSet<_>>()
                                .into_iter()
                                .map(|reference| RuntimeVersionedSource::Identity {
                                    model: rrflow_core::RuntimeLogicalModel::GraphRelation,
                                    reference,
                                })
                                .collect()
                        },
                    )?
                } else {
                    engine.runtime().read_versioned(stamp, sources, budget)?
                }
            }
            Self::Adjacency {
                sources,
                traversals,
            } => {
                let mut expansion = AdjacencyExpansion::new(
                    &stamp.scope,
                    shape.valid_at,
                    shape.known_at_cursor,
                    sources,
                    traversals,
                );
                engine.runtime().read_versioned_expanding(
                    stamp,
                    sources,
                    budget,
                    &mut |changes| expansion.next(changes),
                )?
            }
            Self::CommitIndex { id, probe, model } => {
                return load_named_rows(
                    engine,
                    stamp,
                    shape,
                    &NamedRows {
                        id,
                        probe,
                        model: *model,
                    },
                    budget,
                    max_input_rows,
                )
            }
            Self::Index(index) => return index.load(engine, stamp, shape, budget),
        };
        let selected_versions = selected.changes.len();
        let rows = rows_for_source(
            &selected.changes,
            &stamp.scope,
            &shape.source,
            shape.valid_at,
            shape.known_at_cursor,
            max_input_rows,
        )?;
        let right_rows = shape
            .join
            .as_ref()
            .map(|join| {
                rows_for_source(
                    &selected.changes,
                    &stamp.scope,
                    &join.source,
                    shape.valid_at,
                    shape.known_at_cursor,
                    max_input_rows,
                )
            })
            .transpose()?;
        let nearest = match (&shape.nearest, &shape.source) {
            (Some(nearest), Source::Vector { kind }) => Some(nearest_distances(
                &selected.changes,
                &stamp.scope,
                kind,
                shape.valid_at,
                shape.known_at_cursor,
                nearest,
            )?),
            (Some(_), _) => {
                return Err(Error::Integrity("NEAREST ranks a vector source".into()));
            }
            (None, _) => None,
        };
        Ok(LoadedAccess {
            rows,
            right_rows,
            bm25: None,
            ranked: None,
            nearest,
            selected_versions,
            read_evidence: selected.evidence,
        })
    }
}

/// What a commit-bound index is asked, and how the rows it names are read.
struct NamedRows<'a> {
    id: &'a rrflow_core::ProjectionId,
    probe: &'a crate::plan::CommitIndexProbe,
    model: rrflow_core::RuntimeLogicalModel,
}

/// Reads the rows a commit-bound index names, each as its visible version.
fn load_named_rows<E: StorageEngine>(
    engine: &E,
    stamp: &rrflow_core::ReadStamp,
    shape: &PlanShape,
    index: &NamedRows<'_>,
    budget: RuntimeReadBudget,
    max_input_rows: usize,
) -> Result<LoadedAccess> {
    let max_keys = budget.max_keys;
    let id = index.id;
    let (references, ranked, index_keys) = match index.probe {
        crate::plan::CommitIndexProbe::Scalar { values } => {
            match engine.runtime().index_lookup(
                stamp,
                id,
                values,
                shape.valid_at,
                usize::try_from(max_keys).unwrap_or(usize::MAX),
            )? {
                rrflow_kv::IndexLookup::Records {
                    references,
                    keys_read,
                } => (references, None, keys_read),
                rrflow_kv::IndexLookup::NotApplicable(_) => {
                    return Err(declined(engine, stamp, id)?)
                }
            }
        }
        crate::plan::CommitIndexProbe::Bm25 {
            query,
            terms,
            config,
            top_k,
        } => match engine.runtime().lexical_search(
            stamp,
            rrflow_kv::LexicalQuery {
                index: id,
                text: query,
                terms: *terms,
                valid_at: shape.valid_at,
                top_k: *top_k,
                max_keys,
            },
        )? {
            rrflow_kv::LexicalSearch::Hits {
                hits, keys_read, ..
            } => {
                let references = hits.iter().map(|hit| hit.record.clone()).collect();
                let ranked = Ranked {
                    config: config.clone(),
                    hits: hits
                        .into_iter()
                        .map(|hit| {
                            (
                                result_identity::typed(ResultIdentityFamily::Record, &hit.record),
                                (hit.score, hit.matched_terms),
                            )
                        })
                        .collect(),
                };
                (references, Some(ranked), keys_read)
            }
            rrflow_kv::LexicalSearch::NotApplicable(_) => return Err(declined(engine, stamp, id)?),
        },
    };
    // The index's keys count against the same read budget.
    let budget = RuntimeReadBudget::new(
        max_keys
            .checked_sub(index_keys)
            .filter(|keys| *keys > 0)
            .ok_or_else(|| {
                Error::Budget(format!(
                    "index {id} read {index_keys} keys of a {max_keys}-key budget"
                ))
            })?,
    )?;
    let none_named = references.is_empty();
    let sources = if none_named {
        vec![RuntimeVersionedSource::Schema]
    } else {
        references
            .into_iter()
            .map(|reference| RuntimeVersionedSource::Current {
                model: index.model,
                reference,
                valid_at: shape.valid_at,
            })
            .collect()
    };
    let mut loaded =
        ReadPath::Versioned { sources }.load(engine, stamp, shape, budget, max_input_rows)?;
    loaded.ranked = ranked;
    if none_named {
        loaded.selected_versions = 0;
    }
    Ok(loaded)
}

/// Why an index does not answer a plan that chose it: the project moved on
/// after the plan was made, or the plan is not one this engine makes.
pub(super) fn declined<E: StorageEngine>(
    engine: &E,
    stamp: &rrflow_core::ReadStamp,
    id: &rrflow_core::ProjectionId,
) -> Result<Error> {
    let head = engine.runtime().read_stamp(&stamp.scope)?;
    Ok(if head.commit_cursor == stamp.commit_cursor {
        Error::Integrity(format!(
            "index {id} does not decide the valid time of the plan that chose it"
        ))
    } else {
        moved_on()
    })
}

pub(crate) fn moved_on() -> Error {
    Error::Conflict("the project changed after this statement was planned; plan it again".into())
}
