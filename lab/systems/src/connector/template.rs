//! Filling a connector's request text and bodies with a run's values.
//!
//! A placeholder is `{{name}}`. A JSON string that is exactly one placeholder becomes
//! the value itself, so a number stays a number and a vector stays an array;
//! `{{name:text}}` makes it text instead. Inside longer text the value is written as
//! text. A name the run has no value for is an error, never an empty string.
use rrflow_lab_core::Result;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt::Write as _;

/// The values one request is filled from.
#[derive(Debug, Default, Clone)]
pub struct Values(BTreeMap<String, Value>);

impl Values {
    pub fn set(&mut self, name: &str, value: impl Into<Value>) {
        self.0.insert(name.to_string(), value.into());
    }

    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Self {
        self.set(name, value);
        self
    }

    pub fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    fn get(&self, name: &str) -> Result<&Value> {
        self.0.get(name).ok_or_else(|| {
            format!("the connector uses {{{{{name}}}}}, which this request has no value for")
        })
    }
}

/// A placeholder's name without its `:text` ending.
pub fn bare(name: &str) -> &str {
    name.strip_suffix(":text").unwrap_or(name).trim()
}

/// The placeholder names in `text`, in order, as written.
pub fn names(text: &str) -> Result<Vec<&str>> {
    let mut found = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| format!("unclosed placeholder in `{text}`"))?;
        found.push(after[..end].trim());
        rest = &after[end + 2..];
    }
    Ok(found)
}

/// Every placeholder name anywhere in `value`.
pub fn names_in(value: &Value, found: &mut Vec<String>) -> Result<()> {
    match value {
        Value::String(text) => found.extend(names(text)?.into_iter().map(str::to_string)),
        Value::Array(items) => {
            for item in items {
                names_in(item, found)?;
            }
        }
        Value::Object(fields) => {
            for (key, item) in fields {
                found.extend(names(key)?.into_iter().map(str::to_string));
                names_in(item, found)?;
            }
        }
        _ => {}
    }
    Ok(())
}

/// A value as the text a query language reads. A vector's numbers were 32-bit floats
/// before they became JSON, so each is written in its shortest form that reads back
/// as the same 32-bit float, and a list has no spaces.
pub fn as_text(value: &Value) -> String {
    let mut text = String::new();
    write_text(value, &mut text);
    text
}

fn write_text(value: &Value, text: &mut String) {
    match value {
        Value::String(inner) => text.push_str(inner),
        Value::Number(number) => match number.as_f64() {
            Some(float) if !number.is_i64() && !number.is_u64() => {
                let narrow = float as f32;
                if f64::from(narrow) == float {
                    let _ = write!(text, "{narrow:?}");
                } else {
                    let _ = write!(text, "{float:?}");
                }
            }
            _ => text.push_str(&number.to_string()),
        },
        Value::Array(items) => {
            text.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    text.push(',');
                }
                write_text(item, text);
            }
            text.push(']');
        }
        other => text.push_str(&other.to_string()),
    }
}

/// `text` with every placeholder written as text.
pub fn fill_text(text: &str, values: &Values) -> Result<String> {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| format!("unclosed placeholder in `{text}`"))?;
        write_text(values.get(bare(after[..end].trim()))?, &mut out);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

/// `template` with every placeholder filled, keeping each value's JSON type where the
/// placeholder is the whole string.
pub fn fill(template: &Value, values: &Values) -> Result<Value> {
    Ok(match template {
        Value::String(text) => {
            let whole = text
                .trim()
                .strip_prefix("{{")
                .and_then(|rest| rest.strip_suffix("}}"))
                .filter(|name| !name.contains("{{") && !name.contains("}}"))
                .map(str::trim);
            match whole {
                Some(name) if !name.ends_with(":text") => values.get(name)?.clone(),
                _ => Value::String(fill_text(text, values)?),
            }
        }
        Value::Array(items) => Value::Array(
            items
                .iter()
                .map(|item| fill(item, values))
                .collect::<Result<_>>()?,
        ),
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .map(|(key, item)| Ok((fill_text(key, values)?, fill(item, values)?)))
                .collect::<Result<_>>()?,
        ),
        other => other.clone(),
    })
}

