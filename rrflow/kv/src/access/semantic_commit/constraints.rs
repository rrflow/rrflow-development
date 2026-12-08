//! Select current constraint inputs; the kernel remains the verdict authority.
use super::super::runtime_state::scan_space;
use super::super::RuntimeVectorHead;
use super::*;
use rrflow_core::RuntimeLogicalModel;

pub(super) fn load(
    reader: &(impl AccessRead + ?Sized),
    commit: &RuntimeCommit,
    schema: &RuntimeSchemaRegistry,
    schema_changed: bool,
) -> Result<(Vec<RuntimeRecord>, Vec<RuntimeRelation>)> {
    if schema_changed {
        // A schema change can constrain existing untouched data. Preserve the
        // original whole-scope validation, including changed validity rules.
        let records = if schema
            .records
            .values()
            .any(|s| !s.unique_properties.is_empty())
        {
            values_for_scope(reader, keyspaces::RUNTIME_RECORDS, &commit.scope)?
        } else {
            Vec::new()
        };
        let relations = if schema
            .relations
            .values()
            .any(|s| s.unique_pair || s.max_outgoing.is_some() || s.max_incoming.is_some())
        {
            values_for_scope(reader, keyspaces::RUNTIME_RELATIONS, &commit.scope)?
        } else {
            Vec::new()
        };
        return Ok((records, relations));
    }

    let mut kinds = BTreeSet::new();
    let mut ranges = BTreeMap::new();
    for mutation in &commit.mutations {
        match mutation {
            RuntimeMutation::Record { record } => {
                if schema
                    .records
                    .get(&record.reference.kind)
                    .is_some_and(|s| !s.unique_properties.is_empty())
                {
                    kinds.insert(&record.reference.kind);
                }
            }
            RuntimeMutation::Relation { relation } => {
                let Some(rule) = schema.relations.get(&relation.reference.kind) else {
                    continue;
                };
                if rule.max_outgoing.is_some() {
                    ranges.insert(
                        keyspaces::runtime_adjacency_prefix(
                            keyspaces::RUNTIME_OUTGOING_EDGES,
                            &commit.scope,
                            &relation.from,
                            &relation.reference.kind,
                        ),
                        keyspaces::RUNTIME_OUTGOING_EDGES,
                    );
                } else if rule.unique_pair {
                    ranges.insert(
                        keyspaces::runtime_adjacency_pair_prefix(&commit.scope, relation),
                        keyspaces::RUNTIME_OUTGOING_EDGES,
                    );
                }
                if rule.max_incoming.is_some() {
                    ranges.insert(
                        keyspaces::runtime_adjacency_prefix(
                            keyspaces::RUNTIME_INCOMING_EDGES,
                            &commit.scope,
                            &relation.to,
                            &relation.reference.kind,
                        ),
                        keyspaces::RUNTIME_INCOMING_EDGES,
                    );
                }
            }
            _ => {}
        }
    }
    // Value-specific unique indexes are a separate E-02 requirement. Until
    // then scan only the affected kind, never unrelated record tables.
    let mut records = Vec::new();
    for kind in kinds {
        let prefix =
            keyspaces::runtime_kind_prefix(keyspaces::RUNTIME_RECORDS, &commit.scope, kind);
        for (key, bytes) in scan_space(reader, keyspaces::RUNTIME_RECORDS, &prefix)? {
            let record: RuntimeRecord = serde_json::from_slice(&bytes)?;
            if &record.reference.kind != kind
                || key
                    != keyspaces::runtime_identity_key(
                        keyspaces::RUNTIME_RECORDS,
                        &commit.scope,
                        &record.reference,
                    )
            {
                return Err(Error::Substrate(
                    "constraint record key differs from its identity".into(),
                ));
            }
            records.push(record);
        }
    }
    let mut relations = BTreeMap::new();
    for (prefix, space) in ranges {
        for (key, bytes) in scan_space(reader, space, &prefix)? {
            let relation: RuntimeRelation = serde_json::from_slice(&bytes)?;
            if key != keyspaces::runtime_adjacency_key(space, &commit.scope, &relation) {
                return Err(Error::Substrate(
                    "constraint adjacency key differs from its relation".into(),
                ));
            }
            if let Some(previous) = relations.insert(relation.reference.clone(), relation.clone()) {
                if previous != relation {
                    return Err(Error::Substrate(
                        "constraint adjacency copies disagree".into(),
                    ));
                }
            }
        }
    }
    // Moves only remove occupancy from an old group; all proposed new groups
    // are present above. Kernel validation overlays the mutations by identity,
    // preserving its existing batch ordering and retirement semantics.
    Ok((records, relations.into_values().collect()))
}

