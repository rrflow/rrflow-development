//! Evaluating bound expressions over one row: exact whole-number arithmetic,
//! the language's functions, and comparisons that are unknown on null.

use super::*;
use crate::{
    ArithmeticOperator, BoundComputed, BoundExpression, ComparisonOperator, ScalarFunction,
    StoredFunctions,
};
use std::cmp::Ordering;

/// The stored-function calls one query makes, over all its rows.
pub const MAX_STORED_CALLS: usize = 10_000;

/// What an evaluation may use beyond the row.
pub(super) struct Evaluator<'a> {
    functions: Option<&'a dyn StoredFunctions>,
    stored_calls: std::cell::Cell<usize>,
}

impl<'a> Evaluator<'a> {
    pub(super) fn new(functions: Option<&'a dyn StoredFunctions>) -> Self {
        Self {
            functions,
            stored_calls: std::cell::Cell::new(0),
        }
    }

    /// Computes each column for each row, in order, so a later column may
    /// read an earlier one.
    pub(super) fn materialize(
        &self,
        rows: &mut [QueryRow],
        columns: &[BoundComputed],
    ) -> Result<()> {
        for row in rows {
            for column in columns {
                let value = self
                    .value(&column.expression, &row.values)
                    .map_err(|error| at_row(error, &row.identity))?;
                row.values.insert(column.name.clone(), value);
            }
        }
        Ok(())
    }

    /// Whether a predicate is true for the row; unknown is not.
    pub(super) fn holds(&self, predicate: &BoundExpression, row: &QueryRow) -> Result<bool> {
        self.value(predicate, &row.values)
            .map(|value| value == RuntimeValue::Bool(true))
            .map_err(|error| at_row(error, &row.identity))
    }

    fn value(
        &self,
        expression: &BoundExpression,
        row: &BTreeMap<String, RuntimeValue>,
    ) -> Result<RuntimeValue> {
        Ok(match expression {
            BoundExpression::Field { name } => row.get(name).cloned().unwrap_or(RuntimeValue::Null),
            BoundExpression::Value { value } => value.clone(),
            BoundExpression::Negate { operand } => match whole(&self.value(operand, row)?)? {
                None => RuntimeValue::Null,
                Some(value) => integer(-value)?,
            },
            BoundExpression::Arithmetic {
                operator,
                unsigned,
                left,
                right,
            } => {
                let (Some(left), Some(right)) = (
                    whole(&self.value(left, row)?)?,
                    whole(&self.value(right, row)?)?,
                ) else {
                    return Ok(RuntimeValue::Null);
                };
                let result = match operator {
                    ArithmeticOperator::Add => left.checked_add(right),
                    ArithmeticOperator::Subtract => left.checked_sub(right),
                    ArithmeticOperator::Multiply => left.checked_mul(right),
                    ArithmeticOperator::Divide | ArithmeticOperator::Remainder if right == 0 => {
                        return Err(Error::Execution("division by zero".into()))
                    }
                    ArithmeticOperator::Divide => left.checked_div(right),
                    ArithmeticOperator::Remainder => left.checked_rem(right),
                }
                .ok_or_else(|| Error::Execution("a whole number is out of range".into()))?;
                if *unsigned {
                    RuntimeValue::Unsigned(u64::try_from(result).map_err(|_| {
                        Error::Execution(format!("{result} is outside the unsigned range"))
                    })?)
                } else {
                    integer(result)?
                }
            }
            BoundExpression::Call {
                function,
                unsigned,
                arguments,
            } => {
                let arguments = arguments
                    .iter()
                    .map(|argument| self.value(argument, row))
                    .collect::<Result<Vec<_>>>()?;
                call(*function, *unsigned, &arguments)?
            }
            BoundExpression::Stored {
                function,
                arguments,
                ..
            } => {
                let functions = self.functions.ok_or_else(|| {
                    Error::Execution(format!(
                        "fn:{function} needs the engine's function catalogue, which this path does not have"
                    ))
                })?;
                let calls = self.stored_calls.get() + 1;
                if calls > MAX_STORED_CALLS {
                    return Err(Error::Budget(format!(
                        "a query calls stored functions at most {MAX_STORED_CALLS} times"
                    )));
                }
                self.stored_calls.set(calls);
                let mut arguments = arguments
                    .iter()
                    .map(|argument| self.value(argument, row))
                    .collect::<Result<Vec<_>>>()?;
                // One argument is the function's input; several are a list.
                let input = if arguments.len() == 1 {
                    arguments.remove(0)
                } else {
                    RuntimeValue::List(arguments)
                };
                functions.call(function, &input)?
            }
            BoundExpression::Compare {
                left,
                comparison,
                right,
            } => match compare(&self.value(left, row)?, &self.value(right, row)?)? {
                None => RuntimeValue::Null,
                Some(order) => RuntimeValue::Bool(match comparison {
                    ComparisonOperator::Equal => order == Ordering::Equal,
                    ComparisonOperator::NotEqual => order != Ordering::Equal,
                    ComparisonOperator::LessThan => order == Ordering::Less,
                    ComparisonOperator::LessThanOrEqual => order != Ordering::Greater,
                    ComparisonOperator::GreaterThan => order == Ordering::Greater,
                    ComparisonOperator::GreaterThanOrEqual => order != Ordering::Less,
                    ComparisonOperator::Match | ComparisonOperator::MatchAll => {
                        return Err(Error::Integrity(
                            "MATCH reached the expression evaluator".into(),
                        ))
                    }
                }),
            },
            BoundExpression::In { operand, values } => {
                let operand = self.value(operand, row)?;
                let mut found = false;
                for value in values {
                    found |= match (&operand, value) {
                        (RuntimeValue::Null, RuntimeValue::Null) => true,
                        (RuntimeValue::Null, _) | (_, RuntimeValue::Null) => false,
                        _ => compare(&operand, value)? == Some(Ordering::Equal),
                    };
                }
                RuntimeValue::Bool(found)
            }
            BoundExpression::Holds { member } => {
                RuntimeValue::Bool(self.value(member, row)? == RuntimeValue::Bool(true))
            }
            // Three-valued: false decides AND, true decides OR, and an
            // unknown member leaves the rest unknown.
            BoundExpression::All { members } | BoundExpression::Any { members } => {
                let decides = matches!(expression, BoundExpression::Any { .. });
                let mut unknown = false;
                for member in members {
                    match self.value(member, row)? {
                        RuntimeValue::Bool(value) if value == decides => {
                            return Ok(RuntimeValue::Bool(decides))
                        }
                        RuntimeValue::Bool(_) => {}
                        _ => unknown = true,
                    }
                }
                if unknown {
                    RuntimeValue::Null
                } else {
                    RuntimeValue::Bool(!decides)
                }
            }
            BoundExpression::Not { member } => match self.value(member, row)? {
                RuntimeValue::Bool(value) => RuntimeValue::Bool(!value),
                _ => RuntimeValue::Null,
            },
        })
    }
}

