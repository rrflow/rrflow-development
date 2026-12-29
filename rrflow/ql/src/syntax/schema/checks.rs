//! `ASSERT` value checks on a field: `name >= 0`, `name IN ("a", "b")`,
//! `name LENGTH <= 64` and `name MATCHES "^[a-z]+$"`, joined with `AND`.
//! rrflowKV enforces them at commit.

use super::*;
use crate::syntax::words::Words;
use rrflow_core::{RuntimeValue, RuntimeValueCheck};

/// The checks after `ASSERT`, each naming the field `name` they belong to.
pub(super) fn parse_checks(
    words: &mut Words<'_>,
    name: &str,
    value_type: RuntimeValueType,
) -> Result<Vec<RuntimeValueCheck>, ParseError> {
    let mut checks = Vec::new();
    loop {
        if words.field_name()? != name {
            return Err(words.error(format!("an ASSERT on field {name:?} must name it")));
        }
        let check = if words.keyword("IN") {
            if !allows_set(value_type) {
                return Err(words.error(format!(
                    "IN does not apply to {} fields",
                    type_word(value_type)
                )));
            }
            if !words.symbol('(') {
                return Err(words.error("expected ( after IN"));
            }
            let mut values = vec![literal(words, value_type)?];
            while words.symbol(',') {
                values.push(literal(words, value_type)?);
            }
            if !words.symbol(')') {
                return Err(words.error("expected , or ) in an IN list"));
            }
            RuntimeValueCheck::OneOf(values)
        } else if words.keyword("MATCHES") {
            if !matches!(
                value_type,
                RuntimeValueType::String | RuntimeValueType::Digest
            ) {
                return Err(words.error(format!(
                    "MATCHES does not apply to {} fields",
                    type_word(value_type)
                )));
            }
            let pattern = words.text("a pattern")?;
            if let Err(refused) = rrflow_kv::value_pattern::compile(&pattern) {
                return Err(words.error(refused.reason));
            }
            RuntimeValueCheck::Matches(pattern)
        } else if words.keyword("LENGTH") {
            if !matches!(
                value_type,
                RuntimeValueType::String | RuntimeValueType::List | RuntimeValueType::Map
            ) {
                return Err(words.error(format!(
                    "LENGTH does not apply to {} fields",
                    type_word(value_type)
                )));
            }
            let operator = words.word("<= or >=")?;
            let count = words.count()?;
            match operator {
                "<=" => RuntimeValueCheck::LengthAtMost(count),
                ">=" => RuntimeValueCheck::LengthAtLeast(count),
                _ => return Err(words.error("a LENGTH check takes <= or >=")),
            }
        } else {
            let operator = words.word("a comparison")?;
            if !matches!(operator, ">=" | ">" | "<=" | "<") {
                return Err(words.error(format!(
                    "unknown comparison {operator:?}; use >=, >, <=, <, IN, LENGTH or MATCHES"
                )));
            }
            if !matches!(
                value_type,
                RuntimeValueType::Integer
                    | RuntimeValueType::Unsigned
                    | RuntimeValueType::Decimal
                    | RuntimeValueType::String
            ) {
                return Err(words.error(format!(
                    "{operator} does not apply to {} fields",
                    type_word(value_type)
                )));
            }
            let value = literal(words, value_type)?;
            match operator {
                ">=" => RuntimeValueCheck::AtLeast(value),
                ">" => RuntimeValueCheck::Above(value),
                "<=" => RuntimeValueCheck::AtMost(value),
                _ => RuntimeValueCheck::Below(value),
            }
        };
        checks.push(check);
        if !words.keyword("AND") {
            return Ok(checks);
        }
    }
}

/// `ASSERT` and the checks, as `parse_checks` reads them back.
pub(super) fn checks_text(name: &str, checks: &[RuntimeValueCheck]) -> String {
    let field = field_name(name);
    let clauses = checks
        .iter()
        .map(|check| match check {
            RuntimeValueCheck::AtLeast(value) => format!("{field} >= {}", literal_text(value)),
            RuntimeValueCheck::Above(value) => format!("{field} > {}", literal_text(value)),
            RuntimeValueCheck::AtMost(value) => format!("{field} <= {}", literal_text(value)),
            RuntimeValueCheck::Below(value) => format!("{field} < {}", literal_text(value)),
            RuntimeValueCheck::OneOf(values) => format!(
                "{field} IN ({})",
                values
                    .iter()
                    .map(literal_text)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            RuntimeValueCheck::LengthAtLeast(count) => format!("{field} LENGTH >= {count}"),
            RuntimeValueCheck::LengthAtMost(count) => format!("{field} LENGTH <= {count}"),
            RuntimeValueCheck::Matches(pattern) => format!("{field} MATCHES {}", quote(pattern)),
        })
        .collect::<Vec<_>>();
    format!(" ASSERT {}", clauses.join(" AND "))
}

fn allows_set(value_type: RuntimeValueType) -> bool {
    !matches!(
        value_type,
        RuntimeValueType::Null | RuntimeValueType::List | RuntimeValueType::Map
    )
}

fn type_word(value_type: RuntimeValueType) -> &'static str {
    word_of(&VALUE_TYPES, value_type)
}

/// One value of the field's own type.
fn literal(
    words: &mut Words<'_>,
    value_type: RuntimeValueType,
) -> Result<RuntimeValue, ParseError> {
    let what = format!("a value of type {}", type_word(value_type));
    let value = match value_type {
        RuntimeValueType::String => RuntimeValue::String(words.text(&what)?),
        RuntimeValueType::Digest => RuntimeValue::Digest(words.text(&what)?),
        RuntimeValueType::Integer => words
            .word(&what)?
            .parse()
            .map(RuntimeValue::Integer)
            .ok()
            .ok_or_else(|| words.error(format!("expected {what}")))?,
        RuntimeValueType::Unsigned => words
            .word(&what)?
            .parse()
            .map(RuntimeValue::Unsigned)
            .ok()
            .ok_or_else(|| words.error(format!("expected {what}")))?,
        RuntimeValueType::Decimal => {
            let word = words.word(&what)?;
            if !rrflow_kv::value_order::is_orderable(&RuntimeValue::Decimal(word.to_owned())) {
                return Err(words.error(format!("expected {what}")));
            }
            RuntimeValue::Decimal(word.to_owned())
        }
        RuntimeValueType::Bool => match words.word(&what)? {
            "true" => RuntimeValue::Bool(true),
            "false" => RuntimeValue::Bool(false),
            _ => return Err(words.error(format!("expected {what}"))),
        },
        RuntimeValueType::Null | RuntimeValueType::List | RuntimeValueType::Map => {
            return Err(words.error(format!(
                "{} fields take no value checks",
                type_word(value_type)
            )))
        }
    };
    Ok(value)
}

fn literal_text(value: &RuntimeValue) -> String {
    match value {
        RuntimeValue::String(text) | RuntimeValue::Digest(text) => quote(text),
        RuntimeValue::Integer(number) => number.to_string(),
        RuntimeValue::Unsigned(number) => number.to_string(),
        RuntimeValue::Decimal(number) => number.clone(),
        RuntimeValue::Bool(flag) => flag.to_string(),
        other => format!("{other:?}"),
    }
}