/// The current versions a schema revision constrains, as mutations the kernel
/// validates beside the commit's own.
///
/// A revision is a contract on every current version in the scope, not only on
/// the versions committed with it. For each table whose contract the revision
/// changes or removes, every current head is loaded unless the commit replaces
/// or retires it. History in the version spaces is not re-checked: a version
/// that was valid under the revision in effect when it was committed stays
/// readable at that coordinate. Events have no current head, so a revision
/// does not re-check them.
pub(super) fn constrained_heads(
    reader: &(impl AccessRead + ?Sized),
    commit: &RuntimeCommit,
    previous: Option<&RuntimeSchemaRegistry>,
    proposed: &RuntimeSchemaRegistry,
) -> Result<Vec<RuntimeMutation>> {
    let Some(previous) = previous else {
        // The first revision: no data was written under an earlier contract.
        return Ok(Vec::new());
    };
    let touched = commit
        .mutations
        .iter()
        .filter_map(mutation_reference)
        .collect::<BTreeSet<_>>();
    let mut heads = Vec::new();
    for (kind, table) in &previous.tables {
        let unchanged = proposed.tables.get(kind) == Some(table)
            && proposed.records.get(kind) == previous.records.get(kind)
            && proposed.relations.get(kind) == previous.relations.get(kind);
        if unchanged {
            continue;
        }
        let space = match table.model.family_space() {
            Some(space) => space,
            None => continue,
        };
        let dropped = !proposed.tables.contains_key(kind);
        let held = heads.len();
        let prefix = keyspaces::runtime_kind_prefix(space, &commit.scope, kind);
        for (key, bytes) in scan_space(reader, space, &prefix)? {
            let head = decode_head(space, &bytes)?;
            let reference = mutation_reference(&head).expect("current heads carry an identity");
            if &reference.kind != kind
                || key != keyspaces::runtime_identity_key(space, &commit.scope, reference)
            {
                return Err(Error::Substrate(
                    "constrained head key differs from its identity".into(),
                ));
            }
            if !touched.contains(reference) {
                heads.push(head);
            }
        }
        let live = heads.len() - held;
        if dropped && live > 0 {
            let rows = if live == 1 { "row" } else { "rows" };
            return Err(rrflow_core::Error::InvalidRuntime {
                reason: format!(
                    "table {kind} cannot be dropped: it still holds {live} current {rows}; retire them first"
                ),
            }
            .into());
        }
    }
    Ok(heads)
}

fn mutation_reference(mutation: &RuntimeMutation) -> Option<&RuntimeRef> {
    match mutation {
        RuntimeMutation::Record { record } => Some(&record.reference),
        RuntimeMutation::Relation { relation } => Some(&relation.reference),
        RuntimeMutation::Vector { vector } => Some(&vector.reference),
        RuntimeMutation::SeriesSample { sample } => Some(&sample.reference),
        RuntimeMutation::Geo { geo } => Some(&geo.reference),
        RuntimeMutation::Object { object } => Some(&object.reference),
        RuntimeMutation::Retire { retirement } => Some(&retirement.reference),
        RuntimeMutation::Claim { .. }
        | RuntimeMutation::Event { .. }
        | RuntimeMutation::Schema { .. } => None,
    }
}

fn decode_head(space: Space, bytes: &[u8]) -> Result<RuntimeMutation> {
    Ok(match space {
        keyspaces::RUNTIME_RECORDS => RuntimeMutation::Record {
            record: serde_json::from_slice(bytes)?,
        },
        keyspaces::RUNTIME_RELATIONS => RuntimeMutation::Relation {
            relation: serde_json::from_slice(bytes)?,
        },
        keyspaces::RUNTIME_VECTORS => RuntimeMutation::Vector {
            vector: serde_json::from_slice::<RuntimeVectorHead>(bytes)?
                .vector()
                .clone(),
        },
        keyspaces::RUNTIME_SERIES => RuntimeMutation::SeriesSample {
            sample: serde_json::from_slice(bytes)?,
        },
        keyspaces::RUNTIME_GEO => RuntimeMutation::Geo {
            geo: serde_json::from_slice(bytes)?,
        },
        keyspaces::RUNTIME_OBJECTS => RuntimeMutation::Object {
            object: serde_json::from_slice(bytes)?,
        },
        _ => return Err(Error::Substrate("no current heads in this space".into())),
    })
}

/// Where a logical model keeps its current heads.
trait FamilySpace {
    fn family_space(self) -> Option<Space>;
}

impl FamilySpace for RuntimeLogicalModel {
    fn family_space(self) -> Option<Space> {
        match self {
            model if model.is_record_like() => Some(keyspaces::RUNTIME_RECORDS),
            Self::GraphRelation => Some(keyspaces::RUNTIME_RELATIONS),
            Self::Vector => Some(keyspaces::RUNTIME_VECTORS),
            Self::TimeSeries => Some(keyspaces::RUNTIME_SERIES),
            Self::Geo => Some(keyspaces::RUNTIME_GEO),
            Self::Object => Some(keyspaces::RUNTIME_OBJECTS),
            _ => None,
        }
    }
}