fn at_row(error: Error, identity: &str) -> Error {
    match error {
        Error::Execution(message) => Error::Execution(format!("{message} (row {identity})")),
        other => other,
    }
}

/// A whole number as it enters arithmetic; `None` for null.
fn whole(value: &RuntimeValue) -> Result<Option<i128>> {
    match value {
        RuntimeValue::Null => Ok(None),
        RuntimeValue::Integer(value) => Ok(Some(i128::from(*value))),
        RuntimeValue::Unsigned(value) => Ok(Some(i128::from(*value))),
        other => Err(Error::Execution(format!(
            "arithmetic takes whole numbers, not {}",
            described(other)
        ))),
    }
}

fn integer(value: i128) -> Result<RuntimeValue> {
    i64::try_from(value)
        .map(RuntimeValue::Integer)
        .map_err(|_| Error::Execution(format!("{value} is outside the integer range")))
}

fn text(function: ScalarFunction, value: &RuntimeValue) -> Result<&str> {
    match value {
        RuntimeValue::String(value) => Ok(value),
        other => Err(Error::Execution(format!(
            "{} takes a string, not {}",
            function.name(),
            described(other)
        ))),
    }
}

fn described(value: &RuntimeValue) -> String {
    match value {
        RuntimeValue::Null => "null".into(),
        RuntimeValue::Bool(value) => format!("the boolean {value}"),
        RuntimeValue::Integer(value) => format!("the integer {value}"),
        RuntimeValue::Unsigned(value) => format!("the unsigned number {value}"),
        RuntimeValue::Decimal(value) => format!("the decimal {value}"),
        RuntimeValue::String(_) => "a string".into(),
        RuntimeValue::Digest(_) => "a digest".into(),
        RuntimeValue::List(_) => "a list".into(),
        RuntimeValue::Map(_) => "a map".into(),
    }
}

