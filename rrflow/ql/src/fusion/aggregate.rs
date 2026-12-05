//! GROUP BY and totals over a filtered snapshot, planned through DataFusion
//! and read back into typed rows.
//!
//! SUM and AVG are exact: each integer or unsigned value widens to a 128-bit
//! decimal before it is added, and a snapshot holds fewer than 2^63 rows, so
//! no sum can leave that range. A sum that fits its field's own type keeps
//! it; a larger one is returned as a decimal.

use super::IDENTITY;
use crate::{
    record_batch_to_rows, Aggregate, AggregateFunction, Aggregation, Error, QueryRow, Result,
    AVG_SCALE,
};
use datafusion::{
    arrow::{
        array::{Array, ArrayRef, Decimal128Array, Int64Array, StringArray},
        datatypes::{DataType, Field, Schema},
        record_batch::RecordBatch,
    },
    common::ScalarValue,
    functions_aggregate::expr_fn::{count, max, min, sum},
    logical_expr::Expr,
    prelude::{cast, ident, lit},
};
use rrflow_core::{RuntimeValue, RuntimeValueType};
use std::{collections::BTreeMap, sync::Arc};

/// The identity of the one row totals without GROUP BY return. No
/// result-identity family in `rrflow_core::result_identity` is labelled
/// `aggregate`, so it cannot equal a stored row's identity, and it is never
/// written to a derived artifact.
pub const AGGREGATE_IDENTITY: &str = "aggregate:all";

/// The prefix of a group's identity; its keys' values follow, in GROUP BY
/// order.
const GROUP_IDENTITY: &str = "aggregate:group";

/// A wide decimal holds any sum of 64-bit values over fewer rows than this.
const MAX_SUMMED_ROWS: usize = 1 << 62;

/// How each output column of the aggregate reads back.
pub(super) struct AggregatePlan {
    pub(super) groups: Vec<Expr>,
    pub(super) totals: Vec<Expr>,
    /// The key and MIN/MAX columns, under the input fields that type them.
    typed: Vec<Field>,
    outputs: Vec<Output>,
    grouped: bool,
    keys: Vec<String>,
}

enum Output {
    Count {
        name: String,
    },
    Sum {
        name: String,
        unsigned: bool,
    },
    Avg {
        name: String,
        sum: String,
        count: String,
    },
    /// A total over a field that holds no value in this snapshot.
    Null {
        name: String,
    },
}

impl AggregatePlan {
    pub(super) fn new(aggregation: &Aggregation, input: &Schema, rows: usize) -> Result<Self> {
        if rows >= MAX_SUMMED_ROWS {
            return Err(Error::Budget(format!(
                "a total reads at most {MAX_SUMMED_ROWS} rows"
            )));
        }
        let mut plan = Self {
            groups: Vec::new(),
            totals: Vec::new(),
            typed: Vec::new(),
            outputs: Vec::new(),
            grouped: !aggregation.group_by.is_empty(),
            keys: aggregation.group_by.clone(),
        };
        for key in &aggregation.group_by {
            plan.groups.push(ident(key));
            plan.typed.push(input_field(input, key)?.clone());
        }
        for (ordinal, output) in aggregation.outputs.iter().enumerate() {
            plan.total(output, ordinal, input)?;
        }
        Ok(plan)
    }

