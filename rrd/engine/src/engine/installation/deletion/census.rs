//! What is in an engram's folders, and whose it is.

use super::*;
use crate::engine::engram_layout::{
    BACKUPS_DIRECTORY_NAME, CREDENTIAL_DIRECTORY, RESTORES_DIRECTORY_NAME, STORAGE_ROOTS_DIRECTORY,
};
use crate::engine::project_map::{has_owner_notes, PROJECT_MAP_PENDING, PROJECT_MAP_RELATIVE_PATH};
use crate::engine::serving::SERVING_STATE_FILES;
use rrflow_kv::filesystem::SourceKind;

const BOOTSTRAP: &str = ".rrflow/bootstrap.md";
const MAX_FILES: u64 = 4_000_000;
const MAX_DEPTH: usize = 32;
/// How many paths RRFlow does not know are named before the rest are counted.
const MAX_STRANGERS: usize = 64;

pub(super) struct Census {
    pub contents_sha256: String,
    pub deleted: Vec<DeletedPath>,
    pub kept: Vec<KeptPath>,
    pub keeps_directory: bool,
}

struct Count {
    contents: IncrementalSha256,
    files: u64,
    bytes: u64,
}

impl Count {
    /// Counts a file, or a directory with everything in it. A link, or
    /// anything else RRFlow never writes, is an error: it is not followed.
    fn add(&mut self, path: &AnchoredPath, relative: &str, depth: usize) -> Result<()> {
        let observed = path.source_observation().map_err(storage_error)?;
        match observed.kind() {
            SourceKind::Directory if depth < MAX_DEPTH => {
                for entry in path.read_dir().map_err(storage_error)? {
                    let name = name_of(&entry)?;
                    self.add(&entry, &format!("{relative}/{name}"), depth + 1)?;
                }
            }
            SourceKind::File if self.files < MAX_FILES => {
                self.files += 1;
                self.bytes += observed.bytes();
                let revision = observed.revision_sha256().map_err(storage_error)?;
                self.contents
                    .update(format!("{relative}\0{revision}\n").as_bytes());
            }
            _ => {
                return Err(ServiceError::Contract(format!(
                    "{relative} is not something RRFlow wrote; move it away first"
                )))
            }
        }
        Ok(())
    }
}

fn name_of(entry: &AnchoredPath) -> Result<String> {
    entry
        .diagnostic_path()
        .file_name()
        .and_then(|name| name.to_str())
        .map(str::to_owned)
        .ok_or_else(|| ServiceError::Contract("a file name is not valid Unicode".into()))
}

struct Taking<'a> {
    project: &'a EngramFilesystem,
    contents: IncrementalSha256,
    deleted: Vec<DeletedPath>,
    kept: Vec<KeptPath>,
}

impl Taking<'_> {
    /// Takes a path of RRFlow's into the plan, when it is there.
    fn delete(&mut self, kind: DeletedKind, relative: &str) -> Result<()> {
        let path = if relative.starts_with(".rrflow/") {
            safe_join(self.project, relative)?
        } else {
            self.project.project().join(relative)
        };
        if !path.try_exists().map_err(storage_error)? {
            return Ok(());
        }
        let mut count = Count {
            contents: IncrementalSha256::new(),
            files: 0,
            bytes: 0,
        };
        count.add(&path, relative, 0)?;
        self.contents
            .update(count.contents.finalize_hex().as_bytes());
        self.deleted.push(DeletedPath {
            kind,
            relative_path: relative.to_owned(),
            files: count.files,
            bytes: count.bytes,
        });
        Ok(())
    }

    fn keep(&mut self, relative: &str, reason: &str) {
        self.kept.push(KeptPath {
            relative_path: relative.to_owned(),
            reason: reason.to_owned(),
        });
    }

    /// The entries of one directory, by name; none when it is not there.
    fn names(&self, directory: &str) -> Result<Vec<String>> {
        let path = safe_join(self.project, directory)?;
        match path.read_dir() {
            Ok(entries) => entries.iter().map(name_of).collect(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
            Err(error) => Err(storage_error(error)),
        }
    }

    /// Names everything in `directory` that the plan does not take.
    fn keep_strangers(&mut self, directory: &str, known: &[&str]) -> Result<()> {
        for name in self.names(directory)? {
            let relative = format!("{directory}/{name}");
            let taken = self
                .deleted
                .iter()
                .any(|path| path.relative_path == relative)
                || self.kept.iter().any(|path| path.relative_path == relative)
                || known.contains(&relative.as_str());
            if taken {
                continue;
            }
            if self.kept.len() >= MAX_STRANGERS {
                return refused(
                    "the .rrflow folder holds many files RRFlow did not write; move them away first",
                );
            }
            self.keep(&relative, "RRFlow did not write this");
        }
        Ok(())
    }
}

