//! The plan's shape and exact join rows.

use super::*;

pub(super) struct PlanShape {
    pub(super) source: Source,
    pub(super) join: Option<Join>,
    pub(super) valid_at: u64,
    pub(super) known_at_cursor: u64,
    pub(super) filters: Vec<BoundFilter>,
    pub(super) conditions: Vec<BoundCondition>,
    pub(super) projection: Projection,
    pub(super) computed: Vec<BoundComputed>,
    pub(super) having: Option<BoundExpression>,
    pub(super) order: Vec<OrderKey>,
    pub(super) limit: Option<usize>,
    pub(super) offset: Option<usize>,
    pub(super) nearest: Option<BoundNearest>,
    pub(super) schema_revision: u64,
    pub(super) source_cursor: u64,
}

impl PlanShape {
    pub(super) fn read(plan: &PhysicalPlan) -> Result<Self> {
        let mut source = None;
        let mut temporal = None;
        let mut join = None;
        let mut filters = Vec::new();
        let mut conditions = Vec::new();
        let mut projection = None;
        let mut computed = Vec::new();
        let mut having = None;
        let mut order = None;
        let mut limit = None;
        let mut offset = None;
        let mut nearest = None;
        for operator in &plan.logical.operators {
            match operator {
                LogicalOperator::Scan { source: value } => {
                    if source.replace(value.clone()).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one scan".into(),
                        ));
                    }
                }
                LogicalOperator::Join {
                    source,
                    left_field,
                    right_field,
                    kind,
                } => {
                    if join
                        .replace(Join {
                            source: source.clone(),
                            left_field: left_field.clone(),
                            right_field: right_field.clone(),
                            kind: *kind,
                        })
                        .is_some()
                    {
                        return Err(Error::Integrity(
                            "logical plan contains more than one join".into(),
                        ));
                    }
                }
                LogicalOperator::Compute { columns } => computed.extend(columns.iter().cloned()),
                LogicalOperator::Having { predicate } => {
                    if having.replace(predicate.clone()).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one HAVING".into(),
                        ));
                    }
                }
                LogicalOperator::Filter { predicates } => filters.extend(predicates.clone()),
                LogicalOperator::Condition { conditions: value } => {
                    conditions.extend(value.iter().cloned())
                }
                LogicalOperator::Sort { keys } => {
                    if order.replace(keys.clone()).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one sort".into(),
                        ));
                    }
                }
                LogicalOperator::Offset { rows } => {
                    if offset.replace(*rows).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one offset".into(),
                        ));
                    }
                }
                LogicalOperator::Project { projection: value } => {
                    if projection.replace(value.clone()).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one projection".into(),
                        ));
                    }
                }
                LogicalOperator::Limit { rows } => {
                    if limit.replace(*rows).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one limit".into(),
                        ));
                    }
                }
                LogicalOperator::Nearest { nearest: value } => {
                    if nearest.replace(value.clone()).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one NEAREST ranking".into(),
                        ));
                    }
                }
                LogicalOperator::Temporal {
                    valid_at,
                    known_at_cursor,
                } => {
                    if temporal.replace((*valid_at, *known_at_cursor)).is_some() {
                        return Err(Error::Integrity(
                            "logical plan contains more than one temporal selector".into(),
                        ));
                    }
                }
            }
        }
        let (valid_at, known_at_cursor) = temporal
            .ok_or_else(|| Error::Integrity("logical plan has no temporal selector".into()))?;
        Ok(Self {
            source: source.ok_or_else(|| Error::Integrity("logical plan has no scan".into()))?,
            join,
            valid_at,
            known_at_cursor,
            filters,
            conditions,
            projection: projection
                .ok_or_else(|| Error::Integrity("logical plan has no projection".into()))?,
            computed,
            having,
            order: order.unwrap_or_default(),
            limit,
            offset,
            nearest,
            schema_revision: plan.logical.schema_revision,
            source_cursor: plan.logical.source_cursor,
        })
    }
}

/// Pairs each left row with the right rows whose join field equals its own.
/// A LEFT JOIN also keeps a left row with no pair, with null in each of
/// `right_fields`.
pub(super) fn exact_join_rows(
    left: &[QueryRow],
    right: &[QueryRow],
    join: &Join,
    right_fields: &[&str],
    max_rows: usize,
) -> Result<Vec<QueryRow>> {
    let keep_unmatched = join.kind == crate::JoinKind::Left;
    let full = |joined: &Vec<QueryRow>| -> Result<()> {
        if joined.len() == max_rows {
            return Err(Error::Budget(format!(
                "join produces more than the {max_rows}-row execution bound"
            )));
        }
        Ok(())
    };
    let unmatched = |left_row: &QueryRow| QueryRow {
        identity: format!("join:{}:{}", left_row.identity.len(), left_row.identity),
        values: left_row
            .values
            .iter()
            .map(|(field, value)| (format!("left.{field}"), value.clone()))
            .chain(
                right_fields
                    .iter()
                    .map(|field| ((*field).to_owned(), RuntimeValue::Null)),
            )
            .collect(),
    };
    let mut right_by_key = BTreeMap::<String, Vec<&QueryRow>>::new();
    // The binder proved both join fields exist. A row that holds no value
    // for an optional one is a null key, which pairs with nothing.
    for row in right {
        let value = row
            .values
            .get(&join.right_field)
            .unwrap_or(&RuntimeValue::Null);
        if !matches!(value, RuntimeValue::Null) {
            right_by_key
                .entry(serde_json::to_string(value)?)
                .or_default()
                .push(row);
        }
    }

    let mut joined = Vec::new();
    for left_row in left {
        let value = left_row
            .values
            .get(&join.left_field)
            .unwrap_or(&RuntimeValue::Null);
        let pairs = if matches!(value, RuntimeValue::Null) {
            None
        } else {
            right_by_key.get(&serde_json::to_string(value)?)
        };
        if pairs.is_none() && keep_unmatched {
            full(&joined)?;
            joined.push(unmatched(left_row));
        }
        for right_row in pairs.into_iter().flatten() {
            full(&joined)?;
            let values = left_row
                .values
                .iter()
                .map(|(field, value)| (format!("left.{field}"), value.clone()))
                .chain(
                    right_row
                        .values
                        .iter()
                        .map(|(field, value)| (format!("right.{field}"), value.clone())),
                )
                .collect();
            joined.push(QueryRow {
                identity: format!(
                    "join:{}:{}{}",
                    left_row.identity.len(),
                    left_row.identity,
                    right_row.identity
                ),
                values,
            });
        }
    }
    Ok(joined)
}