    fn total(&mut self, output: &Aggregate, ordinal: usize, input: &Schema) -> Result<()> {
        let name = output.alias.clone();
        let Some(field) = &output.field else {
            self.totals.push(count(lit(1_i64)).alias(&name));
            self.outputs.push(Output::Count { name });
            return Ok(());
        };
        let source = input_field(input, field)?;
        let types = rrflow_arrow::field_value_types(source)?;
        let function = output.function;
        if function == AggregateFunction::Count {
            self.totals.push(count(ident(field)).alias(&name));
            self.outputs.push(Output::Count { name });
            return Ok(());
        }
        if types.is_empty() {
            self.totals
                .push(min(lit(ScalarValue::Int64(None))).alias(&name));
            self.outputs.push(Output::Null { name });
            return Ok(());
        }
        match function {
            AggregateFunction::Sum | AggregateFunction::Avg => {
                let unsigned = match types.as_slice() {
                    [RuntimeValueType::Integer] => false,
                    [RuntimeValueType::Unsigned] => true,
                    _ => {
                        return Err(Error::Binding(format!(
                            "{}({field}) needs integer or unsigned values; it holds {types:?}",
                            function.keyword()
                        )))
                    }
                };
                let wide = cast(ident(field), DataType::Decimal128(38, 0));
                if function == AggregateFunction::Sum {
                    self.totals.push(sum(wide).alias(&name));
                    self.outputs.push(Output::Sum { name, unsigned });
                } else {
                    // Names no field can take: a field name has no control character.
                    let sum_name = format!("\u{1}avg_sum_{ordinal}");
                    let count_name = format!("\u{1}avg_count_{ordinal}");
                    self.totals.push(sum(wide).alias(&sum_name));
                    self.totals.push(count(ident(field)).alias(&count_name));
                    self.outputs.push(Output::Avg {
                        name,
                        sum: sum_name,
                        count: count_name,
                    });
                }
            }
            AggregateFunction::Min | AggregateFunction::Max => {
                if !matches!(
                    types.as_slice(),
                    [RuntimeValueType::Bool
                        | RuntimeValueType::Integer
                        | RuntimeValueType::Unsigned
                        | RuntimeValueType::String
                        | RuntimeValueType::Digest]
                ) {
                    return Err(Error::Binding(format!(
                        "{}({field}) needs one bool, integer, unsigned, string or digest type; it holds {types:?}",
                        function.keyword()
                    )));
                }
                let total = if function == AggregateFunction::Min {
                    min(ident(field))
                } else {
                    max(ident(field))
                };
                self.totals.push(total.alias(&name));
                self.typed.push(source.clone().with_name(name));
            }
            AggregateFunction::Count => unreachable!("handled above"),
        }
        Ok(())
    }

    /// The order a grouped result takes after the query's ORDER BY: its keys,
    /// which are unique per group.
    pub(super) fn tie_break(
        &self,
    ) -> impl Iterator<Item = datafusion::logical_expr::SortExpr> + '_ {
        self.keys.iter().map(|key| ident(key).sort(true, false))
    }

    pub(super) fn rows(&self, batch: &RecordBatch) -> Result<Vec<QueryRow>> {
        // Keys and MIN/MAX keep their input's type; read them as stored values.
        let mut fields = vec![Field::new(IDENTITY, DataType::Utf8, false)];
        let mut columns: Vec<ArrayRef> =
            vec![Arc::new(StringArray::from(vec![""; batch.num_rows()]))];
        for field in &self.typed {
            fields.push(field.clone());
            columns.push(column(batch, field.name())?.clone());
        }
        let typed = RecordBatch::try_new(Arc::new(Schema::new(fields)), columns)
            .map_err(|error| Error::Integrity(format!("aggregate result: {error}")))?;
        let mut rows = record_batch_to_rows(&typed)?;
        for (index, row) in rows.iter_mut().enumerate() {
            for output in &self.outputs {
                let (name, value) = self.value(batch, output, index)?;
                row.values.insert(name.clone(), value);
            }
            row.identity = if self.grouped {
                let mut identity = String::from(GROUP_IDENTITY);
                for key in &self.keys {
                    identity.push(':');
                    let value = row.values.get(key).unwrap_or(&RuntimeValue::Null);
                    escape_into(&mut identity, &serde_json::to_string(value)?);
                }
                identity
            } else {
                AGGREGATE_IDENTITY.into()
            };
        }
        Ok(rows)
    }

    fn value<'o>(
        &self,
        batch: &RecordBatch,
        output: &'o Output,
        index: usize,
    ) -> Result<(&'o String, RuntimeValue)> {
        Ok(match output {
            Output::Count { name } => (name, RuntimeValue::Unsigned(counted(batch, name, index)?)),
            Output::Sum { name, unsigned } => {
                let value = match summed(batch, name, index)? {
                    None => RuntimeValue::Null,
                    Some(value) if *unsigned => u64::try_from(value).map_or_else(
                        |_| RuntimeValue::Decimal(value.to_string()),
                        RuntimeValue::Unsigned,
                    ),
                    Some(value) => i64::try_from(value).map_or_else(
                        |_| RuntimeValue::Decimal(value.to_string()),
                        RuntimeValue::Integer,
                    ),
                };
                (name, value)
            }
            Output::Avg { name, sum, count } => {
                let divisor = counted(batch, count, index)?;
                let value = match summed(batch, sum, index)? {
                    Some(total) if divisor > 0 => RuntimeValue::Decimal(average(total, divisor)),
                    _ => RuntimeValue::Null,
                };
                (name, value)
            }
            Output::Null { name } => (name, RuntimeValue::Null),
        })
    }
}

