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
pub const INDEXES: &[&str] = &["exact", "hnsw", "turbo_quant", "ivf_rq"];
const METHODS: &[&str] = &["GET", "POST", "PUT", "PATCH", "DELETE"];

/// When a request, or a part of one, applies.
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

/// A part of a JSON body that is laid over it when every condition holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fragment {
    pub when: Vec<Condition>,
    pub body: Value,
}

/// One choice for a named piece of text. The first choice whose conditions all hold
/// is used; when none does, the piece is empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Part {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
    pub text: String,
}

/// One HTTP request. It carries a JSON `body`, a plain `text` body, or neither.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Call {
    pub method: String,
    pub path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// The reply is plain text, not JSON. It is then read whole, as `{{reply}}`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub text_reply: bool,
    /// The request is sent only when every condition holds.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub merge: Vec<Fragment>,
    /// Statuses outside 2xx that mean "nothing to answer", such as 404 when deleting
    /// a collection that is not there.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub accept: Vec<u16>,
    /// When given, the reply must be an object with no field outside this list, so a
    /// system cannot answer with something the definition does not describe.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reply_fields: Vec<String>,
}

/// One thing a reply must say. Exactly one of `equals` and `equals_pointer` is given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub pointer: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equals: Option<Value>,
    /// The value must equal the one at this other pointer in the same reply.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub equals_pointer: Option<String>,
}

/// What every JSON reply must say to count as a success, for systems that answer
/// HTTP 200 when a request failed.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Success {
    /// Checked against the reply.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub all: Vec<Check>,
    /// The reply is a list, and every item must pass these.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub each: Vec<Check>,
}

/// A request whose reply is put into words. `text` reads the reply with pointers
/// written as placeholders, such as `{{/result/points_count}} points`; `{{reply}}` is
/// a plain-text reply whole. Without `call`, `text` is said as written.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Report {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub when: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub call: Option<Call>,
    /// The reply must pass these, or the report is an error.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub expect: Vec<Check>,
    pub text: String,
}

/// How points are loaded. `point` is filled once for each point and the request
/// places the list with `{{points}}`. With `join`, each point is text and the list is
/// that text joined. The request may also use `{{ids}}`, `{{vectors}}` and
/// `{{point_categories}}`, the same points as three lists.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Ingest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<String>,
    /// A batch is sent as several requests so that the points of each stay under this.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_points_bytes: Option<u64>,
    pub call: Call,
}

/// The request is repeated until every `all` check holds for `quiet_observations`
/// replies in a row. A reply that passes every `fail` check ends the run at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Wait {
    pub call: Call,
    pub all: Vec<Check>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fail: Vec<Check>,
    pub quiet_observations: u32,
}

/// One step of making loaded points searchable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum ReadyStep {
    Call(Call),
    Wait(Wait),
}

/// A search and where its reply lists the points it found, nearest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Search {
    pub call: Call,
    /// Pointer to the list of results.
    pub items: String,
    /// Pointer, inside one result, to the point's id. Empty when a result is the id.
    pub id: String,
    /// The id is the text after the last of these, as in `table:4`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id_after: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Connector {
    /// Sent with every request. A value may use `{{principal}}`, `{{secret}}` and
    /// `{{instance}}`, which come from the environment variables the binding names,
    /// and `{{basic}}`, the first two as HTTP Basic credentials.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub headers: BTreeMap<String, String>,
    /// The system's own words for the lab's: for `metric` or `index`, what to write
    /// in place of each of the lab's names. A name left out is one the system does
    /// not have, and a run that needs it is refused.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, BTreeMap<String, String>>,
    /// Text to replace in a collection's name, for systems that refuse some characters.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub collection_replace: BTreeMap<String, String>,
    /// The lab indexes this system can build.
    pub indexes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub success: Option<Success>,
    /// Named pieces of text a request uses as `{{part.name}}`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub parts: BTreeMap<String, Vec<Part>>,
    pub version: Report,
    pub prepare: Vec<Call>,
    pub ingest: Ingest,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ready: Vec<ReadyStep>,
    pub search: Search,
    /// What the system itself says served the searches: the first that applies.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub evidence: Vec<Report>,
    pub teardown: Vec<Call>,
}

