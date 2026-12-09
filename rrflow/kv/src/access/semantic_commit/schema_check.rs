//! Check a commit's objects against the schema revision it commits under.
//!
//! The schema types are shared contract and stay in `rrflow-core`; the verdict
//! over a commit's data has one owner, the semantic commit, and lives here.

use crate::{Error, Result};
use rrflow_core::{
    require_table, RuntimeEvent, RuntimeMutation, RuntimeMutationFamily, RuntimeProperties,
    RuntimePropertySchema, RuntimeRecord, RuntimeRelation, RuntimeSchemaMode,
    RuntimeSchemaRegistry, RuntimeTableSchema, RuntimeType,
};
use std::collections::BTreeMap;

type Tables = BTreeMap<RuntimeType, RuntimeTableSchema>;

/// Checks every mutation against `schema`, then uniqueness and relation
/// cardinality across `existing_records` and `existing_relations` with the
/// mutations applied over them.
pub(super) fn validate_objects<'a>(
    schema: &RuntimeSchemaRegistry,
    mutations: impl IntoIterator<Item = &'a RuntimeMutation>,
    existing_records: impl IntoIterator<Item = &'a RuntimeRecord>,
    existing_relations: impl IntoIterator<Item = &'a RuntimeRelation>,
) -> Result<()> {
    schema.validate()?;
    let tables = schema.catalogue_tables()?;
    let mutations = mutations.into_iter().collect::<Vec<_>>();
    for mutation in &mutations {
        match mutation {
            RuntimeMutation::Claim { .. } | RuntimeMutation::Schema { .. } => {}
            RuntimeMutation::Retire { retirement } => {
                let table = tables.get(&retirement.reference.kind).ok_or_else(|| {
                    rrflow_core::Error::InvalidRuntime {
                        reason: format!(
                            "retirement table type {} is not registered in the catalogue",
                            retirement.reference.kind
                        ),
                    }
                })?;
                if table.model != retirement.model {
                    return invalid(format!(
                        "retirement target {}/{} is declared {:?}, not {:?}",
                        retirement.reference.kind,
                        retirement.reference.id,
                        table.model,
                        retirement.model
                    ));
                }
            }
            RuntimeMutation::Record { record } => validate_record(schema, record, &tables)?,
            RuntimeMutation::Relation { relation } => validate_relation(schema, relation, &tables)?,
            RuntimeMutation::Event { event } => validate_event(schema, event, &tables)?,
            RuntimeMutation::Vector { vector } => validate_structural_table(
                "vector",
                &vector.reference.kind,
                &vector.properties,
                RuntimeMutationFamily::Vector,
                &tables,
            )?,
            RuntimeMutation::SeriesSample { sample } => validate_structural_table(
                "time-series sample",
                &sample.reference.kind,
                &sample.properties,
                RuntimeMutationFamily::Series,
                &tables,
            )?,
            RuntimeMutation::Geo { geo } => validate_structural_table(
                "geo value",
                &geo.reference.kind,
                &geo.properties,
                RuntimeMutationFamily::Geo,
                &tables,
            )?,
            RuntimeMutation::Object { object } => validate_structural_table(
                "object",
                &object.reference.kind,
                &object.properties,
                RuntimeMutationFamily::Object,
                &tables,
            )?,
        }
    }

    let mut records = existing_records
        .into_iter()
        .map(|record| (record.reference.clone(), record.clone()))
        .collect::<BTreeMap<_, _>>();
    let mut relations = existing_relations
        .into_iter()
        .map(|relation| (relation.reference.clone(), relation.clone()))
        .collect::<BTreeMap<_, _>>();
    for mutation in mutations {
        match mutation {
            RuntimeMutation::Record { record } => {
                records.insert(record.reference.clone(), record.clone());
            }
            RuntimeMutation::Relation { relation } => {
                relations.insert(relation.reference.clone(), relation.clone());
            }
            RuntimeMutation::Claim { .. }
            | RuntimeMutation::Event { .. }
            | RuntimeMutation::Schema { .. }
            | RuntimeMutation::Vector { .. }
            | RuntimeMutation::SeriesSample { .. }
            | RuntimeMutation::Geo { .. }
            | RuntimeMutation::Object { .. }
            | RuntimeMutation::Retire { .. } => {}
        }
    }
    validate_record_uniqueness(schema, records.values())?;
    validate_relation_cardinality(schema, relations.values())
}

