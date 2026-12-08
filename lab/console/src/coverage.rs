//! Coverage per component, read from the one coverage record so the panel cannot drift
//! from it. `scripts/ci/check_capability_coverage.py` keeps the record honest; this only
//! counts and lists what it says.

use crate::error::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// The record's format version this reader follows (capability-coverage.md).
pub const CONTRACT_VERSION: u64 = 1;

pub const STATUSES: [&str; 4] = ["built", "partial", "missing", "rejected"];

#[derive(Debug, Clone, Deserialize)]
pub struct CoverageRecord {
    pub contract_version: u64,
    pub measured_at: MeasuredAt,
    #[serde(default)]
    pub increments: Vec<Increment>,
    pub sections: Vec<Section>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeasuredAt {
    pub revision: String,
    pub date: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Increment {
    pub id: String,
    pub title: String,
    pub state: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Section {
    pub id: String,
    pub component: String,
    #[serde(rename = "crate")]
    pub crate_path: Option<String>,
    pub reference: Option<Reference>,
    #[serde(default)]
    pub capabilities: Vec<Capability>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Reference {
    pub product: String,
    pub version: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Capability {
    pub id: String,
    pub group: String,
    pub capability: String,
    pub reference_term: String,
    pub status: String,
    #[serde(default)]
    pub rrflow_form: String,
    #[serde(default)]
    pub closes_in: Option<String>,
}

/// What one component's panel shows: its counts, by status and by group.
#[derive(Debug, Clone, Serialize)]
pub struct SectionSummary {
    pub id: String,
    pub component: String,
    pub measured_against: Option<String>,
    pub total: usize,
    pub by_status: BTreeMap<String, usize>,
    /// group -> status -> count
    pub by_group: BTreeMap<String, BTreeMap<String, usize>>,
}

impl SectionSummary {
    /// Built rows over every row RRFlow means to have, so rejected rows do not count against it.
    pub fn built_share(&self) -> Option<f64> {
        let rejected = self.by_status.get("rejected").copied().unwrap_or(0);
        let wanted = self.total.checked_sub(rejected)?;
        (wanted > 0).then(|| self.count("built") as f64 / wanted as f64)
    }

    pub fn count(&self, status: &str) -> usize {
        self.by_status.get(status).copied().unwrap_or(0)
    }
}

pub fn read(path: &Path) -> Result<CoverageRecord> {
    let bytes = std::fs::read(path).map_err(|error| Error::io(path.display(), error))?;
    let record: CoverageRecord = serde_json::from_slice(&bytes)
        .map_err(|error| Error::Usage(format!("{}: {error}", path.display())))?;
    if record.contract_version != CONTRACT_VERSION {
        return Err(Error::Usage(format!(
            "{}: contract_version {} but this console reads {CONTRACT_VERSION}",
            path.display(),
            record.contract_version
        )));
    }
    for section in &record.sections {
        for row in &section.capabilities {
            if !STATUSES.contains(&row.status.as_str()) {
                return Err(Error::Usage(format!(
                    "{}: {} has unknown status {}",
                    section.id, row.id, row.status
                )));
            }
        }
    }
    Ok(record)
}

pub fn summarize(record: &CoverageRecord) -> Vec<SectionSummary> {
    record
        .sections
        .iter()
        .map(|section| {
            let mut by_status: BTreeMap<String, usize> = STATUSES
                .iter()
                .map(|status| (status.to_string(), 0))
                .collect();
            let mut by_group: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
            for row in &section.capabilities {
                *by_status.entry(row.status.clone()).or_default() += 1;
                *by_group
                    .entry(row.group.clone())
                    .or_default()
                    .entry(row.status.clone())
                    .or_default() += 1;
            }
            SectionSummary {
                id: section.id.clone(),
                component: section.component.clone(),
                measured_against: section
                    .reference
                    .as_ref()
                    .map(|reference| format!("{} {}", reference.product, reference.version)),
                total: section.capabilities.len(),
                by_status,
                by_group,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
