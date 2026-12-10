//! How the lab talks to a system it has no source for: the requests are data.
//!
//! A connector is part of a system's definition file. It names each HTTP request the
//! lab sends (to learn the version, prepare a collection, load points, wait until the
//! index is built, search, and clean up) and where the answer is in each reply. A
//! system that comes out tomorrow joins the lab with a definition file and no change
//! to this crate.
pub mod template;

use rrflow_lab_core::{require, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

pub const MAX_CALLS: usize = 16;
pub const MAX_QUIET_OBSERVATIONS: u32 = 64;
const METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE"];

/// When a request, or a part of its body, applies.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Condition {
    /// The binding's index is this one: `exact`, `hnsw`, `turbo_quant` or `ivf_rq`.
    Index(String),
    IndexNot(String),
    /// The request has a value for this name, such as `category` on a filtered search.
    Present(String),
    Absent(String),
}

/// A part of a body that is laid over it when every condition holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    pub when: Vec<Condition>,
    pub body: Value,
}

/// One HTTP request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub method: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
    /// The request is sent only when every condition holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merge: Vec<Fragment>,
    /// Statuses outside 2xx that are also a success, such as 404 when deleting a
    /// collection that is not there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accept: Vec<u16>,
}

/// A request whose reply holds one value, read by JSON pointer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Read {
    pub call: Call,
    pub pointer: String,
}

/// How points are loaded: `point` is filled once for each point, and the request's
/// body places the list with `{{points}}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ingest {
    pub point: Value,
    pub call: Call,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub pointer: String,
    pub equals: Value,
}

/// How the lab knows the index is built: the request is repeated until every check
/// holds for `quiet_observations` replies in a row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ready {
    pub call: Call,
    pub all: Vec<Check>,
    pub quiet_observations: u32,
}

/// A search and where its reply lists the points it found, nearest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub call: Call,
    /// Pointer to the list of results.
    pub items: String,
    /// Pointer, inside one result, to the point's id.
    pub id: String,
}

/// What the system itself says served the searches. `text` reads the reply with
/// pointers written as placeholders, such as `{{/result/points_count}} points`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub call: Call,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Connector {
    /// Sent with every request. A value may use `{{principal}}`, `{{secret}}` and
    /// `{{instance}}`, which come from the environment variables the binding names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// The system's own words for the lab's: for `metric` or `index`, what to write
    /// in place of each of the lab's names.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, BTreeMap<String, String>>,
    pub version: Read,
    pub prepare: Vec<Call>,
    pub ingest: Ingest,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready: Option<Ready>,
    pub search: Search,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<Evidence>,
    pub teardown: Vec<Call>,
}

fn check_names(what: &str, found: &[String], allowed: &[&str]) -> Result<()> {
    for name in found {
        require(
            allowed.contains(&name.as_str()),
            &format!("{what} uses {{{{{name}}}}}, which is not a value it can have"),
        )?;
    }
    Ok(())
}

fn check_pointer(what: &str, pointer: &str) -> Result<()> {
    require(
        pointer.is_empty() || pointer.starts_with('/'),
        &format!("{what} pointer `{pointer}` must be empty or start with /"),
    )
}

impl Condition {
    fn validate(&self, what: &str, allowed: &[&str]) -> Result<()> {
        match self {
            Self::Index(name) | Self::IndexNot(name) => require(
                ["exact", "hnsw", "turbo_quant", "ivf_rq"].contains(&name.as_str()),
                &format!("{what} names an index `{name}` the lab does not have"),
            ),
            Self::Present(name) | Self::Absent(name) => require(
                allowed.contains(&name.as_str()),
                &format!("{what} tests `{name}`, which is not a value it can have"),
            ),
        }
    }
}

impl Call {
    fn validate(&self, what: &str, allowed: &[&str]) -> Result<()> {
        require(
            METHODS.contains(&self.method.as_str()),
            &format!("{what} method `{}` is not one of {METHODS:?}", self.method),
        )?;
        require(
            self.path.starts_with('/') && self.path.len() <= 1024,
            &format!("{what} path must start with / and be at most 1024 bytes"),
        )?;
        let mut found: Vec<String> = template::names(&self.path)?
            .into_iter()
            .map(str::to_string)
            .collect();
        if let Some(body) = &self.body {
            template::names_in(body, &mut found)?;
        }
        for condition in &self.when {
            condition.validate(what, allowed)?;
        }
        for fragment in &self.merge {
            require(
                self.body.is_some(),
                &format!("{what} merges into a body it does not have"),
            )?;
            template::names_in(&fragment.body, &mut found)?;
            for condition in &fragment.when {
                condition.validate(what, allowed)?;
            }
        }
        check_names(what, &found, allowed)
    }
}