/// The values every request has, those a prepared collection adds, and those only a
/// search has.
const ALWAYS: &[&str] = &["principal", "secret", "instance", "basic"];
const COLLECTION: &[&str] = &[
    "collection",
    "dimensions",
    "metric",
    "categories",
    "index",
    "index_spec",
    "m",
    "ef_construction",
    "partitions",
];
const POINT: &[&str] = &["id", "vector", "category"];
const BATCH: &[&str] = &["points", "ids", "vectors", "point_categories"];
const SEARCH: &[&str] = &[
    "k",
    "vector",
    "category",
    "setting",
    "ef",
    "exact_rerank",
    "nprobes",
];

fn allowed(groups: &[&[&'static str]]) -> Vec<&'static str> {
    groups
        .iter()
        .flat_map(|group| group.iter().copied())
        .collect()
}

struct Checker<'a> {
    id: &'a str,
    parts: &'a BTreeMap<String, Vec<Part>>,
}

impl Checker<'_> {
    fn names(&self, what: &str, found: &[String], allowed: &[&str]) -> Result<()> {
        let id = self.id;
        for name in found {
            let name = template::bare(name);
            let known = match name.strip_prefix("part.") {
                Some(part) => self.parts.contains_key(part),
                None => allowed.contains(&name),
            };
            require(
                known,
                &format!(
                    "{id} connector {what} uses {{{{{name}}}}}, which is not a value it can have"
                ),
            )?;
        }
        Ok(())
    }

    fn pointer(&self, what: &str, pointer: &str) -> Result<()> {
        require(
            pointer.is_empty() || pointer.starts_with('/'),
            &format!(
                "{} connector {what} pointer `{pointer}` must be empty or start with /",
                self.id
            ),
        )
    }

    fn checks(&self, what: &str, checks: &[Check]) -> Result<()> {
        for check in checks {
            self.pointer(what, &check.pointer)?;
            require(
                check.equals.is_some() != check.equals_pointer.is_some(),
                &format!(
                    "{} connector {what} check needs exactly one of equals and equals_pointer",
                    self.id
                ),
            )?;
            if let Some(other) = &check.equals_pointer {
                self.pointer(what, other)?;
            }
        }
        Ok(())
    }

    fn conditions(&self, what: &str, conditions: &[Condition], allowed: &[&str]) -> Result<()> {
        let id = self.id;
        for condition in conditions {
            match condition {
                Condition::Index(name) | Condition::IndexNot(name) => require(
                    INDEXES.contains(&name.as_str()),
                    &format!("{id} connector {what} names an index `{name}` the lab does not have"),
                )?,
                Condition::Present(name) | Condition::Absent(name) => require(
                    allowed.contains(&name.as_str()),
                    &format!(
                        "{id} connector {what} tests `{name}`, which is not a value it can have"
                    ),
                )?,
            }
        }
        Ok(())
    }

    fn call(&self, what: &str, call: &Call, allowed: &[&str]) -> Result<()> {
        let id = self.id;
        require(
            METHODS.contains(&call.method.as_str()),
            &format!(
                "{id} connector {what} method `{}` is not one of {METHODS:?}",
                call.method
            ),
        )?;
        require(
            call.path.starts_with('/') && call.path.len() <= 1024,
            &format!("{id} connector {what} path must start with / and be at most 1024 bytes"),
        )?;
        require(
            call.body.is_none() || call.text.is_none(),
            &format!("{id} connector {what} has both a JSON body and a text body"),
        )?;
        let mut found: Vec<String> = template::names(&call.path)?
            .into_iter()
            .map(str::to_string)
            .collect();
        if let Some(body) = &call.body {
            template::names_in(body, &mut found)?;
        }
        if let Some(text) = &call.text {
            found.extend(template::names(text)?.into_iter().map(str::to_string));
        }
        self.conditions(what, &call.when, allowed)?;
        for fragment in &call.merge {
            require(
                call.body.is_some(),
                &format!("{id} connector {what} merges into a JSON body it does not have"),
            )?;
            template::names_in(&fragment.body, &mut found)?;
            self.conditions(what, &fragment.when, allowed)?;
        }
        self.names(what, &found, allowed)
    }

    fn report(&self, what: &str, report: &Report, allowed: &[&str]) -> Result<()> {
        self.conditions(what, &report.when, allowed)?;
        self.checks(what, &report.expect)?;
        if let Some(call) = &report.call {
            self.call(what, call, allowed)?;
        }
        for name in template::names(&report.text)? {
            require(
                report.call.is_some() && (name == "reply" || name.starts_with('/')),
                &format!(
                    "{} connector {what} text reads `{name}`, which is not a pointer into a reply",
                    self.id
                ),
            )?;
        }
        Ok(())
    }
}

impl Connector {
    /// Checks the definition before any request is sent: methods, paths, pointers, and
    /// that every placeholder is a value its request can have.
    pub fn validate(&self, id: &str) -> Result<()> {
        let checker = Checker {
            id,
            parts: &self.parts,
        };
        let always = allowed(&[ALWAYS]);
        let collection = allowed(&[ALWAYS, COLLECTION]);
        let everything = allowed(&[ALWAYS, COLLECTION, POINT, BATCH, SEARCH]);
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
            require(
                found.iter().all(|name| always.contains(&name.as_str())),
                &format!("{id} connector header {name} uses a value a header cannot have"),
            )?;
        }
        for table in self.names.keys() {
            require(
                ["metric", "index"].contains(&table.as_str()),
                &format!("{id} connector renames `{table}`; only metric and index have names"),
            )?;
        }
        require(
            !self.indexes.is_empty()
                && self
                    .indexes
                    .iter()
                    .all(|index| INDEXES.contains(&index.as_str())),
            &format!("{id} connector must list the indexes it builds, from {INDEXES:?}"),
        )?;
        if let Some(success) = &self.success {
            checker.checks("success", &success.all)?;
            checker.checks("success", &success.each)?;
        }
        for (name, choices) in &self.parts {
            require(
                !name.is_empty()
                    && name
                        .bytes()
                        .all(|byte| byte.is_ascii_lowercase() || byte == b'_'),
                &format!("{id} connector part name `{name}` is invalid"),
            )?;
            for choice in choices {
                checker.conditions("part", &choice.when, &everything)?;
                let found: Vec<String> = template::names(&choice.text)?
                    .into_iter()
                    .map(str::to_string)
                    .collect();
                require(
                    found.iter().all(|name| !name.starts_with("part.")),
                    &format!("{id} connector part `{name}` uses another part"),
                )?;
                checker.names("part", &found, &everything)?;
            }
        }
        checker.report("version", &self.version, &always)?;
        require(
            !self.prepare.is_empty() && self.prepare.len() <= MAX_CALLS,
            &format!("{id} connector needs 1 to {MAX_CALLS} prepare requests"),
        )?;
        for call in &self.prepare {
            checker.call("prepare", call, &collection)?;
        }
        let mut in_point = Vec::new();
        if let Some(point) = &self.ingest.point {
            template::names_in(point, &mut in_point)?;
        }
        checker.names(
            "ingest point",
            &in_point,
            &allowed(&[ALWAYS, COLLECTION, POINT]),
        )?;
        require(
            self.ingest.join.is_none() || matches!(self.ingest.point, Some(Value::String(_))),
            &format!("{id} connector ingest joins points, so each point must be text"),
        )?;
        require(
            self.ingest
                .max_points_bytes
                .is_none_or(|bytes| bytes >= 1024),
            &format!("{id} connector ingest must allow at least 1024 bytes of points"),
        )?;
        checker.call(
            "ingest",
            &self.ingest.call,
            &allowed(&[ALWAYS, COLLECTION, BATCH]),
        )?;
        require(
            self.ready.len() <= MAX_CALLS,
            &format!("{id} connector has more than {MAX_CALLS} ready steps"),
        )?;
        for step in &self.ready {
            match step {
                ReadyStep::Call(call) => checker.call("ready", call, &collection)?,
                ReadyStep::Wait(wait) => {
                    checker.call("ready", &wait.call, &collection)?;
                    checker.checks("ready", &wait.all)?;
                    checker.checks("ready", &wait.fail)?;
                    require(
                        !wait.all.is_empty()
                            && (1..=MAX_QUIET_OBSERVATIONS).contains(&wait.quiet_observations),
                        &format!(
                            "{id} connector ready wait needs a check and 1 to {MAX_QUIET_OBSERVATIONS} quiet observations"
                        ),
                    )?;
                }
            }
        }
        checker.call(
            "search",
            &self.search.call,
            &allowed(&[ALWAYS, COLLECTION, SEARCH]),
        )?;
        checker.pointer("search items", &self.search.items)?;
        checker.pointer("search id", &self.search.id)?;
        for report in &self.evidence {
            checker.report("evidence", report, &collection)?;
        }
        require(
            self.teardown.len() <= MAX_CALLS,
            &format!("{id} connector has more than {MAX_CALLS} teardown requests"),
        )?;
        for call in &self.teardown {
            checker.call("teardown", call, &collection)?;
        }
        Ok(())
    }
}