fn call(
    function: ScalarFunction,
    unsigned: bool,
    arguments: &[RuntimeValue],
) -> Result<RuntimeValue> {
    let null = |index: usize| matches!(arguments.get(index), Some(RuntimeValue::Null) | None);
    match function {
        ScalarFunction::Concat => {
            let mut out = String::new();
            for argument in arguments {
                match argument {
                    RuntimeValue::Null => {}
                    RuntimeValue::String(value)
                    | RuntimeValue::Decimal(value)
                    | RuntimeValue::Digest(value) => out.push_str(value),
                    RuntimeValue::Integer(value) => out.push_str(&value.to_string()),
                    RuntimeValue::Unsigned(value) => out.push_str(&value.to_string()),
                    RuntimeValue::Bool(value) => out.push_str(&value.to_string()),
                    other => {
                        return Err(Error::Execution(format!(
                            "concat takes strings, numbers and booleans, not {}",
                            described(other)
                        )))
                    }
                }
            }
            return Ok(RuntimeValue::String(out));
        }
        ScalarFunction::Coalesce => {
            return Ok(arguments
                .iter()
                .find(|argument| **argument != RuntimeValue::Null)
                .cloned()
                .unwrap_or(RuntimeValue::Null))
        }
        _ => {}
    }
    if (0..arguments.len()).any(null) {
        return Ok(RuntimeValue::Null);
    }
    Ok(match function {
        ScalarFunction::Lower => {
            RuntimeValue::String(text(function, &arguments[0])?.to_lowercase())
        }
        ScalarFunction::Upper => {
            RuntimeValue::String(text(function, &arguments[0])?.to_uppercase())
        }
        ScalarFunction::Trim => RuntimeValue::String(text(function, &arguments[0])?.trim().into()),
        ScalarFunction::Length => RuntimeValue::Unsigned(match &arguments[0] {
            RuntimeValue::String(value) => value.chars().count() as u64,
            RuntimeValue::List(values) => values.len() as u64,
            RuntimeValue::Map(values) => values.len() as u64,
            other => {
                return Err(Error::Execution(format!(
                    "length takes a string, a list or a map, not {}",
                    described(other)
                )))
            }
        }),
        ScalarFunction::Substring => {
            let value = text(function, &arguments[0])?;
            let start = whole(&arguments[1])?.unwrap_or(1);
            let length = match arguments.get(2) {
                Some(length) => whole(length)?.unwrap_or(0),
                None => i128::MAX,
            };
            if start < 1 || length < 0 {
                return Err(Error::Execution(
                    "substring counts characters from 1 and takes a length of 0 or more".into(),
                ));
            }
            let skip = usize::try_from(start - 1).unwrap_or(usize::MAX);
            let take = usize::try_from(length).unwrap_or(usize::MAX);
            RuntimeValue::String(value.chars().skip(skip).take(take).collect())
        }
        ScalarFunction::Replace => RuntimeValue::String(text(function, &arguments[0])?.replace(
            text(function, &arguments[1])?,
            text(function, &arguments[2])?,
        )),
        ScalarFunction::StartsWith => RuntimeValue::Bool(
            text(function, &arguments[0])?.starts_with(text(function, &arguments[1])?),
        ),
        ScalarFunction::EndsWith => RuntimeValue::Bool(
            text(function, &arguments[0])?.ends_with(text(function, &arguments[1])?),
        ),
        ScalarFunction::Contains => RuntimeValue::Bool(
            text(function, &arguments[0])?.contains(text(function, &arguments[1])?),
        ),
        ScalarFunction::Abs => {
            let value = whole(&arguments[0])?.unwrap_or(0).abs();
            if unsigned {
                RuntimeValue::Unsigned(u64::try_from(value).map_err(|_| {
                    Error::Execution(format!("{value} is outside the unsigned range"))
                })?)
            } else {
                integer(value)?
            }
        }
        ScalarFunction::Concat | ScalarFunction::Coalesce => unreachable!("returned above"),
    })
}

/// How two values order; `None` when either is null. Numbers compare by
/// value across integer, unsigned and decimal; strings by their bytes.
fn compare(left: &RuntimeValue, right: &RuntimeValue) -> Result<Option<Ordering>> {
    use RuntimeValue as V;
    Ok(Some(match (left, right) {
        (V::Null, _) | (_, V::Null) => return Ok(None),
        (V::String(left), V::String(right)) | (V::Digest(left), V::Digest(right)) => {
            left.as_bytes().cmp(right.as_bytes())
        }
        (V::Bool(left), V::Bool(right)) => left.cmp(right),
        (
            V::Integer(_) | V::Unsigned(_) | V::Decimal(_),
            V::Integer(_) | V::Unsigned(_) | V::Decimal(_),
        ) => Number::of(left)?.cmp(&Number::of(right)?),
        _ => {
            return Err(Error::Execution(format!(
                "{} is not compared with {}",
                described(left),
                described(right)
            )))
        }
    }))
}

/// A number as its sign and digits, so a decimal of any length compares
/// exactly with a whole number.
#[derive(PartialEq, Eq)]
struct Number {
    negative: bool,
    /// Digits before the point, without leading zeros.
    whole: String,
    /// Digits after the point, without trailing zeros.
    fraction: String,
}

