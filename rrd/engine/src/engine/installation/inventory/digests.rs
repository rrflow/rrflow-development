//! What each file of a served project held, remembered by what it is on disk.
//!
//! Every step over a project first asks whether the project is still the one
//! its plan was made for, which reads every file. Remembering a file's digest
//! beside its observation (object, size, modification and change times) lets
//! the next question read only what changed. It lives with the process; a
//! restart reads everything once.

use super::*;
use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::SystemTime;

/// A file touched this shortly before it was read may be rewritten within one
/// tick of its file system's clock and look unchanged. Two seconds is the
/// coarsest of the supported ones.
const TIMESTAMP_RESOLUTION: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub(in crate::engine) struct SourceDigests(Mutex<HashMap<String, (SourceObservation, String)>>);

impl SourceDigests {
    /// The digest of `path` if it is still exactly the file it was.
    pub(super) fn get(&self, path: &str, observation: &SourceObservation) -> Option<String> {
        let known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        known
            .get(path)
            .filter(|(seen, _)| seen == observation)
            .map(|(_, digest)| digest.clone())
    }

    /// Remembers what `path` held when a read that began at `read_at` ended
    /// with the file still as observed.
    pub(super) fn remember(
        &self,
        path: &str,
        observation: &SourceObservation,
        digest: &str,
        read_at: SystemTime,
    ) {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if observation.predates(read_at, TIMESTAMP_RESOLUTION) {
            known.insert(path.to_owned(), (observation.clone(), digest.to_owned()));
        } else {
            known.remove(path);
        }
    }

    /// Forgets the files a whole scan no longer met.
    pub(super) fn retain(&self, met: &std::collections::HashSet<String>) {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|path, _| met.contains(path));
    }
}

/// A served project is edited while it is read. A scan that met that says so
/// as a change of the project, which is asked about again, and not as a
/// project that is not the installed one.
pub(super) fn changed_under_scan(error: ServiceError) -> ServiceError {
    match error {
        ServiceError::ProjectBindingMismatch => ServiceError::AttunementSourceChanged,
        other => other,
    }
}

/// The project's precondition digest, reading only what `digests` does not
/// know.
pub(in crate::engine) fn served_project_sha256(
    project: &AnchoredPath,
    profile: &DefaultInstallProfile,
    digests: &SourceDigests,
) -> Result<String> {
    scan_project(project, profile, None, None, Some(digests), &|| Ok(()))
        .map(|(digest, _)| digest)
        .map_err(changed_under_scan)
}
