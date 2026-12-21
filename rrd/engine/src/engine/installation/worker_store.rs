//! A worker's store: a whole copy of an installed project's store that one
//! worker writes in, and its fold back into the project.
//!
//! Every writer of one store waits for the one before it. A worker that has a
//! store of its own waits for nobody: it is served by a process of its own, on
//! an address of its own, and what it wrote is folded into the project's store
//! afterwards (`rrflow_db::fold`), when the two did not write the same thing.
//!
//! A worker's store is a copy of the stopped project's store, file by file,
//! kept beside it under the restores of this installation: it holds the same
//! installation, security state, history and indexes. It then records where
//! it forked. It is opened by the same checks
//! as the project's own store, and it never learns the project's files, keeps
//! cold history or takes backups: those stay the project's.
//!
//! The project is stopped while a worker's store is made and while one is
//! folded: both need its writer lock.

use super::*;
use rrflow_kv::{Repositories, RrflowKvStore};

const PLAN_FORMAT: u16 = 1;
/// A worker's store is the restore `worker-<name>` of its installation.
const RESTORE_PREFIX: &str = "worker-";

/// A worker's store as it was made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerStoreReceipt {
    pub target: InstalledEngramIdentity,
    pub worker: String,
    /// The project's cursor the worker's store starts from.
    pub fork_cursor: u64,
    /// The size of the copy.
    pub bytes: u64,
    /// Where the store is, below the project.
    pub storage_root: String,
    pub created_at_unix_ms: u64,
}

/// One worker's store beside a project, and how much of it is folded in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerStoreStatus {
    pub worker: String,
    pub storage_root: String,
    /// True while a process has the store open.
    pub running: bool,
    pub fork_cursor: Option<u64>,
    /// The worker's own cursor. Unknown while it runs.
    pub cursor: Option<u64>,
    /// The worker's cursor through which the project holds what it wrote.
    pub folded_through: Option<u64>,
}

/// What folding a worker's store into its project would do. It changes
/// nothing; applying it needs its digest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerFoldPlan {
    pub format_version: u16,
    pub target: InstalledEngramIdentity,
    pub fold: rrflow_db::FoldReport,
    pub plan_sha256: String,
}

impl WorkerFoldPlan {
    fn calculated_sha256(&self) -> Result<String> {
        let mut unsigned = self.clone();
        unsigned.plan_sha256.clear();
        Ok(digest::sha256_hex(&serde_json::to_vec(&unsigned).map_err(
            |error| ServiceError::Contract(error.to_string()),
        )?))
    }
}

/// A fold as it was applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerFoldReceipt {
    pub plan_sha256: String,
    pub target: InstalledEngramIdentity,
    pub fold: rrflow_db::FoldReport,
}

fn refused<T>(reason: impl Into<String>) -> Result<T> {
    Err(ServiceError::Contract(reason.into()))
}

fn valid_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > 48
        || !name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        || name.starts_with('-')
        || name.ends_with('-')
    {
        return refused(
            "a worker's name is 1 to 48 lowercase letters, digits or -, and neither starts nor ends with -",
        );
    }
    Ok(())
}

fn relative_root(instance: &CanonicalId, name: &str) -> String {
    format!(
        "{STORAGE_DIRECTORY}/{}/{instance}/{RESTORE_PREFIX}{name}",
        super::super::engram_layout::RESTORES_DIRECTORY_NAME
    )
}

/// Where the store of worker `name` of this installation is.
pub(super) fn root(
    project: &EngramFilesystem,
    instance: &CanonicalId,
    name: &str,
) -> Result<AnchoredPath> {
    valid_name(name)?;
    let root = safe_join(project, &relative_root(instance, name))?;
    if !root.try_exists().map_err(storage_error)? {
        return refused(format!("this project has no worker named {name}"));
    }
    Ok(root)
}