/// Lays `addition` over `base`: objects merge field by field, anything else replaces.
pub fn merge(base: &mut Value, addition: Value) {
    match (base, addition) {
        (Value::Object(base), Value::Object(addition)) => {
            for (key, value) in addition {
                match base.get_mut(&key) {
                    Some(existing) => merge(existing, value),
                    None => {
                        base.insert(key, value);
                    }
                }
            }
        }
        (base, addition) => *base = addition,
    }
}

/// HTTP Basic credentials, as RFC 4648 base64 of `user:secret`.
pub fn basic(user: &str, secret: &str) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let input = format!("{user}:{secret}").into_bytes();
    let mut output = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let bits = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        output.push(TABLE[(bits >> 18) as usize & 63] as char);
        output.push(TABLE[(bits >> 12) as usize & 63] as char);
        output.push(if chunk.len() > 1 {
            TABLE[(bits >> 6) as usize & 63] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            TABLE[bits as usize & 63] as char
        } else {
            '='
        });
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn values() -> Values {
        Values::default()
            .with("collection", "lab_unit")
            .with("k", 3)
            .with("vector", json!([1.0_f32, -0.25_f32]))
    }

    #[test]
    fn a_whole_placeholder_keeps_its_type_and_an_inner_one_becomes_text() {
        let filled = fill(
            &json!({
                "limit": "{{k}}",
                "query": "{{ vector }}",
                "dim": "{{k:text}}",
                "path": "/c/{{collection}}/top-{{k}}"
            }),
            &values(),
        )
        .unwrap();
        assert_eq!(
            filled,
            json!({"limit": 3, "query": [1.0, -0.25], "dim": "3", "path": "/c/lab_unit/top-3"})
        );
    }

    #[test]
    fn a_vector_written_as_text_reads_back_as_the_same_floats() {
        let values = Values::default().with("vector", json!([1.0_f32, -0.25_f32, 0.1_f32]));
        assert_eq!(
            fill_text("v <|3|> {{vector}};", &values).unwrap(),
            "v <|3|> [1.0,-0.25,0.1];"
        );
        assert_eq!(as_text(&json!({"pending": 0})), r#"{"pending":0}"#);
    }

    #[test]
    fn a_value_the_request_does_not_have_is_an_error_not_an_empty_string() {
        let error = fill(&json!({"ef": "{{ef}}"}), &values()).unwrap_err();
        assert!(error.contains("{{ef}}"), "{error}");
        assert!(fill_text("/x/{{ef}}", &values()).is_err());
        assert!(names("/x/{{ef").is_err());
    }

    #[test]
    fn merging_adds_fields_at_any_depth_and_replaces_everything_else() {
        let mut body = json!({"params": {}, "limit": 3});
        merge(&mut body, json!({"params": {"hnsw_ef": 32}}));
        merge(&mut body, json!({"filter": {"must": [1]}, "limit": 5}));
        assert_eq!(
            body,
            json!({"params": {"hnsw_ef": 32}, "limit": 5, "filter": {"must": [1]}})
        );
    }

    #[test]
    fn every_name_in_a_body_is_found() {
        let mut found = Vec::new();
        names_in(
            &json!({"a": ["{{k}}", {"{{collection}}": "x{{ef}}y"}]}),
            &mut found,
        )
        .unwrap();
        found.sort();
        assert_eq!(found, ["collection", "ef", "k"]);
    }

    #[test]
    fn basic_credentials_are_rfc_4648_base64() {
        assert_eq!(basic("root", "root"), "cm9vdDpyb290");
        assert_eq!(basic("", "f").len(), 4);
        assert_eq!(basic("f", "o"), "Zjpv");
    }
}
