//! Deleting an installed project's data: the one lifecycle step that cannot be
//! taken back. A plan says exactly what goes and what stays, and changes
//! nothing. Applying it needs the plan's digest and the project's name typed
//! in full, and is refused while a process has the project open.
//!
//! Only what RRFlow wrote is removed. What a person wrote, such as the notes
//! in the project map, and anything RRFlow does not know stay, and the plan
//! says so. Backups stay unless they are asked for.

use super::*;
use rrflow_kv::is_database_held;

mod apply;
mod census;

const PLAN_FORMAT: u16 = 1;
const MAX_PLAN_BYTES: u64 = 1024 * 1024;
/// The plan being applied, kept in the project so an interrupted deletion goes
/// on where it stopped. While it is there the project cannot be opened.
const INTENT: &str = ".rrflow/deletion.json";
/// The locator's name once the deletion began: without it nothing opens the
/// project, and an installation is not mistaken for a whole one.
const LOCATOR_ASIDE: &str = ".rrflow/.config.deleting";

/// What a deleted path held.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeletedKind {
    /// Every record, relation, vector and event, with their history.
    Data,
    /// Backups made of this project; only when they were asked for.
    Backups,
    /// Restores staged and never published, and roots a restore replaced.
    Restores,
    /// The keys this project was opened with.
    Credentials,
    /// What RRFlow wrote about the project: its settings and its state.
    Records,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeletedPath {
    pub kind: DeletedKind,
    pub relative_path: String,
    pub files: u64,
    pub bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeptPath {
    pub relative_path: String,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectDeletionPlan {
    pub format_version: u16,
    pub target: InstalledEngramIdentity,
    pub project_root: String,
    /// What has to be typed to apply this plan.
    pub name: String,
    pub with_backups: bool,
    /// The path, length and time of every file that goes. A project that was
    /// used since has another, so an old plan never deletes new work.
    pub contents_sha256: String,
    pub deleted: Vec<DeletedPath>,
    pub kept: Vec<KeptPath>,
    /// Whether `.rrflow` was there before RRFlow was, and so stays.
    pub keeps_directory: bool,
    pub plan_sha256: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectDeletionReceipt {
    pub plan_sha256: String,
    pub target: InstalledEngramIdentity,
    pub project_root: String,
    pub name: String,
    pub files: u64,
    pub bytes: u64,
    pub kept: Vec<KeptPath>,
    /// True when an earlier attempt had already deleted some or all of it.
    pub resumed: bool,
}

impl ProjectDeletionPlan {
    fn calculated_sha256(&self) -> Result<String> {
        json_sha256(&(
            "rrflow-project-deletion-v1",
            self.format_version,
            &self.target,
            &self.project_root,
            &self.name,
            self.with_backups,
            &self.contents_sha256,
            &self.deleted,
            &self.kept,
            self.keeps_directory,
        ))
    }

    fn sealed(mut self) -> Result<Self> {
        self.plan_sha256 = self.calculated_sha256()?;
        Ok(self)
    }

    fn validate(&self) -> Result<()> {
        if self.format_version != PLAN_FORMAT || self.plan_sha256 != self.calculated_sha256()? {
            return refused("this is not a deletion plan RRFlow made");
        }
        // The plan is a file a person was given: it may name nothing but
        // paths inside the engram, whatever its digest says.
        for path in &self.deleted {
            if path.relative_path != install_intent(&self.target)? {
                validate_managed_relative(&path.relative_path)?;
            }
        }
        Ok(())
    }

    pub fn files(&self) -> u64 {
        self.deleted.iter().map(|path| path.files).sum()
    }

    pub fn bytes(&self) -> u64 {
        self.deleted.iter().map(|path| path.bytes).sum()
    }
}

fn refused<T>(reason: &str) -> Result<T> {
    Err(ServiceError::Contract(reason.to_owned()))
}

/// The file an interrupted installation of this project leaves at its root.
fn install_intent(target: &InstalledEngramIdentity) -> Result<String> {
    let suffix = target
        .instance_id
        .as_str()
        .strip_prefix("instance-")
        .ok_or(ServiceError::ProjectBindingMismatch)?;
    Ok(format!(".rrflow-install-install-{suffix}.json"))
}

fn read_plan(path: &AnchoredPath) -> Result<Option<ProjectDeletionPlan>> {
    match read_private_anchored(path, MAX_PLAN_BYTES) {
        Ok(bytes) => {
            let plan: ProjectDeletionPlan = decode_json(&bytes, "project deletion plan")?;
            plan.validate()?;
            Ok(Some(plan))
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(storage_error(error)),
    }
}

fn canonical_text(project: &Path) -> Result<String> {
    std::fs::canonicalize(project)
        .map_err(storage_error)?
        .into_os_string()
        .into_string()
        .map_err(|_| ServiceError::Contract("the project root is not valid Unicode".into()))
}

/// Refuses while a process has the database open. A serving record alone says
/// nothing: one that was killed leaves its own behind.
fn require_closed(project: &EngramFilesystem, storage_root: &str) -> Result<()> {
    let root = safe_join(project, storage_root)?;
    if root.try_exists().map_err(storage_error)?
        && is_database_held(&root).map_err(|error| ServiceError::Storage(error.to_string()))?
    {
        return Err(ServiceError::StorageConflict(
            "this project is running; stop it before it is deleted".into(),
        ));
    }
    Ok(())
}

impl RrdEngine {
    /// What deleting this project would remove and keep. Nothing is changed.
    /// A deletion that was interrupted gives back the plan it was following.
    pub fn plan_project_deletion(
        project: &Path,
        name: &str,
        with_backups: bool,
    ) -> Result<ProjectDeletionPlan> {
        let filesystem = canonical_project(project, InstallationTargetKind::ExistingProject)?;
        if let Some(interrupted) = read_plan(&filesystem.managed(INTENT)?)? {
            return Ok(interrupted);
        }
        let (filesystem, locator, _) = read_locator_anchored(&filesystem)?;
        require_closed(&filesystem, &locator.storage_root)?;
        let census = census::take(&filesystem, &locator, with_backups)?;
        ProjectDeletionPlan {
            format_version: PLAN_FORMAT,
            target: locator.identity,
            project_root: canonical_text(project)?,
            name: name.to_owned(),
            with_backups,
            contents_sha256: census.contents_sha256,
            deleted: census.deleted,
            kept: census.kept,
            keeps_directory: census.keeps_directory,
            plan_sha256: String::new(),
        }
        .sealed()
    }

    /// Deletes what `plan` names. `name` is what a person typed.
    pub fn apply_project_deletion(
        project: &Path,
        plan: &ProjectDeletionPlan,
        expected_sha256: &str,
        name: &str,
    ) -> Result<ProjectDeletionReceipt> {
        plan.validate()?;
        if plan.plan_sha256 != expected_sha256 {
            return refused("deleting a project needs the digest of the plan that was read");
        }
        if plan.name != name {
            return Err(ServiceError::Contract(format!(
                "type the project's whole name, {}, to delete it",
                plan.name
            )));
        }
        if canonical_text(project)? != plan.project_root {
            return refused("this plan is for a project in another folder");
        }
        apply::delete(project, plan)
    }
}