/// Every worker's store of this installation, by name. A restore an operator
/// named like a worker is listed too; only a store that records a fork is one.
pub(super) fn roots(
    project: &EngramFilesystem,
    instance: &CanonicalId,
) -> Result<Vec<(String, AnchoredPath)>> {
    let restores = super::super::engram_layout::instance_operation_root(
        project,
        super::super::engram_layout::RESTORES_DIRECTORY_NAME,
        instance,
    )?;
    if !restores.try_exists().map_err(storage_error)? {
        return Ok(Vec::new());
    }
    let mut roots = Vec::new();
    for entry in restores.entries().map_err(storage_error)? {
        let entry = entry.map_err(storage_error)?;
        if let Some(name) = entry
            .relative_path()
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix(RESTORE_PREFIX))
            .filter(|name| valid_name(name).is_ok())
        {
            roots.push((
                name.to_owned(),
                safe_join(project, &relative_root(instance, name))?,
            ));
        }
    }
    roots.sort_by(|left, right| left.0.cmp(&right.0));
    Ok(roots)
}

/// Copies a closed store's directory, file by file, and returns the bytes
/// copied. Directories are made for their owner alone.
fn copy_tree(from: &Path, to: &Path) -> std::io::Result<u64> {
    #[cfg(unix)]
    let builder = {
        let mut builder = std::fs::DirBuilder::new();
        std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
        builder
    };
    #[cfg(not(unix))]
    let builder = std::fs::DirBuilder::new();
    builder.create(to)?;
    let mut bytes = 0_u64;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            bytes += copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            bytes += std::fs::copy(entry.path(), &target)?;
            std::fs::OpenOptions::new()
                .write(true)
                .open(&target)?
                .sync_all()?;
        } else {
            return Err(std::io::Error::other(format!(
                "{} is neither a file nor a directory",
                entry.path().display()
            )));
        }
    }
    Ok(bytes)
}

fn held_error(error: impl std::fmt::Display) -> ServiceError {
    ServiceError::Storage(error.to_string())
}

fn fold_refusal(refusal: rrflow_db::FoldRefusal) -> ServiceError {
    match refusal {
        rrflow_db::FoldRefusal::Store(error) => error.into(),
        rrflow_db::FoldRefusal::Unsupported(_) => ServiceError::Contract(refusal.to_string()),
        rrflow_db::FoldRefusal::Conflict { .. } => ServiceError::StorageConflict(format!(
            "{refusal}. Nothing was folded: the project and the worker both wrote it since the worker's store was made"
        )),
    }
}

/// The project's own store and one worker's, both open and both stopped.
struct Pair {
    project: RrdEngine,
    worker: RrflowKvStore,
}

impl Pair {
    fn open(
        project: &Path,
        executable: &Path,
        clock: &dyn ClockSource,
        name: &str,
    ) -> Result<Self> {
        let engine = RrdEngine::open_installed_with_clock(project, executable, clock)?;
        let filesystem = engine
            .installed_engram_root
            .as_ref()
            .ok_or(ServiceError::ProjectBindingMismatch)?;
        let worker_root = root(filesystem, &engine.instance, name)?;
        let worker = RrflowKvStore::open_existing_anchored(
            &worker_root,
            super::super::instance::installed_storage_options(
                &engine.engram_configuration.storage,
            )?,
        )?;
        Ok(Self {
            project: engine,
            worker,
        })
    }
}

impl RrdEngine {
    /// Opens the store of worker `name` of an installed project, to be served
    /// by a process of its own.
    pub fn open_installed_worker(project: &Path, executable: &Path, name: &str) -> Result<Self> {
        Self::open_installed_worker_with_clock(project, executable, &HostSystemClock, name)
    }

    pub(in crate::engine) fn open_installed_worker_with_clock(
        project: &Path,
        executable: &Path,
        clock: &dyn ClockSource,
        name: &str,
    ) -> Result<Self> {
        valid_name(name)?;
        let project = canonical_project_root(project, false)?;
        Self::open_installed_store(&project, executable, clock, Some(name))
    }

