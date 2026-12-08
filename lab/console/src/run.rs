//! One measurement run as it is saved, and the directory that keeps runs so they can be
//! compared over time. A run file is never rewritten.

use crate::config::Workload;
use crate::error::{Error, Result};
use crate::host::ProcessMemory;
use crate::latency::Measurement;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Raised when a field changes meaning; a reader refuses a format it does not know.
pub const RUN_FORMAT: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Run {
    pub run_format: u32,
    pub id: String,
    /// The baseline configuration's name, or what the person called an ad-hoc run.
    pub label: String,
    pub started_at_unix_ms: u64,
    pub finished_at_unix_ms: u64,
    pub engine: EngineIdentity,
    /// The `[storage]` values the engine was installed with, when the console installed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub configuration: Option<Configuration>,
    pub workload: Workload,
    pub measurements: Vec<Measurement>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_before: Option<ProcessMemory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub memory_after: Option<ProcessMemory>,
    /// Bytes below the project's `.rrflow` directory after the run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub storage_bytes: Option<u64>,
    pub machine: Machine,
    /// What the engine itself reported while serving, such as a vector search's access path.
    #[serde(default)]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineIdentity {
    pub endpoint: String,
    pub instance: String,
    /// What the running server says it is, from its capabilities.
    pub implementation: String,
    /// The source revision the console was built from; the engine binary's own is in the label.
    pub revision: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Configuration {
    pub name: String,
    pub purpose: String,
    /// Only the keys that differ from the bundled default; empty for the default itself.
    pub storage_overrides: BTreeMap<String, String>,
    pub cold_history: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Machine {
    pub os: String,
    pub arch: String,
    pub cpus: u32,
}

impl Machine {
    pub fn this() -> Self {
        Self {
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            cpus: std::thread::available_parallelism()
                .map(|count| count.get() as u32)
                .unwrap_or(1),
        }
    }
}

impl Run {
    pub fn measurement(&self, name: &str) -> Option<&Measurement> {
        self.measurements
            .iter()
            .find(|measurement| measurement.name == name)
    }
}

/// Writes a run as `<id>.json`, refusing to replace one already there.
pub fn save(directory: &Path, run: &Run) -> Result<PathBuf> {
    std::fs::create_dir_all(directory).map_err(|error| Error::io(directory.display(), error))?;
    let path = directory.join(format!("{}.json", run.id));
    let text = serde_json::to_string_pretty(run)? + "\n";
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| std::io::Write::write_all(&mut file, text.as_bytes()))
        .map_err(|error| Error::io(path.display(), error))?;
    Ok(path)
}

/// Every run in a directory, oldest first. A file in another format is skipped and named.
pub fn list(directory: &Path) -> Result<(Vec<Run>, Vec<String>)> {
    let mut runs = Vec::new();
    let mut skipped = Vec::new();
    let Ok(entries) = std::fs::read_dir(directory) else {
        return Ok((runs, skipped));
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|extension| extension.to_str()) != Some("json") {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|error| Error::io(path.display(), error))?;
        match serde_json::from_str::<Run>(&text) {
            Ok(run) if run.run_format == RUN_FORMAT => runs.push(run),
            Ok(run) => skipped.push(format!("{}: run_format {}", path.display(), run.run_format)),
            Err(error) => skipped.push(format!("{}: {error}", path.display())),
        }
    }
    runs.sort_by(|left, right| {
        (left.started_at_unix_ms, &left.id).cmp(&(right.started_at_unix_ms, &right.id))
    });
    Ok((runs, skipped))
}

#[cfg(test)]
pub(crate) mod tests;
