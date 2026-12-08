//! Vector rows and the exact distances a NEAREST ranking orders them by.
//!
//! Every distance is computed in `f64` from the stored `f32` components, in
//! component order, so the same read gives the same ranking on every engine.
//! Ties break by row identity.

use super::*;
use crate::{BoundNearest, BoundNearestTarget, VectorMetric};
use rrflow_core::{RuntimeRef, RuntimeVector, VectorValue};

/// The result family label of a vector row's identity.
const VECTOR_IDENTITY: &str = "vector";

pub(super) fn vector_identity(reference: &RuntimeRef) -> String {
    format!(
        "{VECTOR_IDENTITY}:{}",
        result_identity::reference(reference)
    )
}

/// The vectors of `kind` current at `valid_at` among changes known at
/// `known_at_cursor`, one per identity.
fn vector_heads(
    changes: &[RuntimeChange],
    scope: &rrflow_core::ScopeId,
    kind: &rrflow_core::RuntimeType,
    valid_at: u64,
    known_at_cursor: u64,
) -> BTreeMap<RuntimeRef, RuntimeVector> {
    let mut active = BTreeMap::<RuntimeRef, (u64, RuntimeVector)>::new();
    for change in changes
        .iter()
        .filter(|change| change.cursor <= known_at_cursor && &change.scope == scope)
    {
        match &change.mutation {
            RuntimeMutation::Vector { vector }
                if &vector.reference.kind == kind
                    && vector.valid_from <= valid_at
                    && vector.valid_to.is_none_or(|end| valid_at < end) =>
            {
                let replace = active
                    .get(&vector.reference)
                    .is_none_or(|(cursor, current)| {
                        vector.valid_from > current.valid_from
                            || (vector.valid_from == current.valid_from && change.cursor > *cursor)
                    });
                if replace {
                    active.insert(vector.reference.clone(), (change.cursor, vector.clone()));
                }
            }
            RuntimeMutation::Retire { retirement }
                if retirement.model == rrflow_core::RuntimeLogicalModel::Vector
                    && &retirement.reference.kind == kind
                    && retirement.effective_at <= valid_at =>
            {
                active.remove(&retirement.reference);
            }
            _ => {}
        }
    }
    active
        .into_iter()
        .map(|(reference, (_, vector))| (reference, vector))
        .collect()
}

pub(super) fn vector_rows(
    changes: &[RuntimeChange],
    scope: &rrflow_core::ScopeId,
    kind: &rrflow_core::RuntimeType,
    valid_at: u64,
    known_at_cursor: u64,
) -> Vec<QueryRow> {
    vector_heads(changes, scope, kind, valid_at, known_at_cursor)
        .into_values()
        .map(|vector| {
            let mut values = vector.properties;
            values.insert("id".into(), string(vector.reference.id.to_string()));
            values.insert("kind".into(), string(vector.reference.kind.to_string()));
            values.insert(
                "subject_kind".into(),
                string(vector.subject.kind.to_string()),
            );
            values.insert("subject_id".into(), string(vector.subject.id.to_string()));
            values.insert(
                "collection_id".into(),
                string(vector.collection.collection_id),
            );
            values.insert("vector_name".into(), string(vector.collection.vector_name));
            values.insert("field".into(), string(vector.field));
            values.insert(
                "dimensions".into(),
                RuntimeValue::Unsigned(vector.value.dimensions() as u64),
            );
            values.insert(
                "valid_from".into(),
                RuntimeValue::Unsigned(vector.valid_from),
            );
            values.insert("valid_to".into(), optional_u64(vector.valid_to));
            QueryRow {
                identity: vector_identity(&vector.reference),
                values,
            }
        })
        .collect()
}

/// The distance from the query vector to every current vector of `kind`, by
/// row identity. A vector the metric cannot measure fails the query rather
/// than dropping out of the ranking.
pub(super) fn nearest_distances(
    changes: &[RuntimeChange],
    scope: &rrflow_core::ScopeId,
    kind: &rrflow_core::RuntimeType,
    valid_at: u64,
    known_at_cursor: u64,
    nearest: &BoundNearest,
) -> Result<BTreeMap<String, f64>> {
    let heads = vector_heads(changes, scope, kind, valid_at, known_at_cursor);
    let query = match &nearest.target {
        BoundNearestTarget::Dense { bits } => bits
            .iter()
            .map(|bits| f64::from(f32::from_bits(*bits)))
            .collect::<Vec<_>>(),
        BoundNearestTarget::Vector { reference } => {
            let vector = heads.get(reference).ok_or_else(|| {
                Error::Binding(format!(
                    "NEAREST TO {}:{} names no vector current at this read",
                    reference.kind, reference.id
                ))
            })?;
            dense(&vector.value, reference)?
        }
    };
    let query_norm = norm(&query);
    if nearest.metric == VectorMetric::Cosine && query_norm == 0.0 {
        return Err(Error::Binding(
            "COSINE distance is undefined for a zero query vector".into(),
        ));
    }
    heads
        .values()
        .map(|vector| {
            let distance = distance(&query, query_norm, vector, nearest.metric)?;
            Ok((vector_identity(&vector.reference), distance))
        })
        .collect()
}

