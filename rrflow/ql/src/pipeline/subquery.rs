//! Running the subqueries a query holds, before it is bound.
//!
//! A subquery does not read the outer row, so it has one answer for the whole
//! query. It runs first, at the same read stamp, and its values take its
//! place: a list after `IN`, one value where a value stands.

use super::{evidence, StampedQueryPipeline};
use crate::{
    ComparisonOperator, Condition, Error, ExecutionBudget, Expression, Parameters, Projection,
    Query, Result, ValueExpr, MAX_IN_VALUES,
};
use rrflow_core::RuntimeValue;
use rrflow_kv::{RuntimeReadEvidence, StorageEngine};

impl<E: StorageEngine> StampedQueryPipeline<'_, E> {
    /// `query` with every subquery replaced by what it returned, and the
    /// storage work the subqueries did.
    pub(super) fn resolve_subqueries(
        &self,
        query: &Query,
        parameters: &Parameters,
        budget: &ExecutionBudget,
    ) -> Result<(Query, RuntimeReadEvidence)> {
        let mut resolved = query.clone();
        let mut run = Run {
            pipeline: self,
            parameters,
            budget,
            used: None,
        };
        for condition in resolved.conditions.iter_mut().chain(&mut resolved.having) {
            run.condition(condition)?;
        }
        for column in &mut resolved.computed {
            run.expression(&mut column.expression)?;
        }
        if let Projection::Aggregate(aggregation) = &mut resolved.projection {
            for expression in aggregation
                .outputs
                .iter_mut()
                .filter_map(|output| output.expression.as_mut())
            {
                run.expression(expression)?;
            }
        }
        let used = run
            .used
            .ok_or_else(|| Error::Integrity("a query with subqueries ran none".into()))?;
        Ok((resolved, used))
    }
}

struct Run<'p, 'a, E: StorageEngine> {
    pipeline: &'p StampedQueryPipeline<'a, E>,
    parameters: &'p Parameters,
    budget: &'p ExecutionBudget,
    used: Option<RuntimeReadEvidence>,
}

impl<E: StorageEngine> Run<'_, '_, E> {
    fn condition(&mut self, condition: &mut Condition) -> Result<()> {
        match condition {
            Condition::Compare(_) | Condition::In { .. } => {}
            Condition::InQuery { field, query } => {
                let mut values = Vec::new();
                for value in self.column(query)? {
                    if !values.contains(&value) {
                        values.push(value);
                    }
                }
                if values.len() > MAX_IN_VALUES {
                    return Err(Error::Budget(format!(
                        "a subquery after IN returned {} different values; IN takes at most {MAX_IN_VALUES}",
                        values.len()
                    )));
                }
                *condition = if values.is_empty() {
                    // No value: nothing is in it, and everything is NOT in it.
                    Condition::Test {
                        left: Expression::literal(RuntimeValue::Bool(false)),
                        comparison: ComparisonOperator::Equal,
                        right: Expression::literal(RuntimeValue::Bool(true)),
                    }
                } else {
                    Condition::In {
                        field: std::mem::take(field),
                        values: values.into_iter().map(ValueExpr::Literal).collect(),
                    }
                };
            }
            Condition::Test { left, right, .. } => {
                self.expression(left)?;
                self.expression(right)?;
            }
            Condition::Any { members } | Condition::All { members } => {
                for member in members {
                    self.condition(member)?;
                }
            }
            Condition::Not { member } => self.condition(member)?,
        }
        Ok(())
    }

    fn expression(&mut self, expression: &mut Expression) -> Result<()> {
        match expression {
            Expression::Field { .. } | Expression::Value { .. } => {}
            Expression::Negate { operand } => self.expression(operand)?,
            Expression::Arithmetic { left, right, .. } => {
                self.expression(left)?;
                self.expression(right)?;
            }
            Expression::Call { arguments, .. } | Expression::Stored { arguments, .. } => {
                for argument in arguments {
                    self.expression(argument)?;
                }
            }
            Expression::Subquery { query } => {
                let mut values = self.column(query)?;
                if values.len() > 1 {
                    return Err(Error::Execution(format!(
                        "a subquery used as a value returned {} rows; it must return at most one",
                        values.len()
                    )));
                }
                *expression = Expression::literal(values.pop().unwrap_or(RuntimeValue::Null));
            }
        }
        Ok(())
    }

    /// Runs one subquery and returns its one column, a value per row.
    fn column(&mut self, query: &Query) -> Result<Vec<RuntimeValue>> {
        let column = query.single_column().ok_or_else(|| {
            Error::Binding(
                "a subquery returns one column: PROJECT one field, one total, or one GROUP BY key"
                    .into(),
            )
        })?;
        let mut budget = self.budget.clone();
        if let Some(used) = &self.used {
            budget.max_storage_keys =
                evidence::remaining(self.budget.max_storage_keys, used.keys_examined)?;
        }
        let run = self.pipeline.run(query, self.parameters, &budget)?;
        if run.execution.truncated {
            return Err(Error::Budget(
                "a subquery returned more rows than the query budget allows".into(),
            ));
        }
        self.used = Some(match self.used.take() {
            Some(used) => evidence::combine(
                used,
                run.execution.read_evidence,
                self.budget.max_storage_keys,
            )?,
            None => run.execution.read_evidence,
        });
        run.execution
            .batches
            .into_iter()
            .flat_map(|batch| batch.rows)
            .map(|mut row| {
                let value = row.values.remove(column).unwrap_or(RuntimeValue::Null);
                match value {
                    RuntimeValue::List(_) | RuntimeValue::Map(_) | RuntimeValue::Decimal(_) => {
                        Err(Error::Execution(format!(
                            "a subquery's column {column:?} holds a list, a map or a decimal, which a query does not take as a value"
                        )))
                    }
                    value => Ok(value),
                }
            })
            .collect()
    }
}
