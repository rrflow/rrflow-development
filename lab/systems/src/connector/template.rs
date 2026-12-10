//! Filling a connector's request text and bodies with a run's values.
//!
//! A placeholder is `{{name}}`. A JSON string that is exactly one placeholder becomes
//! the value itself, so a number stays a number and a vector stays an array. Inside
//! longer text the value is written as text. A name the run has no value for is an
//! error, never an empty string.
use rrflow_lab_core::Result;
use serde_json::Value;
use std::collections::BTreeMap;

/// Every name a connector may use, so a definition with a misspelt one fails when it
/// is read and not in the middle of a run.
pub const VARIABLES: &[&str] = &[
    "collection",
    "dimensions",
    "metric",
    "categories",
    "index",
    "m",
    "ef_construction",
    "partitions",
    "k",
    "vector",
    "category",
    "ef",
    "exact_rerank",
    "nprobes",
    "points",
    "id",
    "principal",
    "secret",
    "instance",
];

/// The values one request is filled from.
#[derive(Debug, Default, Clone)]
pub struct Values(BTreeMap<&'static str, Value>);

impl Values {
    pub fn set(&mut self, name: &'static str, value: impl Into<Value>) {
        debug_assert!(
            VARIABLES.contains(&name),
            "{name} is not a connector variable"
        );
        self.0.insert(name, value.into());
    }

    pub fn with(mut self, name: &'static str, value: impl Into<Value>) -> Self {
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

/// The placeholder names in `text`, in order.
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

fn as_text(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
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
        out.push_str(&as_text(values.get(after[..end].trim())?));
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
            let trimmed = text.trim();
            let whole = trimmed
                .strip_prefix("{{")
                .and_then(|rest| rest.strip_suffix("}}"))
                .filter(|name| !name.contains("{{") && !name.contains("}}"));
            match whole {
                Some(name) => values.get(name.trim())?.clone(),
                None => Value::String(fill_text(text, values)?),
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn values() -> Values {
        Values::default()
            .with("collection", "lab_unit")
            .with("k", 3)
            .with("vector", json!([1.0, 0.0]))
    }

    #[test]
    fn a_whole_placeholder_keeps_its_type_and_an_inner_one_becomes_text() {
        let filled = fill(
            &json!({"limit": "{{k}}", "query": "{{ vector }}", "path": "/c/{{collection}}/top-{{k}}"}),
            &values(),
        )
        .unwrap();
        assert_eq!(
            filled,
            json!({"limit": 3, "query": [1.0, 0.0], "path": "/c/lab_unit/top-3"})
        );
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
}