/// The digest of the instructions RRFlow wrote into this project, when its
/// database can still say. A damaged database must not keep a project from
/// being deleted, so a file that cannot be proven is kept instead.
fn written_instructions(project: &EngramFilesystem, locator: &ProjectLocator) -> Option<String> {
    let root = safe_join(project, &locator.storage_root).ok()?;
    let options = crate::engine::instance::installed_storage_options(&locator.storage).ok()?;
    let inspector = RrflowKvInspector::open_anchored_with_options(&root, options).ok()?;
    let installed: InstalledEngramRecord =
        decode_control(&inspector, INSTALLED_RECORD_KEY, "installed engram record").ok()?;
    Some(installed.installation.bootstrap.instructions_sha256)
}

pub(super) fn take(
    project: &EngramFilesystem,
    locator: &ProjectLocator,
    with_backups: bool,
) -> Result<Census> {
    let instance = &locator.identity.instance_id;
    let written = written_instructions(project, locator);
    let mut taking = Taking {
        project,
        contents: IncrementalSha256::new(),
        deleted: Vec::new(),
        kept: Vec::new(),
    };

    taking.delete(DeletedKind::Data, &locator.storage_root)?;
    taking.keep_strangers(STORAGE_ROOTS_DIRECTORY, &[])?;

    let restores = format!("{STORAGE_DIRECTORY}/{RESTORES_DIRECTORY_NAME}");
    taking.delete(DeletedKind::Restores, &format!("{restores}/{instance}"))?;
    taking.keep_strangers(&restores, &[])?;
    let backups = format!("{STORAGE_DIRECTORY}/{BACKUPS_DIRECTORY_NAME}");
    let own_backups = format!("{backups}/{instance}");
    if with_backups {
        taking.delete(DeletedKind::Backups, &own_backups)?;
    } else if !taking.names(&own_backups)?.is_empty() {
        taking.keep(&own_backups, "backups stay unless they are asked for");
    }
    taking.keep_strangers(&backups, &[own_backups.as_str()])?;
    taking.keep_strangers(
        STORAGE_DIRECTORY,
        &[STORAGE_ROOTS_DIRECTORY, &restores, &backups],
    )?;

    let credentials = taking.names(CREDENTIAL_DIRECTORY)?;
    let proofs: Vec<&String> = credentials
        .iter()
        .filter(|name| {
            (name.starts_with(".config.") || name.starts_with(".bootstrap."))
                && (name.ends_with(".proof") || name.ends_with(".pending"))
        })
        .collect();
    // A locator published into a folder that was there before left its proof.
    let keeps_directory = proofs.iter().any(|name| name.ends_with(".proof"));
    taking.delete(DeletedKind::Credentials, &locator.operator_credential)?;
    for name in &proofs {
        taking.delete(
            DeletedKind::Credentials,
            &format!("{CREDENTIAL_DIRECTORY}/{name}"),
        )?;
    }
    taking.keep_strangers(CREDENTIAL_DIRECTORY, &[])?;

    taking.delete(DeletedKind::Records, LOCATOR_RELATIVE_PATH)?;
    for relative in SERVING_STATE_FILES.into_iter().chain([
        PROJECT_MAP_PENDING,
        install_intent(&locator.identity)?.as_str(),
    ]) {
        taking.delete(DeletedKind::Records, relative)?;
    }
    if has_owner_notes(&safe_join(project, PROJECT_MAP_RELATIVE_PATH)?)? {
        taking.keep(PROJECT_MAP_RELATIVE_PATH, "it holds notes you wrote");
    } else {
        taking.delete(DeletedKind::Records, PROJECT_MAP_RELATIVE_PATH)?;
    }
    let bootstrap = safe_join(project, BOOTSTRAP)?;
    if bootstrap.try_exists().map_err(storage_error)? {
        let found = read_regular_bounded(&bootstrap, MAX_LOCATOR_BYTES)
            .map(|bytes| digest::sha256_hex(&bytes));
        if found.is_ok() && found.ok() == written {
            taking.delete(DeletedKind::Records, BOOTSTRAP)?;
        } else {
            taking.keep(BOOTSTRAP, "it may have been changed since RRFlow wrote it");
        }
    }
    taking.keep_strangers(
        ENGRAM_DIRECTORY,
        &[
            STORAGE_DIRECTORY,
            CREDENTIAL_DIRECTORY,
            INTENT,
            LOCATOR_ASIDE,
        ],
    )?;
    taking.keep(
        lease::RELATIVE_PATH,
        "an empty file that keeps two installers apart",
    );

    Ok(Census {
        contents_sha256: taking.contents.finalize_hex(),
        deleted: taking.deleted,
        kept: taking.kept,
        keeps_directory,
    })
}