impl Number {
    fn of(value: &RuntimeValue) -> Result<Self> {
        let text = match value {
            RuntimeValue::Integer(value) => value.to_string(),
            RuntimeValue::Unsigned(value) => value.to_string(),
            RuntimeValue::Decimal(value) => value.clone(),
            other => {
                return Err(Error::Integrity(format!(
                    "{} is not a number",
                    described(other)
                )))
            }
        };
        let (negative, digits) = match text.strip_prefix('-') {
            Some(digits) => (true, digits),
            None => (false, text.strip_prefix('+').unwrap_or(&text)),
        };
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let plain = |part: &str| part.bytes().all(|byte| byte.is_ascii_digit());
        if (whole.is_empty() && fraction.is_empty()) || !plain(whole) || !plain(fraction) {
            return Err(Error::Execution(format!(
                "the decimal {text:?} is not written as plain digits and cannot be compared"
            )));
        }
        let whole = whole.trim_start_matches('0').to_owned();
        let fraction = fraction.trim_end_matches('0').to_owned();
        Ok(Self {
            // Zero has no sign.
            negative: negative && !(whole.is_empty() && fraction.is_empty()),
            whole,
            fraction,
        })
    }

    fn cmp(&self, other: &Self) -> Ordering {
        let magnitude = |left: &Self, right: &Self| {
            left.whole
                .len()
                .cmp(&right.whole.len())
                .then_with(|| left.whole.cmp(&right.whole))
                .then_with(|| left.fraction.cmp(&right.fraction))
        };
        match (self.negative, other.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => magnitude(self, other),
            (true, true) => magnitude(other, self),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decimal(text: &str) -> RuntimeValue {
        RuntimeValue::Decimal(text.into())
    }

    #[test]
    fn numbers_compare_by_value_across_integer_unsigned_and_decimal() {
        let order = |left, right| compare(&left, &right).expect("comparable");
        assert_eq!(
            order(RuntimeValue::Integer(-1), RuntimeValue::Unsigned(u64::MAX)),
            Some(Ordering::Less)
        );
        assert_eq!(
            order(RuntimeValue::Unsigned(2), decimal("2.000")),
            Some(Ordering::Equal)
        );
        assert_eq!(
            order(decimal("-0.5"), decimal("-0.25")),
            Some(Ordering::Less)
        );
        assert_eq!(
            order(decimal("10.01"), decimal("9.999999999999")),
            Some(Ordering::Greater)
        );
        assert_eq!(
            order(decimal("-0.0"), RuntimeValue::Integer(0)),
            Some(Ordering::Equal)
        );
        // Longer than any machine integer.
        assert_eq!(
            order(
                decimal("340282366920938463463374607431768211456"),
                RuntimeValue::Unsigned(u64::MAX)
            ),
            Some(Ordering::Greater)
        );
        assert_eq!(order(RuntimeValue::Null, RuntimeValue::Integer(1)), None);
        assert!(compare(&decimal("1e5"), &RuntimeValue::Integer(1)).is_err());
        assert!(compare(&RuntimeValue::String("1".into()), &RuntimeValue::Integer(1)).is_err());
    }

    #[test]
    fn and_or_and_not_are_three_valued() {
        let value = |value| BoundExpression::Value { value };
        let (yes, no, unknown) = (
            value(RuntimeValue::Bool(true)),
            value(RuntimeValue::Bool(false)),
            value(RuntimeValue::Null),
        );
        let evaluator = Evaluator::new(None);
        let run = |expression: BoundExpression| {
            evaluator
                .value(&expression, &BTreeMap::new())
                .expect("evaluates")
        };
        let all = |members| BoundExpression::All { members };
        let any = |members| BoundExpression::Any { members };
        assert_eq!(
            run(all(vec![unknown.clone(), no.clone()])),
            RuntimeValue::Bool(false)
        );
        assert_eq!(
            run(all(vec![unknown.clone(), yes.clone()])),
            RuntimeValue::Null
        );
        assert_eq!(
            run(any(vec![unknown.clone(), yes.clone()])),
            RuntimeValue::Bool(true)
        );
        assert_eq!(
            run(any(vec![unknown.clone(), no.clone()])),
            RuntimeValue::Null
        );
        assert_eq!(
            run(BoundExpression::Not {
                member: Box::new(unknown.clone())
            }),
            RuntimeValue::Null
        );
        assert_eq!(
            run(BoundExpression::Holds {
                member: Box::new(unknown)
            }),
            RuntimeValue::Bool(false)
        );
    }
}
