//! Where the checkout is, and which runs the panels show, wherever the console is started.

use crate::config::{COVERAGE_FILE, DEFAULT_RUNS_DIR, EVIDENCE_RUNS_DIR};
use crate::error::{Error, Result};
use crate::run;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The checkout the console reads: `start` or the nearest folder above it that holds the
/// coverage record, then the checkout the console was built from.
pub fn root(start: &Path) -> Result<PathBuf> {
    let built_from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    find(start).or_else(|| find(&built_from)).ok_or_else(|| {
        Error::Usage(format!(
            "no RRFlow checkout found from {} or from {}: start the console inside the \
                 checkout or pass --repository DIR",
            start.display(),
            built_from.display()
        ))
    })
}

fn find(start: &Path) -> Option<PathBuf> {
    let start = start.canonicalize().ok()?;
    start
        .ancestors()
        .find(|folder| folder.join(COVERAGE_FILE).is_file())
        .map(Path::to_path_buf)
}

/// Where new runs are saved: the folder asked for, else this machine's own runs folder.
/// Never the committed evidence.
pub fn runs_to_save(repository: &Path, asked: Option<&str>) -> PathBuf {
    asked.map_or_else(|| repository.join(DEFAULT_RUNS_DIR), PathBuf::from)
}

/// Which runs the panels show: the folder asked for, else this machine's own runs, else,
/// while this machine has none, the baseline runs committed as evidence.
pub fn runs_to_show(repository: &Path, asked: Option<&str>) -> Result<PathBuf> {
    let local = runs_to_save(repository, asked);
    if asked.is_some() || !run::list(&local)?.0.is_empty() {
        return Ok(local);
    }
    let evidence = repository.join(EVIDENCE_RUNS_DIR);
    if !run::list(&evidence)?.0.is_empty() {
        return Ok(evidence);
    }
    Ok(local)
}