    /// The worker whose store this engine has open, when it is not the
    /// project's own.
    pub fn worker_store(&self) -> Option<&str> {
        self.worker_store.as_deref()
    }

    /// Makes a store for worker `name`: a copy of the stopped project's store,
    /// file by file, which records the project's head as its fork.
    pub fn create_worker_store(
        project: &Path,
        executable: &Path,
        name: &str,
        now: u64,
    ) -> Result<WorkerStoreReceipt> {
        Self::create_worker_store_with_clock(project, executable, &HostSystemClock, name, now)
    }

    pub(in crate::engine) fn create_worker_store_with_clock(
        project: &Path,
        executable: &Path,
        clock: &dyn ClockSource,
        name: &str,
        now: u64,
    ) -> Result<WorkerStoreReceipt> {
        valid_name(name)?;
        // Opening proves the installation and that no process has it. It is
        // closed again before its files are read, so they are whole.
        let engine = Self::open_installed_with_clock(project, executable, clock)?;
        let target = engine
            .installed_engram
            .clone()
            .ok_or(ServiceError::ProjectBindingMismatch)?;
        let filesystem = engine
            .installed_engram_root
            .clone()
            .ok_or(ServiceError::ProjectBindingMismatch)?;
        let instance = engine.instance.clone();
        let options = super::super::instance::installed_storage_options(
            &engine.engram_configuration.storage,
        )?;
        let project_root = engine
            .storage_root
            .clone()
            .ok_or(ServiceError::ProjectBindingMismatch)?;
        drop(engine);

        let storage_root = relative_root(&instance, name);
        let worker_root = safe_join(&filesystem, &storage_root)?;
        if worker_root.try_exists().map_err(storage_error)? {
            return refused(format!(
                "this project already has a worker named {name}; fold it or choose another name"
            ));
        }
        let restores = super::super::engram_layout::instance_operation_root(
            &filesystem,
            super::super::engram_layout::RESTORES_DIRECTORY_NAME,
            &instance,
        )?;
        restores.create_dir_all().map_err(storage_error)?;
        let incoming = restores
            .diagnostic_path()
            .join(format!("{RESTORE_PREFIX}{name}.incoming"));
        if incoming.exists() {
            // What an interrupted attempt left.
            std::fs::remove_dir_all(&incoming).map_err(storage_error)?;
        }
        let made = (|| {
            let bytes =
                copy_tree(project_root.diagnostic_path(), &incoming).map_err(storage_error)?;
            std::fs::rename(&incoming, worker_root.diagnostic_path()).map_err(storage_error)?;
            // The project is opened again: had a process taken it meanwhile,
            // this fails; had one written and gone, the copy differs below.
            let engine = Self::open_installed_with_clock(project, executable, clock)?;
            let worker = RrflowKvStore::open_existing_anchored(&worker_root, options)?;
            if worker.control().sequence()? != engine.storage.control().sequence()? {
                return Err(ServiceError::StorageConflict(
                    "the project was written while its copy was made; try again".into(),
                ));
            }
            let scope = ScopeId::new(format!("instance:{instance}"))
                .map_err(|error| ServiceError::Contract(error.to_string()))?;
            let fork = rrflow_db::record_fork(&engine.storage, &worker, name, &[scope], now)?;
            Ok((fork, bytes))
        })();
        let (fork, bytes) = match made {
            Ok(made) => made,
            Err(error) => {
                // A store that records no fork is nobody's worker: leave none.
                let _ = std::fs::remove_dir_all(&incoming);
                let _ = std::fs::remove_dir_all(worker_root.diagnostic_path());
                return Err(error);
            }
        };
        Ok(WorkerStoreReceipt {
            target,
            worker: name.to_owned(),
            fork_cursor: fork.cursor,
            bytes,
            storage_root,
            created_at_unix_ms: now,
        })
    }

