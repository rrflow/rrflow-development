//! The profile's allowlists and its frozen resource limits.

use super::read_toml;
use crate::Result;
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;

/// One name the profile admits, and why it is on the list.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub name: String,
    pub why: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entries {
    #[serde(rename = "entry")]
    entries: Vec<Entry>,
}

/// A resource the listener bounds: its default, the most an operator may set,
/// and the three cases that prove the bound.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limit {
    pub id: String,
    pub text: String,
    pub unit: String,
    pub default: u64,
    pub hard_cap: u64,
    pub below: String,
    pub at: String,
    pub over: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    #[serde(rename = "limit")]
    limits: Vec<Limit>,
}

#[derive(Debug, Clone)]
pub struct Allowlists {
    pub parameters: Vec<Entry>,
    pub functions: Vec<Entry>,
    pub types: Vec<Entry>,
    pub limits: Vec<Limit>,
}

impl Allowlists {
    pub(super) fn load(folder: &Path) -> Result<Self> {
        let entries = |name: &str| -> Result<Vec<Entry>> {
            Ok(read_toml::<Entries>(&folder.join(name))?.entries)
        };
        Ok(Self {
            parameters: entries("parameters.toml")?,
            functions: entries("functions.toml")?,
            types: entries("types.toml")?,
            limits: read_toml::<Limits>(&folder.join("limits.toml"))?.limits,
        })
    }

    pub(super) fn problems(&self, case_prefix: &str, ids: &mut BTreeSet<String>) -> Vec<String> {
        let mut problems = Vec::new();
        for (list, entries) in [
            ("parameters", &self.parameters),
            ("functions", &self.functions),
            ("types", &self.types),
        ] {
            let names: BTreeSet<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
            if names.len() != entries.len() {
                problems.push(format!("the {list} allowlist names an entry twice"));
            }
            if entries.is_empty() {
                problems.push(format!("the {list} allowlist is empty"));
            }
        }
        let prefix = format!("{case_prefix}-LIMIT-");
        for limit in &self.limits {
            if limit.default == 0 || limit.default > limit.hard_cap {
                problems.push(format!(
                    "limit {} has default {} and hard cap {}",
                    limit.id, limit.default, limit.hard_cap
                ));
            }
            for id in [&limit.below, &limit.at, &limit.over] {
                if !id.starts_with(&prefix) {
                    problems.push(format!(
                        "limit {} names the case {id}, not {prefix}NNN",
                        limit.id
                    ));
                }
                if !ids.insert(id.clone()) {
                    problems.push(format!("case {id} is defined twice"));
                }
            }
        }
        problems
    }
}
