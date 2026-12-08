//! The order of runtime values: integers, unsigned numbers, exact decimals and
//! strings. Filters and `ASSERT` value checks compare through this one rule.

use std::cmp::Ordering;

use rrflow_core::RuntimeValue;

/// Whether `value` takes part in ordering comparisons.
pub fn is_orderable(value: &RuntimeValue) -> bool {
    match value {
        RuntimeValue::Integer(_) | RuntimeValue::Unsigned(_) | RuntimeValue::String(_) => true,
        RuntimeValue::Decimal(value) => decimal_parts(value).is_some(),
        _ => false,
    }
}

/// The order of two values, or `None` when they do not compare.
pub fn compare_values(left: &RuntimeValue, right: &RuntimeValue) -> Option<Ordering> {
    match (left, right) {
        (RuntimeValue::Integer(left), RuntimeValue::Integer(right)) => Some(left.cmp(right)),
        (RuntimeValue::Unsigned(left), RuntimeValue::Unsigned(right)) => Some(left.cmp(right)),
        (RuntimeValue::Integer(left), RuntimeValue::Unsigned(right)) => {
            if *left < 0 {
                Some(Ordering::Less)
            } else {
                Some((*left as u64).cmp(right))
            }
        }
        (RuntimeValue::Unsigned(left), RuntimeValue::Integer(right)) => compare_values(
            &RuntimeValue::Integer(*right),
            &RuntimeValue::Unsigned(*left),
        )
        .map(Ordering::reverse),
        (RuntimeValue::Decimal(left), RuntimeValue::Decimal(right)) => compare_decimal(left, right),
        (RuntimeValue::String(left), RuntimeValue::String(right)) => Some(left.cmp(right)),
        _ => None,
    }
}

fn compare_decimal(left: &str, right: &str) -> Option<Ordering> {
    let (left_negative, left_digits, left_exponent) = decimal_parts(left)?;
    let (right_negative, right_digits, right_exponent) = decimal_parts(right)?;
    // Zero has no magnitude: it sits between the negatives and the positives.
    match (left_digits == "0", right_digits == "0") {
        (true, true) => return Some(Ordering::Equal),
        (true, false) => {
            return Some(if right_negative {
                Ordering::Greater
            } else {
                Ordering::Less
            })
        }
        (false, true) => {
            return Some(if left_negative {
                Ordering::Less
            } else {
                Ordering::Greater
            })
        }
        (false, false) => {}
    }
    if left_negative != right_negative {
        return Some(if left_negative {
            Ordering::Less
        } else {
            Ordering::Greater
        });
    }
    let left_magnitude = left_digits.len() as i64 + left_exponent;
    let right_magnitude = right_digits.len() as i64 + right_exponent;
    let mut ordering = left_magnitude.cmp(&right_magnitude);
    if ordering == Ordering::Equal {
        let width = left_digits.len().max(right_digits.len());
        ordering = (0..width)
            .map(|index| {
                let left = left_digits.as_bytes().get(index).copied().unwrap_or(b'0');
                let right = right_digits.as_bytes().get(index).copied().unwrap_or(b'0');
                left.cmp(&right)
            })
            .find(|ordering| *ordering != Ordering::Equal)
            .unwrap_or(Ordering::Equal);
    }
    Some(if left_negative {
        ordering.reverse()
    } else {
        ordering
    })
}

fn decimal_parts(value: &str) -> Option<(bool, String, i64)> {
    let (mantissa, exponent) = match value.find(['e', 'E']) {
        Some(index) => {
            if value[index + 1..].contains(['e', 'E']) {
                return None;
            }
            let exponent = value[index + 1..].parse::<i64>().ok()?;
            if exponent.unsigned_abs() > 1_000_000 {
                return None;
            }
            (&value[..index], exponent)
        }
        None => (value, 0),
    };
    let (negative, mantissa) = match mantissa.as_bytes().first() {
        Some(b'-') => (true, &mantissa[1..]),
        Some(b'+') => (false, &mantissa[1..]),
        _ => (false, mantissa),
    };
    let mut parts = mantissa.split('.');
    let whole = parts.next()?;
    let fraction = parts.next().unwrap_or_default();
    if parts.next().is_some()
        || (whole.is_empty() && fraction.is_empty())
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    let mut digits = format!("{whole}{fraction}");
    let leading = digits.bytes().take_while(|byte| *byte == b'0').count();
    digits.drain(..leading);
    if digits.is_empty() {
        return Some((false, "0".into(), 0));
    }
    let mut exponent = exponent.checked_sub(fraction.len() as i64)?;
    while digits.ends_with('0') {
        digits.pop();
        exponent = exponent.checked_add(1)?;
    }
    Some((negative, digits, exponent))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimal_ranges_compare_without_floating_point_loss() {
        assert_eq!(
            compare_decimal("9007199254740993", "9007199254740992"),
            Some(Ordering::Greater)
        );
        assert_eq!(compare_decimal("1.20e2", "120"), Some(Ordering::Equal));
        assert_eq!(compare_decimal("-0.001", "-0.0009"), Some(Ordering::Less));
        assert_eq!(compare_decimal("0.01", "0"), Some(Ordering::Greater));
        assert_eq!(compare_decimal("0", "0.01"), Some(Ordering::Less));
        assert_eq!(compare_decimal("-0.01", "0"), Some(Ordering::Less));
        assert_eq!(compare_decimal("0", "-250"), Some(Ordering::Greater));
        assert_eq!(compare_decimal("-0", "0.00"), Some(Ordering::Equal));
    }
}