    /// The workers' stores beside a project. A store that is running is named
    /// and not opened.
    pub fn worker_stores(project: &Path) -> Result<Vec<WorkerStoreStatus>> {
        let filesystem = canonical_project_root(project, false)?;
        let (filesystem, locator, _) = read_locator_anchored(&filesystem)?;
        let instance = &locator.identity.instance_id;
        let options = super::super::instance::installed_storage_options(&locator.storage)?;
        let project_root = safe_join(&filesystem, &locator.storage_root)?;
        // The project's store is read for what it holds of each worker only
        // when no process has it.
        let project_store = if rrflow_kv::is_database_held(&project_root).map_err(held_error)? {
            None
        } else {
            Some(RrflowKvStore::open_existing_anchored(
                &project_root,
                options,
            )?)
        };
        let mut stores = Vec::new();
        for (name, worker_root) in roots(&filesystem, instance)? {
            let running = rrflow_kv::is_database_held(&worker_root).map_err(held_error)?;
            let (fork_cursor, cursor) = if running {
                (None, None)
            } else {
                let worker = RrflowKvStore::open_existing_anchored(&worker_root, options)?;
                let Some(fork) = rrflow_db::fork_of(&worker)? else {
                    // A restore an operator named like a worker is not one.
                    continue;
                };
                (Some(fork.cursor), Some(worker.runtime().cursor()?))
            };
            let folded_through = match &project_store {
                Some(store) => rrflow_db::fold_progress(store, &name)?
                    .map(|progress| progress.worker_cursor)
                    .or(fork_cursor),
                None => None,
            };
            stores.push(WorkerStoreStatus {
                worker: name.clone(),
                storage_root: relative_root(instance, &name),
                running,
                fork_cursor,
                cursor,
                folded_through,
            });
        }
        Ok(stores)
    }

    /// Where a request to stop worker `name`'s server is left: a file beside
    /// its store. The process that serves the worker looks for it, shuts down
    /// as an interrupt would, and the next one to serve the worker discards
    /// one it finds.
    pub fn worker_stop_request_path(project: &Path, name: &str) -> Result<PathBuf> {
        valid_name(name)?;
        let filesystem = canonical_project_root(project, false)?;
        let (filesystem, locator, _) = read_locator_anchored(&filesystem)?;
        let store = root(&filesystem, &locator.identity.instance_id, name)?;
        Ok(store
            .diagnostic_path()
            .with_file_name(format!("{RESTORE_PREFIX}{name}.stop")))
    }

    /// Asks the process that serves worker `name` to stop. `Ok(false)` when
    /// no process has its store: nothing is left behind.
    pub fn request_worker_stop(project: &Path, name: &str) -> Result<bool> {
        let request = Self::worker_stop_request_path(project, name)?;
        if !Self::worker_is_running(project, name)? {
            let _ = std::fs::remove_file(&request);
            return Ok(false);
        }
        std::fs::write(&request, b"stop\n").map_err(storage_error)?;
        Ok(true)
    }

    /// Whether a process has worker `name`'s store open.
    pub fn worker_is_running(project: &Path, name: &str) -> Result<bool> {
        valid_name(name)?;
        let filesystem = canonical_project_root(project, false)?;
        let (filesystem, locator, _) = read_locator_anchored(&filesystem)?;
        let store = root(&filesystem, &locator.identity.instance_id, name)?;
        rrflow_kv::is_database_held(&store).map_err(held_error)
    }

