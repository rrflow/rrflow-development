//! `ASSERT` value checks: every committed value of a property passes each of
//! its checks, or the commit is refused naming the check. A `MATCHES` pattern
//! compiles on each check; patterns are bounded by `value_pattern`'s limits.

use std::cmp::Ordering;

use rrflow_core::{Result, RuntimeValue, RuntimeValueCheck};

use crate::value_order::compare_values;

/// Refuses `value` when it fails one of `checks`, naming the object, type and property.
pub(super) fn check_value(
    object: &str,
    kind: &impl std::fmt::Display,
    name: &str,
    value: &RuntimeValue,
    checks: &[RuntimeValueCheck],
) -> Result<()> {
    for check in checks {
        let failed = match check {
            RuntimeValueCheck::AtLeast(bound) => {
                !ordered(value, bound, |order| order != Ordering::Less)
            }
            RuntimeValueCheck::Above(bound) => {
                !ordered(value, bound, |order| order == Ordering::Greater)
            }
            RuntimeValueCheck::AtMost(bound) => {
                !ordered(value, bound, |order| order != Ordering::Greater)
            }
            RuntimeValueCheck::Below(bound) => {
                !ordered(value, bound, |order| order == Ordering::Less)
            }
            RuntimeValueCheck::OneOf(allowed) => {
                !allowed.iter().any(|allowed| same(value, allowed))
            }
            RuntimeValueCheck::LengthAtLeast(count) => {
                length(value).is_none_or(|length| length < *count)
            }
            RuntimeValueCheck::LengthAtMost(count) => {
                length(value).is_none_or(|length| length > *count)
            }
            RuntimeValueCheck::Matches(pattern) => match value {
                RuntimeValue::String(text) | RuntimeValue::Digest(text) => {
                    !crate::value_pattern::matches(pattern, text)
                }
                _ => true,
            },
        };
        if failed {
            return Err(rrflow_core::Error::InvalidRuntime {
                reason: format!(
                    "{object} type {kind} property {name:?} value {} fails ASSERT {}",
                    shown(value),
                    described(check)
                ),
            });
        }
    }
    Ok(())
}

fn ordered(value: &RuntimeValue, bound: &RuntimeValue, holds: impl Fn(Ordering) -> bool) -> bool {
    compare_values(value, bound).is_some_and(holds)
}

/// Equal values; decimals compare by value, so `1.50` is `1.5`.
fn same(value: &RuntimeValue, allowed: &RuntimeValue) -> bool {
    match (value, allowed) {
        (RuntimeValue::Decimal(_), RuntimeValue::Decimal(_)) => {
            compare_values(value, allowed) == Some(Ordering::Equal)
        }
        _ => value == allowed,
    }
}

/// Characters of a string, items of a list, entries of a map.
fn length(value: &RuntimeValue) -> Option<u64> {
    match value {
        RuntimeValue::String(text) => Some(text.chars().count() as u64),
        RuntimeValue::List(items) => Some(items.len() as u64),
        RuntimeValue::Map(entries) => Some(entries.len() as u64),
        _ => None,
    }
}

fn described(check: &RuntimeValueCheck) -> String {
    match check {
        RuntimeValueCheck::AtLeast(bound) => format!(">= {}", shown(bound)),
        RuntimeValueCheck::Above(bound) => format!("> {}", shown(bound)),
        RuntimeValueCheck::AtMost(bound) => format!("<= {}", shown(bound)),
        RuntimeValueCheck::Below(bound) => format!("< {}", shown(bound)),
        RuntimeValueCheck::OneOf(allowed) => format!(
            "IN ({})",
            allowed.iter().map(shown).collect::<Vec<_>>().join(", ")
        ),
        RuntimeValueCheck::LengthAtLeast(count) => format!("LENGTH >= {count}"),
        RuntimeValueCheck::LengthAtMost(count) => format!("LENGTH <= {count}"),
        RuntimeValueCheck::Matches(pattern) => format!("MATCHES {pattern:?}"),
    }
}

fn shown(value: &RuntimeValue) -> String {
    match value {
        RuntimeValue::String(text) | RuntimeValue::Digest(text) => format!("{text:?}"),
        RuntimeValue::Decimal(number) => number.clone(),
        RuntimeValue::Integer(number) => number.to_string(),
        RuntimeValue::Unsigned(number) => number.to_string(),
        RuntimeValue::Bool(flag) => flag.to_string(),
        RuntimeValue::Null => "null".into(),
        RuntimeValue::List(items) => format!("a list of {}", items.len()),
        RuntimeValue::Map(entries) => format!("a map of {}", entries.len()),
    }
}