fn input_field<'a>(input: &'a Schema, name: &str) -> Result<&'a Field> {
    input
        .field_with_name(name)
        .map_err(|_| Error::Integrity(format!("snapshot has no column for field {name:?}")))
}

fn column<'a>(batch: &'a RecordBatch, name: &str) -> Result<&'a ArrayRef> {
    batch
        .column_by_name(name)
        .ok_or_else(|| Error::Integrity(format!("aggregate result has no column {name:?}")))
}

fn counted(batch: &RecordBatch, name: &str, index: usize) -> Result<u64> {
    let array = column(batch, name)?
        .as_any()
        .downcast_ref::<Int64Array>()
        .ok_or_else(|| Error::Integrity(format!("count {name:?} is not Int64")))?;
    u64::try_from(array.value(index))
        .map_err(|_| Error::Integrity(format!("count {name:?} is negative")))
}

fn summed(batch: &RecordBatch, name: &str, index: usize) -> Result<Option<i128>> {
    let array = column(batch, name)?
        .as_any()
        .downcast_ref::<Decimal128Array>()
        .ok_or_else(|| Error::Integrity(format!("sum {name:?} is not Decimal128")))?;
    Ok(array.is_valid(index).then(|| array.value(index)))
}

/// `total / count` to [`AVG_SCALE`] places, rounded half away from zero.
fn average(total: i128, count: u64) -> String {
    let count = i128::from(count);
    let scale = 10_i128.pow(AVG_SCALE);
    let magnitude = total.unsigned_abs();
    let divisor = count.unsigned_abs();
    let whole = magnitude / divisor;
    let mut remainder = magnitude % divisor;
    // Long division, one digit at a time, so no product leaves 128 bits.
    let mut fraction: u128 = 0;
    for _ in 0..AVG_SCALE {
        remainder *= 10;
        fraction = fraction * 10 + remainder / divisor;
        remainder %= divisor;
    }
    let (mut whole, mut fraction) = (whole, fraction);
    if remainder * 2 >= divisor {
        fraction += 1;
        if fraction == scale.unsigned_abs() {
            fraction = 0;
            whole += 1;
        }
    }
    let sign = if total < 0 && (whole > 0 || fraction > 0) {
        "-"
    } else {
        ""
    };
    format!(
        "{sign}{whole}.{fraction:0width$}",
        width = AVG_SCALE as usize
    )
}

/// `%` and `:` are escaped so a key's value cannot end its component early.
fn escape_into(out: &mut String, component: &str) {
    for character in component.chars() {
        match character {
            '%' => out.push_str("%25"),
            ':' => out.push_str("%3A"),
            other => out.push(other),
        }
    }
}

/// The one row a MATCH ranking's `COUNT(*)`s return over `rows` ranked rows.
pub(crate) fn ranked_count_row(aggregation: &Aggregation, rows: usize) -> QueryRow {
    let rows = RuntimeValue::Unsigned(u64::try_from(rows).unwrap_or(u64::MAX));
    QueryRow {
        identity: AGGREGATE_IDENTITY.into(),
        values: aggregation
            .outputs
            .iter()
            .map(|output| (output.alias.clone(), rows.clone()))
            .collect::<BTreeMap<_, _>>(),
    }
}

#[cfg(test)]
mod tests {
    use super::average;

    #[test]
    fn averages_round_half_away_from_zero_at_twelve_places() {
        assert_eq!(average(10, 4), "2.500000000000");
        assert_eq!(average(2, 3), "0.666666666667");
        assert_eq!(average(-2, 3), "-0.666666666667");
        assert_eq!(average(1, 3), "0.333333333333");
        assert_eq!(average(-1, 2_000_000_000_000), "-0.000000000001");
        assert_eq!(average(1, 4_000_000_000_000), "0.000000000000");
        assert_eq!(average(0, 7), "0.000000000000");
        assert_eq!(
            average(i128::from(i64::MAX) * 3, 3),
            format!("{}.000000000000", i64::MAX)
        );
    }
}