fn dense(value: &VectorValue, reference: &RuntimeRef) -> Result<Vec<f64>> {
    match value {
        VectorValue::Dense { values } => Ok(values.iter().copied().map(f64::from).collect()),
        VectorValue::Sparse {
            dimensions,
            indices,
            values,
        } => {
            let mut out = vec![0.0; *dimensions as usize];
            for (index, value) in indices.iter().zip(values) {
                out[*index as usize] = f64::from(*value);
            }
            Ok(out)
        }
        VectorValue::MultiDense { .. } => Err(multi_vector(reference)),
    }
}

fn multi_vector(reference: &RuntimeRef) -> Error {
    Error::Binding(format!(
        "NEAREST measures dense and sparse vectors; {}:{} holds several vectors",
        reference.kind, reference.id
    ))
}

fn norm(values: &[f64]) -> f64 {
    values.iter().map(|value| value * value).sum::<f64>().sqrt()
}

/// The sums a metric needs, over every component of the query and the
/// stored vector.
struct Sums {
    dot: f64,
    squared_difference: f64,
    absolute_difference: f64,
    stored_squared: f64,
}

fn distance(
    query: &[f64],
    query_norm: f64,
    vector: &RuntimeVector,
    metric: VectorMetric,
) -> Result<f64> {
    let dimensions = vector.value.dimensions();
    if dimensions != query.len() {
        return Err(Error::Binding(format!(
            "NEAREST query has {} dimensions; {}:{} has {dimensions}",
            query.len(),
            vector.reference.kind,
            vector.reference.id
        )));
    }
    let mut sums = Sums {
        dot: 0.0,
        squared_difference: 0.0,
        absolute_difference: 0.0,
        stored_squared: 0.0,
    };
    let mut add = |query: f64, stored: f64| {
        sums.dot += query * stored;
        sums.squared_difference += (query - stored) * (query - stored);
        sums.absolute_difference += (query - stored).abs();
        sums.stored_squared += stored * stored;
    };
    match &vector.value {
        VectorValue::Dense { values } => {
            for (query, stored) in query.iter().zip(values) {
                add(*query, f64::from(*stored));
            }
        }
        VectorValue::Sparse {
            indices, values, ..
        } => {
            let mut stored = indices.iter().zip(values).peekable();
            for (index, query) in query.iter().enumerate() {
                let value = match stored.peek() {
                    Some((stored_index, value)) if **stored_index as usize == index => {
                        let value = f64::from(**value);
                        stored.next();
                        value
                    }
                    _ => 0.0,
                };
                add(*query, value);
            }
            if stored.next().is_some() {
                return Err(Error::Integrity(format!(
                    "sparse vector {}:{} has unordered indices",
                    vector.reference.kind, vector.reference.id
                )));
            }
        }
        VectorValue::MultiDense { .. } => return Err(multi_vector(&vector.reference)),
    }
    Ok(match metric {
        VectorMetric::Cosine => {
            let stored_norm = sums.stored_squared.sqrt();
            if stored_norm == 0.0 {
                return Err(Error::Binding(format!(
                    "COSINE distance is undefined for the zero vector {}:{}",
                    vector.reference.kind, vector.reference.id
                )));
            }
            1.0 - sums.dot / (query_norm * stored_norm)
        }
        VectorMetric::Dot => -sums.dot,
        VectorMetric::Euclidean => sums.squared_difference.sqrt(),
        VectorMetric::Manhattan => sums.absolute_difference,
    })
}

/// Orders the admitted rows by distance, then identity, and cuts them to
/// the page; each kept row gains `_distance` and its 1-based `_rank`.
pub(super) fn rank_nearest(
    mut rows: Vec<QueryRow>,
    distances: &BTreeMap<String, f64>,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<Vec<QueryRow>> {
    if let Some(row) = rows
        .iter()
        .find(|row| !distances.contains_key(&row.identity))
    {
        return Err(Error::Integrity(format!(
            "NEAREST row {} has no distance",
            row.identity
        )));
    }
    rows.sort_by(|left, right| {
        distances[&left.identity]
            .total_cmp(&distances[&right.identity])
            .then_with(|| left.identity.cmp(&right.identity))
    });
    let skipped = offset.unwrap_or(0).min(rows.len());
    rows.drain(..skipped);
    if let Some(limit) = limit {
        rows.truncate(limit);
    }
    for (position, row) in rows.iter_mut().enumerate() {
        row.values.insert(
            "_distance".into(),
            RuntimeValue::Decimal(format!("{:.17}", distances[&row.identity])),
        );
        row.values.insert(
            "_rank".into(),
            RuntimeValue::Unsigned((skipped + position + 1) as u64),
        );
    }
    Ok(rows)
}