fn validate_record(
    schema: &RuntimeSchemaRegistry,
    record: &RuntimeRecord,
    tables: &Tables,
) -> Result<()> {
    let table = require_table(
        &record.reference.kind,
        RuntimeMutationFamily::Record,
        tables,
    )?;
    if table.mode == RuntimeSchemaMode::Schemaless {
        return Ok(());
    }
    let declared = schema.records.get(&record.reference.kind).ok_or_else(|| {
        rrflow_core::Error::InvalidRuntime {
            reason: format!("record type {} is not registered", record.reference.kind),
        }
    })?;
    validate_properties(
        "record",
        &record.reference.kind,
        &record.properties,
        &declared.properties,
        declared.allow_additional_properties,
    )
}

fn validate_relation(
    schema: &RuntimeSchemaRegistry,
    relation: &RuntimeRelation,
    tables: &Tables,
) -> Result<()> {
    let table = require_table(
        &relation.reference.kind,
        RuntimeMutationFamily::Relation,
        tables,
    )?;
    if table.mode == RuntimeSchemaMode::Schemaless {
        return Ok(());
    }
    let declared = schema
        .relations
        .get(&relation.reference.kind)
        .ok_or_else(|| rrflow_core::Error::InvalidRuntime {
            reason: format!(
                "relation type {} is not registered",
                relation.reference.kind
            ),
        })?;
    if !declared.from.contains(&relation.from.kind) || !declared.to.contains(&relation.to.kind) {
        return invalid(format!(
            "relation type {} rejects endpoint {} -> {}",
            relation.reference.kind, relation.from.kind, relation.to.kind
        ));
    }
    validate_properties(
        "relation",
        &relation.reference.kind,
        &relation.properties,
        &declared.properties,
        declared.allow_additional_properties,
    )
}

fn validate_event(
    schema: &RuntimeSchemaRegistry,
    event: &RuntimeEvent,
    tables: &Tables,
) -> Result<()> {
    let table = require_table(&event.kind, RuntimeMutationFamily::Event, tables)?;
    if table.mode == RuntimeSchemaMode::Schemaless {
        return Ok(());
    }
    let declared =
        schema
            .events
            .get(&event.kind)
            .ok_or_else(|| rrflow_core::Error::InvalidRuntime {
                reason: format!("event type {} is not registered", event.kind),
            })?;
    if declared.subject_required && event.subject.is_none() {
        return invalid(format!("event type {} requires a subject", event.kind));
    }
    if let Some(subject) = &event.subject {
        if !declared.subject_types.is_empty() && !declared.subject_types.contains(&subject.kind) {
            return invalid(format!(
                "event type {} rejects subject type {}",
                event.kind, subject.kind
            ));
        }
    }
    validate_properties(
        "event",
        &event.kind,
        &event.properties,
        &declared.properties,
        declared.allow_additional_properties,
    )
}

fn validate_structural_table(
    object: &str,
    kind: &RuntimeType,
    properties: &RuntimeProperties,
    family: RuntimeMutationFamily,
    tables: &Tables,
) -> Result<()> {
    let table = require_table(kind, family, tables)?;
    if table.mode == RuntimeSchemaMode::Schemaless {
        return Ok(());
    }
    validate_properties(
        object,
        kind,
        properties,
        &table.properties,
        table.allow_additional_properties,
    )
}

fn validate_properties(
    object: &str,
    kind: &RuntimeType,
    actual: &RuntimeProperties,
    declared: &BTreeMap<String, RuntimePropertySchema>,
    allow_additional: bool,
) -> Result<()> {
    for (name, property) in declared {
        match actual.get(name) {
            Some(value) if property.value_type.matches(value) => {
                super::value_check::check_value(object, kind, name, value, &property.checks)?;
            }
            Some(_) => {
                return invalid(format!(
                    "{object} type {kind} property {name:?} has the wrong value type"
                ));
            }
            None if property.required => {
                return invalid(format!(
                    "{object} type {kind} is missing required property {name:?}"
                ));
            }
            None => {}
        }
    }
    if !allow_additional {
        if let Some(name) = actual.keys().find(|name| !declared.contains_key(*name)) {
            return invalid(format!(
                "{object} type {kind} contains undeclared property {name:?}"
            ));
        }
    }
    Ok(())
}