    /// Removes a stopped worker's store. Refused while it holds anything the
    /// project does not, unless `discard` says that is meant.
    pub fn remove_worker_store(
        project: &Path,
        name: &str,
        discard: bool,
    ) -> Result<WorkerStoreStatus> {
        valid_name(name)?;
        let status = Self::worker_stores(project)?
            .into_iter()
            .find(|store| store.worker == name)
            .ok_or_else(|| {
                ServiceError::Contract(format!("this project has no worker named {name}"))
            })?;
        if status.running {
            return Err(ServiceError::StorageConflict(format!(
                "worker {name} is running; stop it before it is removed"
            )));
        }
        if !discard && (status.folded_through.is_none() || status.folded_through != status.cursor) {
            return refused(format!(
                "worker {name} holds what the project does not, or the project is running and cannot say; fold it first, or discard it"
            ));
        }
        let filesystem = canonical_project_root(project, false)?;
        let (filesystem, locator, _) = read_locator_anchored(&filesystem)?;
        let store = root(&filesystem, &locator.identity.instance_id, name)?;
        let request = store
            .diagnostic_path()
            .with_file_name(format!("{RESTORE_PREFIX}{name}.stop"));
        store.remove_tree().map_err(storage_error)?;
        let _ = std::fs::remove_file(request);
        Ok(status)
    }

    /// What folding worker `name`'s store into the stopped project would do.
    /// Refused, with the worker's commit that met it, when both wrote the same
    /// thing since the worker's store was made.
    pub fn plan_worker_fold(
        project: &Path,
        executable: &Path,
        name: &str,
    ) -> Result<WorkerFoldPlan> {
        Self::plan_worker_fold_with_clock(project, executable, &HostSystemClock, name)
    }

    pub(in crate::engine) fn plan_worker_fold_with_clock(
        project: &Path,
        executable: &Path,
        clock: &dyn ClockSource,
        name: &str,
    ) -> Result<WorkerFoldPlan> {
        valid_name(name)?;
        let pair = Pair::open(project, executable, clock, name)?;
        let fold =
            rrflow_db::check_fold(&pair.worker, &pair.project.storage).map_err(fold_refusal)?;
        let mut plan = WorkerFoldPlan {
            format_version: PLAN_FORMAT,
            target: pair
                .project
                .installed_engram
                .clone()
                .ok_or(ServiceError::ProjectBindingMismatch)?,
            fold,
            plan_sha256: String::new(),
        };
        plan.plan_sha256 = plan.calculated_sha256()?;
        Ok(plan)
    }

    /// Folds worker `name`'s store into the stopped project, exactly as the
    /// plan says. An interrupted fold is finished by planning and applying
    /// again: what is already in the project is not taken twice.
    pub fn apply_worker_fold(
        project: &Path,
        executable: &Path,
        name: &str,
        plan: &WorkerFoldPlan,
        expected_sha256: &str,
        now: u64,
    ) -> Result<WorkerFoldReceipt> {
        Self::apply_worker_fold_with_clock(
            project,
            executable,
            &HostSystemClock,
            name,
            plan,
            expected_sha256,
            now,
        )
    }

    pub(in crate::engine) fn apply_worker_fold_with_clock(
        project: &Path,
        executable: &Path,
        clock: &dyn ClockSource,
        name: &str,
        plan: &WorkerFoldPlan,
        expected_sha256: &str,
        now: u64,
    ) -> Result<WorkerFoldReceipt> {
        valid_name(name)?;
        if plan.format_version != PLAN_FORMAT
            || plan.plan_sha256 != plan.calculated_sha256()?
            || plan.plan_sha256 != expected_sha256
        {
            return refused("a fold needs the digest of the plan that was read");
        }
        if plan.fold.worker != name {
            return refused("this plan folds another worker");
        }
        let pair = Pair::open(project, executable, clock, name)?;
        if pair.project.installed_engram.as_ref() != Some(&plan.target) {
            return Err(ServiceError::ProjectBindingMismatch);
        }
        let current =
            rrflow_db::check_fold(&pair.worker, &pair.project.storage).map_err(fold_refusal)?;
        if current != plan.fold {
            return refused(
                "the project or the worker has changed since the plan was made; make a new plan",
            );
        }
        let fold =
            rrflow_db::fold(&pair.worker, &pair.project.storage, now).map_err(fold_refusal)?;
        Ok(WorkerFoldReceipt {
            plan_sha256: plan.plan_sha256.clone(),
            target: plan.target.clone(),
            fold,
        })
    }
}
