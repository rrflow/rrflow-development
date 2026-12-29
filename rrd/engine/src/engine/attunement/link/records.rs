//! The `source-uses` relation records: their ids and table, the names and
//! links read from the store, and the mutations that bring the stored links to
//! the wanted ones.

use super::super::parse::{state_id, FileState, Status, STATE, SYMBOL};
use super::join::{Link, Named};
use super::*;
use rrflow_core::{
    RuntimeReferentialAction, RuntimeRelation, RuntimeRelationSchema, RuntimeRetirement,
};
use rrflow_kv::{RuntimeReadBudget, RuntimeVersionedSource};
use std::collections::{BTreeMap, BTreeSet};

pub(super) fn invalid() -> ServiceError {
    ServiceError::Storage("invalid source link record".into())
}

fn relation_id(from: &str, to: &str) -> String {
    digest::sha256_hex(format!("{from}\n{to}").as_bytes())[..40].to_owned()
}

pub(super) fn reference(link: &Link) -> Result<RuntimeRef> {
    RuntimeRef::new(USES, relation_id(&link.from, &link.to)).map_err(contract)
}

fn relation(link: &Link, at: u64) -> Result<RuntimeMutation> {
    let file = |path: &str| RuntimeRef::new(STATE, state_id(path)).map_err(contract);
    Ok(RuntimeMutation::Relation {
        relation: RuntimeRelation {
            reference: reference(link)?,
            from: file(&link.from)?,
            to: file(&link.to)?,
            valid_from: at,
            valid_to: None,
            properties: [
                ("from_path", RuntimeValue::String(link.from.clone())),
                ("to_path", RuntimeValue::String(link.to.clone())),
                ("names", RuntimeValue::Unsigned(link.names)),
                ("uses", RuntimeValue::Unsigned(link.uses)),
                ("sample", RuntimeValue::String(link.sample.clone())),
            ]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value))
            .collect(),
        },
    })
}

fn retirement(link: &Link, at: u64) -> Result<RuntimeMutation> {
    Ok(RuntimeMutation::Retire {
        retirement: RuntimeRetirement {
            model: RuntimeLogicalModel::GraphRelation,
            reference: reference(link)?,
            effective_at: at,
        },
    })
}

/// The mutations that take the stored links to the wanted ones, retirements
/// first, each group in the order of its pair.
pub(super) fn difference(
    stored: &BTreeMap<(String, String), Link>,
    wanted: &BTreeMap<(String, String), Link>,
    at: u64,
) -> Result<Vec<RuntimeMutation>> {
    let mut mutations = Vec::new();
    for (pair, link) in stored {
        if !wanted.contains_key(pair) {
            mutations.push(retirement(link, at)?);
        }
    }
    for (pair, link) in wanted {
        if stored.get(pair) != Some(link) {
            mutations.push(relation(link, at)?);
        }
    }
    Ok(mutations)
}

pub(super) fn text(properties: &RuntimeProperties, key: &str) -> Result<String> {
    match properties.get(key) {
        Some(RuntimeValue::String(text)) => Ok(text.clone()),
        _ => Err(invalid()),
    }
}

pub(super) fn unsigned(properties: &RuntimeProperties, key: &str) -> Result<u64> {
    match properties.get(key) {
        Some(RuntimeValue::Unsigned(number)) => Ok(*number),
        _ => Err(invalid()),
    }
}

/// The current names of every file Parse holds a parsed answer for.
pub(super) fn load_named(
    engine: &RrdEngine,
    read: &ReadStamp,
    states: &BTreeMap<String, FileState>,
    remaining: &mut u64,
) -> Result<Vec<Named>> {
    let rows = engine.storage.runtime().read_versioned(
        read,
        &[RuntimeVersionedSource::Records {
            kind: Some(RuntimeType::new(SYMBOL).map_err(contract)?),
        }],
        RuntimeReadBudget::new(*remaining)?,
    )?;
    *remaining = remaining
        .checked_sub(rows.evidence.keys_examined)
        .ok_or_else(invalid)?;
    let mut latest = BTreeMap::<RuntimeRef, (u64, Option<RuntimeRecord>)>::new();
    for change in rows.changes {
        let (reference, value) = match change.mutation {
            RuntimeMutation::Record { record } => (record.reference.clone(), Some(record)),
            RuntimeMutation::Retire { retirement } => (retirement.reference, None),
            _ => continue,
        };
        let row = latest.entry(reference).or_insert((0, None));
        if change.cursor >= row.0 {
            *row = (change.cursor, value);
        }
    }
    let mut named = Vec::new();
    for (_, record) in latest.into_values() {
        let Some(record) = record else { continue };
        let path = text(&record.properties, "path")?;
        // A symbol belongs to the content its file's state names; one left
        // from other content is not this file's.
        let current = states.get(&path).is_some_and(|state| {
            state.status == Status::Parsed
                && text(&record.properties, "content_sha256").ok().as_deref()
                    == Some(state.content_sha256.as_str())
        });
        if !current {
            continue;
        }
        named.push(Named {
            path,
            language: text(&record.properties, "language")?,
            name: text(&record.properties, "name")?,
            defines: text(&record.properties, "role")? == "definition",
            count: unsigned(&record.properties, "count")?,
        });
    }
    Ok(named)
}

