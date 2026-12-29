//! Stored parameters: named values kept with the schema, which any query
//! reads as `$name`.
//!
//! ```text
//! PARAM tax_rate VALUE 0.2 DESCRIPTION "VAT, as a fraction"
//! PARAM regions VALUE ("north", "south")
//! PARAM limits VALUE MAP ("low" 1, "high" 10)
//! DROP PARAM tax_rate
//! ```
//!
//! A value is a string in double quotes, `true`, `false`, `null`, a whole
//! number, a decimal, a list in parentheses, or `MAP` with its entries.

use super::*;
use crate::syntax::words::Words;
use std::collections::BTreeMap;

/// The most bytes one parameter's value takes as text, and how deeply its
/// lists and maps nest.
pub const MAX_PARAMETER_VALUE_BYTES: usize = 16 * 1024;
pub const MAX_PARAMETER_VALUE_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterDefinition {
    pub name: String,
    pub value: RuntimeValue,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

impl ParameterDefinition {
    pub(super) fn canonical(&self) -> String {
        let mut text = format!("PARAM {} VALUE {}", self.name, value_text(&self.value));
        described(&mut text, &self.description);
        text
    }
}

/// A parameter's name, as a query writes it after `$`.
pub(super) fn parameter_name(words: &mut Words<'_>) -> Result<String, ParseError> {
    let at = words.offset();
    let name = words.word("a parameter name")?;
    if !rrflow_core::parameter_name(name) {
        return Err(ParseError::new(
            at,
            format!("invalid parameter name {name:?}: letters, digits and _ only, at most 64"),
        ));
    }
    Ok(name.to_owned())
}

/// What follows `PARAM`.
pub(super) fn parameter(words: &mut Words<'_>) -> Result<ParameterDefinition, ParseError> {
    let name = parameter_name(words)?;
    words.expect("VALUE")?;
    let at = words.offset();
    let value = value(words, 1)?;
    if value_text(&value).len() > MAX_PARAMETER_VALUE_BYTES {
        return Err(ParseError::new(
            at,
            format!("a parameter's value takes at most {MAX_PARAMETER_VALUE_BYTES} bytes"),
        ));
    }
    let description = if words.keyword("DESCRIPTION") {
        words.text("a description")?
    } else {
        String::new()
    };
    Ok(ParameterDefinition {
        name,
        value,
        description,
    })
}

/// One value: what `PARAM ... VALUE` and a write statement's field take.
pub(in crate::syntax) fn value(
    words: &mut Words<'_>,
    depth: usize,
) -> Result<RuntimeValue, ParseError> {
    if depth > MAX_PARAMETER_VALUE_DEPTH {
        return Err(words.error(format!(
            "a value nests at most {MAX_PARAMETER_VALUE_DEPTH} deep"
        )));
    }
    if let Some(text) = words.quoted() {
        return Ok(RuntimeValue::String(text));
    }
    if words.symbol('(') {
        let mut values = Vec::new();
        while !words.symbol(')') {
            if !values.is_empty() && !words.symbol(',') {
                return Err(words.error("expected , or ) in a list"));
            }
            values.push(value(words, depth + 1)?);
        }
        return Ok(RuntimeValue::List(values));
    }
    if words.keyword("MAP") {
        if !words.symbol('(') {
            return Err(words.error("expected ( after MAP"));
        }
        let mut entries = BTreeMap::new();
        while !words.symbol(')') {
            if !entries.is_empty() && !words.symbol(',') {
                return Err(words.error("expected , or ) in a map"));
            }
            let at = words.offset();
            let key = words.text("a map key")?;
            if entries
                .insert(key.clone(), value(words, depth + 1)?)
                .is_some()
            {
                return Err(ParseError::new(at, format!("a map names {key:?} twice")));
            }
        }
        return Ok(RuntimeValue::Map(entries));
    }
    let at = words.offset();
    let word = words.word("a value")?;
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit());
    let unsigned = word.strip_prefix('-').unwrap_or(word);
    Ok(match word {
        "true" => RuntimeValue::Bool(true),
        "false" => RuntimeValue::Bool(false),
        "null" => RuntimeValue::Null,
        _ if digits(word) => word.parse().map(RuntimeValue::Unsigned).map_err(|_| {
            ParseError::new(at, format!("{word} is outside the unsigned range"))
        })?,
        _ if digits(unsigned) => word.parse().map(RuntimeValue::Integer).map_err(|_| {
            ParseError::new(at, format!("{word} is outside the integer range"))
        })?,
        _ if unsigned
            .split_once('.')
            .is_some_and(|(whole, fraction)| digits(whole) && digits(fraction)) =>
        {
            RuntimeValue::Decimal(word.to_owned())
        }
        _ => {
            return Err(ParseError::new(
                at,
                format!(
                    "expected a value, found {word:?}: a string in double quotes, true, false, null, a number, a list in ( ) or MAP ( )"
                ),
            ))
        }
    })
}

/// A value as `value` reads it back.
pub(crate) fn value_text(value: &RuntimeValue) -> String {
    match value {
        RuntimeValue::Null => "null".into(),
        RuntimeValue::Bool(flag) => flag.to_string(),
        RuntimeValue::Integer(number) => number.to_string(),
        RuntimeValue::Unsigned(number) => number.to_string(),
        RuntimeValue::Decimal(number) => number.clone(),
        RuntimeValue::String(text) | RuntimeValue::Digest(text) => quote(text),
        RuntimeValue::List(values) => format!(
            "({})",
            values.iter().map(value_text).collect::<Vec<_>>().join(", ")
        ),
        RuntimeValue::Map(entries) => format!(
            "MAP ({})",
            entries
                .iter()
                .map(|(key, value)| format!("{} {}", quote(key), value_text(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

/// The name of a value's type, as the schema's field types are named.
pub(crate) fn value_type_name(value: &RuntimeValue) -> &'static str {
    match value {
        RuntimeValue::Null => "null",
        RuntimeValue::Bool(_) => "bool",
        RuntimeValue::Integer(_) => "integer",
        RuntimeValue::Unsigned(_) => "unsigned",
        RuntimeValue::Decimal(_) => "decimal",
        RuntimeValue::String(_) => "string",
        RuntimeValue::Digest(_) => "digest",
        RuntimeValue::List(_) => "list",
        RuntimeValue::Map(_) => "map",
    }
}