/// The values every request has, those only a prepared collection adds, and those
/// only a search adds.
const ALWAYS: &[&str] = &["principal", "secret", "instance"];
const COLLECTION: &[&str] = &[
    "collection",
    "dimensions",
    "metric",
    "categories",
    "index",
    "m",
    "ef_construction",
    "partitions",
];
const SEARCH: &[&str] = &["k", "vector", "category", "ef", "exact_rerank", "nprobes"];

fn allowed(groups: &[&[&'static str]]) -> Vec<&'static str> {
    groups
        .iter()
        .flat_map(|group| group.iter().copied())
        .collect()
}

impl Connector {
    /// Checks the definition before any request is sent: methods, paths, pointers, and
    /// that every placeholder is a value its request can have.
    pub fn validate(&self, id: &str) -> Result<()> {
        let always = allowed(&[ALWAYS]);
        let collection = allowed(&[ALWAYS, COLLECTION]);
        let search = allowed(&[ALWAYS, COLLECTION, SEARCH]);
        for (name, value) in &self.headers {
            require(
                !name.is_empty()
                    && name
                        .bytes()
                        .all(|byte| byte.is_ascii_graphic() && byte != b':'),
                &format!("{id} connector header name `{name}` is invalid"),
            )?;
            let found: Vec<String> = template::names(value)?
                .into_iter()
                .map(str::to_string)
                .collect();
            check_names(&format!("{id} connector header {name}"), &found, &always)?;
        }
        for table in self.names.keys() {
            require(
                ["metric", "index"].contains(&table.as_str()),
                &format!("{id} connector renames `{table}`; only metric and index have names"),
            )?;
        }
        self.version
            .call
            .validate(&format!("{id} connector version"), &always)?;
        check_pointer(&format!("{id} connector version"), &self.version.pointer)?;
        require(
            !self.prepare.is_empty() && self.prepare.len() <= MAX_CALLS,
            &format!("{id} connector needs 1 to {MAX_CALLS} prepare requests"),
        )?;
        for call in &self.prepare {
            call.validate(&format!("{id} connector prepare"), &collection)?;
        }
        let mut in_point = Vec::new();
        template::names_in(&self.ingest.point, &mut in_point)?;
        check_names(
            &format!("{id} connector ingest point"),
            &in_point,
            &allowed(&[ALWAYS, COLLECTION, &["id", "vector", "category"]]),
        )?;
        self.ingest.call.validate(
            &format!("{id} connector ingest"),
            &allowed(&[ALWAYS, COLLECTION, &["points"]]),
        )?;
        if let Some(ready) = &self.ready {
            ready
                .call
                .validate(&format!("{id} connector ready"), &collection)?;
            require(
                !ready.all.is_empty()
                    && (1..=MAX_QUIET_OBSERVATIONS).contains(&ready.quiet_observations),
                &format!(
                    "{id} connector ready needs a check and 1 to {MAX_QUIET_OBSERVATIONS} quiet observations"
                ),
            )?;
            for check in &ready.all {
                check_pointer(&format!("{id} connector ready"), &check.pointer)?;
            }
        }
        self.search
            .call
            .validate(&format!("{id} connector search"), &search)?;
        check_pointer(&format!("{id} connector search items"), &self.search.items)?;
        check_pointer(&format!("{id} connector search id"), &self.search.id)?;
        if let Some(evidence) = &self.evidence {
            evidence
                .call
                .validate(&format!("{id} connector evidence"), &collection)?;
            for pointer in template::names(&evidence.text)? {
                require(
                    pointer.starts_with('/'),
                    &format!(
                        "{id} connector evidence text reads `{pointer}`, which is not a pointer"
                    ),
                )?;
            }
        }
        require(
            self.teardown.len() <= MAX_CALLS,
            &format!("{id} connector has more than {MAX_CALLS} teardown requests"),
        )?;
        for call in &self.teardown {
            call.validate(&format!("{id} connector teardown"), &collection)?;
        }
        Ok(())
    }
}