/// The links stored now, by their pair of paths.
pub(super) fn load_links(
    engine: &RrdEngine,
    read: &ReadStamp,
    remaining: &mut u64,
) -> Result<BTreeMap<(String, String), Link>> {
    let rows = engine.storage.runtime().read_versioned(
        read,
        &[RuntimeVersionedSource::Relations {
            kind: Some(RuntimeType::new(USES).map_err(contract)?),
        }],
        RuntimeReadBudget::new(*remaining)?,
    )?;
    *remaining = remaining
        .checked_sub(rows.evidence.keys_examined)
        .ok_or_else(invalid)?;
    let mut latest = BTreeMap::<RuntimeRef, (u64, Option<RuntimeRelation>)>::new();
    for change in rows.changes {
        let (reference, value) = match change.mutation {
            RuntimeMutation::Relation { relation } => (relation.reference.clone(), Some(relation)),
            RuntimeMutation::Retire { retirement } => (retirement.reference, None),
            _ => continue,
        };
        let row = latest.entry(reference).or_insert((0, None));
        if change.cursor >= row.0 {
            *row = (change.cursor, value);
        }
    }
    let mut links = BTreeMap::new();
    for (_, relation) in latest.into_values() {
        let Some(relation) = relation else { continue };
        let link = Link {
            from: text(&relation.properties, "from_path")?,
            to: text(&relation.properties, "to_path")?,
            names: unsigned(&relation.properties, "names")?,
            uses: unsigned(&relation.properties, "uses")?,
            sample: text(&relation.properties, "sample")?,
        };
        links.insert((link.from.clone(), link.to.clone()), link);
    }
    Ok(links)
}

/// The relation table registered in the instance's schema, when it is not
/// there yet. An edge goes with either of its files: retiring a file's state
/// retires its links in the same commit.
pub(super) fn schema_mutation(
    engine: &RrdEngine,
    scope: &ScopeId,
    read: &ReadStamp,
) -> Result<Option<RuntimeMutation>> {
    let Some(current) = engine.storage.runtime().schema(scope)? else {
        return Err(contract("EntityLink needs the parsed-source tables"));
    };
    if Some(current.revision) != read.schema_revision {
        return Err(ServiceError::StorageConflict(
            "EntityLink schema changed".into(),
        ));
    }
    let file = RuntimeType::new(STATE).map_err(contract)?;
    let property = |kind| RuntimePropertySchema::required(kind);
    let mut registry = current.clone();
    let changed = registry
        .define_relation_table(
            RuntimeType::new(USES).map_err(contract)?,
            RuntimeRelationSchema {
                from: BTreeSet::from([file.clone()]),
                to: BTreeSet::from([file]),
                properties: [
                    ("from_path", RuntimeValueType::String),
                    ("to_path", RuntimeValueType::String),
                    ("names", RuntimeValueType::Unsigned),
                    ("uses", RuntimeValueType::Unsigned),
                    ("sample", RuntimeValueType::String),
                ]
                .into_iter()
                .map(|(name, kind)| (name.to_owned(), property(kind)))
                .collect(),
                allow_additional_properties: false,
                unique_pair: true,
                max_outgoing: None,
                max_incoming: None,
                on_delete_from: Some(RuntimeReferentialAction::Cascade),
                on_delete_to: Some(RuntimeReferentialAction::Cascade),
            },
        )
        .map_err(contract)?;
    if !changed {
        return Ok(None);
    }
    registry.revision = current.revision.checked_add(1).ok_or_else(invalid)?;
    registry.migration = "source link table".into();
    Ok(Some(RuntimeMutation::Schema { registry }))
}