fn validate_record_uniqueness<'a>(
    schema: &RuntimeSchemaRegistry,
    records: impl IntoIterator<Item = &'a RuntimeRecord>,
) -> Result<()> {
    let records = records.into_iter().collect::<Vec<_>>();
    for (kind, declared) in &schema.records {
        for property in &declared.unique_properties {
            let candidates = records
                .iter()
                .filter(|record| &record.reference.kind == kind)
                .filter_map(|record| {
                    record
                        .properties
                        .get(property)
                        .map(|value| (*record, value))
                })
                .collect::<Vec<_>>();
            for (index, (left, value)) in candidates.iter().enumerate() {
                if candidates[index + 1..].iter().any(|(right, other)| {
                    *value == *other
                        && windows_overlap(
                            left.valid_from,
                            left.valid_to,
                            right.valid_from,
                            right.valid_to,
                        )
                }) {
                    return invalid(format!(
                        "record type {kind} property {property:?} is not unique for overlapping validity windows"
                    ));
                }
            }
        }
    }
    Ok(())
}

fn validate_relation_cardinality<'a>(
    schema: &RuntimeSchemaRegistry,
    relations: impl IntoIterator<Item = &'a RuntimeRelation>,
) -> Result<()> {
    let relations = relations.into_iter().collect::<Vec<_>>();
    for (kind, declared) in &schema.relations {
        let typed = relations
            .iter()
            .filter(|relation| &relation.reference.kind == kind)
            .copied()
            .collect::<Vec<_>>();
        if declared.unique_pair {
            let mut groups = BTreeMap::new();
            for relation in &typed {
                groups
                    .entry((relation.from.clone(), relation.to.clone()))
                    .or_insert_with(Vec::new)
                    .push(*relation);
            }
            for ((from, to), group) in groups {
                if max_overlap(&group) > 1 {
                    return invalid(format!(
                        "relation type {kind} requires a unique pair for {}/{} -> {}/{}",
                        from.kind, from.id, to.kind, to.id
                    ));
                }
            }
        }
        if let Some(limit) = declared.max_outgoing {
            let mut groups = BTreeMap::new();
            for relation in &typed {
                groups
                    .entry(relation.from.clone())
                    .or_insert_with(Vec::new)
                    .push(*relation);
            }
            for (from, group) in groups {
                if max_overlap(&group) > limit {
                    return invalid(format!(
                        "relation type {kind} exceeds max_outgoing={limit} at {}/{}",
                        from.kind, from.id
                    ));
                }
            }
        }
        if let Some(limit) = declared.max_incoming {
            let mut groups = BTreeMap::new();
            for relation in &typed {
                groups
                    .entry(relation.to.clone())
                    .or_insert_with(Vec::new)
                    .push(*relation);
            }
            for (to, group) in groups {
                if max_overlap(&group) > limit {
                    return invalid(format!(
                        "relation type {kind} exceeds max_incoming={limit} at {}/{}",
                        to.kind, to.id
                    ));
                }
            }
        }
    }
    Ok(())
}

fn max_overlap(relations: &[&RuntimeRelation]) -> u64 {
    let mut points = Vec::with_capacity(relations.len() * 2);
    for relation in relations {
        points.push((relation.valid_from, 1_i8));
        if let Some(end) = relation.valid_to {
            points.push((end, -1_i8));
        }
    }
    // Half-open intervals: ends are processed before starts at the same time.
    points.sort_by_key(|(at, delta)| (*at, *delta));
    let mut current = 0_i64;
    let mut maximum = 0_i64;
    for (_, delta) in points {
        current += i64::from(delta);
        maximum = maximum.max(current);
    }
    maximum as u64
}

fn windows_overlap(
    left_from: u64,
    left_to: Option<u64>,
    right_from: u64,
    right_to: Option<u64>,
) -> bool {
    left_from < right_to.unwrap_or(u64::MAX) && right_from < left_to.unwrap_or(u64::MAX)
}

fn invalid<T>(reason: impl Into<String>) -> Result<T> {
    Err(Error::Core(rrflow_core::Error::InvalidRuntime {
        reason: reason.into(),
    }))
}
