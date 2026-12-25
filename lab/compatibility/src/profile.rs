//! A profile's definitions, read from its folder and checked against each other.

use crate::{Error, Result};
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod case;
mod limit;
mod lock;
#[cfg(test)]
mod tests;

pub use case::{Case, Compare, Connect, Parameter, Step, StepKind};
pub use limit::{Allowlists, Limit};
pub use lock::{Client, Lock, Reference};

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CellKind {
    /// The profile promises this behaviour; the reference's answer is the oracle.
    Required,
    /// The profile refuses this on purpose; the profile's own SQLSTATE is the oracle.
    Denied,
}

/// One clause of the profile's matrix.
#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cell {
    pub id: String,
    pub kind: CellKind,
    pub text: String,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Area {
    pub id: String,
    pub title: String,
    #[serde(rename = "cell")]
    pub cells: Vec<Cell>,
}

#[derive(Debug, Clone, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Header {
    id: String,
    title: String,
    case_prefix: String,
    /// The record that owns the profile's scope.
    contract: String,
    #[serde(rename = "area")]
    areas: Vec<Area>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct CaseFile {
    #[serde(rename = "case")]
    cases: Vec<Case>,
}

/// Everything a profile's folder defines.
#[derive(Debug, Clone)]
pub struct Profile {
    pub root: PathBuf,
    pub id: String,
    pub title: String,
    pub case_prefix: String,
    pub contract: String,
    pub areas: Vec<Area>,
    /// Cases by area, in file order.
    pub cases: BTreeMap<String, Vec<Case>>,
    pub allowlists: Allowlists,
    pub lock: Lock,
}

pub(crate) fn read_toml<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let text = std::fs::read_to_string(path).map_err(|error| Error::File {
        path: path.to_owned(),
        reason: error.to_string(),
    })?;
    toml::from_str(&text).map_err(|error| Error::Definition {
        path: path.to_owned(),
        reason: error.to_string(),
    })
}

impl Profile {
    /// Reads the folder and refuses a profile whose definitions disagree.
    pub fn load(root: &Path) -> Result<Self> {
        let header: Header = read_toml(&root.join("profile.toml"))?;
        let mut cases = BTreeMap::new();
        for area in &header.areas {
            let file: CaseFile = read_toml(&root.join("cases").join(format!("{}.toml", area.id)))?;
            cases.insert(area.id.clone(), file.cases);
        }
        let profile = Self {
            root: root.to_owned(),
            id: header.id,
            title: header.title,
            case_prefix: header.case_prefix,
            contract: header.contract,
            areas: header.areas,
            cases,
            allowlists: Allowlists::load(&root.join("allowlists"))?,
            lock: read_toml(&root.join("reference.lock.toml"))?,
        };
        let problems = profile.problems();
        if problems.is_empty() {
            Ok(profile)
        } else {
            Err(Error::Profile(problems))
        }
    }

    pub fn case_count(&self) -> usize {
        self.cases.values().map(Vec::len).sum()
    }

    /// Every way the definitions disagree with each other; empty when sound.
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();
        let mut ids = BTreeSet::new();
        for area in &self.areas {
            let prefix = format!(
                "{}-{}-",
                self.case_prefix,
                area.id.to_uppercase().replace('_', "-")
            );
            let cells: BTreeMap<&str, &Cell> = area
                .cells
                .iter()
                .map(|cell| (cell.id.as_str(), cell))
                .collect();
            if cells.len() != area.cells.len() {
                problems.push(format!("area {} names a cell twice", area.id));
            }
            let mut covered = BTreeSet::new();
            for case in self
                .cases
                .get(&area.id)
                .map(Vec::as_slice)
                .unwrap_or_default()
            {
                let number = case.id.strip_prefix(&prefix);
                if !number.is_some_and(|n| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit())) {
                    problems.push(format!("case {} is not named {prefix}NNN", case.id));
                }
                if !ids.insert(case.id.clone()) {
                    problems.push(format!("case {} is defined twice", case.id));
                }
                match cells.get(case.cell.as_str()) {
                    None => problems.push(format!(
                        "case {} covers the cell {:?}, which area {} does not have",
                        case.id, case.cell, area.id
                    )),
                    Some(cell) => {
                        covered.insert(cell.id.as_str());
                        problems.extend(case.problems(cell.kind));
                    }
                }
            }
            for cell in &area.cells {
                if !covered.contains(cell.id.as_str()) {
                    problems.push(format!("cell {}/{} has no case", area.id, cell.id));
                }
            }
        }
        problems.extend(self.allowlists.problems(&self.case_prefix, &mut ids));
        problems.extend(self.lock.problems());
        problems
    }
}
