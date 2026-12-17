//! Carrying out a deletion plan. The order is what makes it safe to stop at any
//! point: the plan is kept first, then the project can no longer be opened,
//! then its data goes, and the kept plan goes last.

use super::*;
use crate::engine::engram_layout::{CREDENTIAL_DIRECTORY, STORAGE_ROOTS_DIRECTORY};

pub(super) fn delete(project: &Path, plan: &ProjectDeletionPlan) -> Result<ProjectDeletionReceipt> {
    let filesystem = canonical_project(project, InstallationTargetKind::ExistingProject)?;
    let _lease = lease::InstallationLease::create_or_acquire(filesystem.project())?;
    let resumed = match read_plan(&filesystem.managed(INTENT)?)? {
        Some(interrupted) if interrupted == *plan => true,
        Some(_) => return refused("another deletion of this project was begun; finish that one"),
        None if gone(&filesystem, plan)? => return Ok(receipt(plan, true)),
        None => {
            begin(project, &filesystem, plan)?;
            false
        }
    };
    let data = data_root(plan)?;
    require_closed(&filesystem, data)?;

    for path in &plan.deleted {
        if path.relative_path == LOCATOR_RELATIVE_PATH {
            continue;
        }
        let anchored = if path.relative_path.starts_with(".rrflow/") {
            safe_join(&filesystem, &path.relative_path)?
        } else {
            filesystem.project().join(&path.relative_path)
        };
        remove(&anchored)?;
    }
    remove(&filesystem.managed(LOCATOR_ASIDE)?)?;
    remove(&filesystem.managed(INTENT)?)?;
    // Windows lets a folder go only once no handle to it is open, and this
    // value holds one to each of them.
    drop(filesystem);
    remove_empty_directories(project, plan)?;
    Ok(receipt(plan, resumed))
}

/// Keeps the plan, then takes the locator away so nothing opens the project.
/// Until the locator is gone nothing was lost, and a refusal leaves the
/// project as it was.
fn begin(project: &Path, filesystem: &EngramFilesystem, plan: &ProjectDeletionPlan) -> Result<()> {
    if RrdEngine::plan_project_deletion(project, &plan.name, plan.with_backups)? != *plan {
        return refused("this project has changed since the plan was made; make a new plan");
    }
    let intent = filesystem.managed(INTENT)?;
    let locator = filesystem.managed(LOCATOR_RELATIVE_PATH)?;
    let aside = filesystem.managed(LOCATOR_ASIDE)?;
    let bytes =
        serde_json::to_vec(plan).map_err(|error| ServiceError::Contract(error.to_string()))?;
    if bytes.len() as u64 > MAX_PLAN_BYTES {
        return refused("the deletion plan exceeds its byte bound");
    }
    write_private_anchored(&intent, &bytes).map_err(storage_error)?;
    locator.rename_to(&aside).map_err(storage_error)?;
    // A process that read the locator a moment ago may have the data open by now.
    if let Err(error) = require_closed(filesystem, data_root(plan)?) {
        aside.rename_to(&locator).map_err(storage_error)?;
        remove(&intent)?;
        return Err(error);
    }
    Ok(())
}

fn data_root(plan: &ProjectDeletionPlan) -> Result<&str> {
    plan.deleted
        .iter()
        .find(|path| path.kind == DeletedKind::Data)
        .map(|path| path.relative_path.as_str())
        .ok_or(ServiceError::ProjectBindingMismatch)
}

/// Whether an earlier attempt finished: neither the project nor any part of it
/// that the plan names is there.
fn gone(filesystem: &EngramFilesystem, plan: &ProjectDeletionPlan) -> Result<bool> {
    for path in &plan.deleted {
        if filesystem
            .project()
            .join(&path.relative_path)
            .try_exists()
            .map_err(storage_error)?
        {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Removes a file, or a directory with its contents. What an interrupted
/// attempt removed already is no error.
fn remove(path: &AnchoredPath) -> Result<()> {
    let removed = match path.metadata() {
        Ok(found) if found.is_dir() => path.remove_tree(),
        Ok(_) => path.remove_file(),
        Err(error) => Err(error),
    };
    match removed {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(storage_error(error)),
        _ => Ok(()),
    }
}

/// Removes the folders RRFlow made, from the inside out, as far as they are
/// empty. Whatever was kept keeps the folders it is in.
fn remove_empty_directories(project: &Path, plan: &ProjectDeletionPlan) -> Result<()> {
    let root = AnchoredPath::open_root(project).map_err(storage_error)?;
    let parents = plan
        .deleted
        .iter()
        .filter_map(|path| path.relative_path.rsplit_once('/'))
        .map(|(parent, _)| parent);
    let mut directories: Vec<&str> = parents
        .chain([STORAGE_ROOTS_DIRECTORY, CREDENTIAL_DIRECTORY])
        .collect();
    directories.sort_unstable_by_key(|path| std::cmp::Reverse(path.len()));
    directories.dedup();
    directories.retain(|path| ![ENGRAM_DIRECTORY, STORAGE_DIRECTORY].contains(path));
    if !plan.keeps_directory {
        directories.extend([STORAGE_DIRECTORY, ENGRAM_DIRECTORY]);
    }
    for relative in directories {
        let directory = root.join(relative);
        match directory.read_dir() {
            Ok(entries) if entries.is_empty() => directory.remove_dir().map_err(storage_error)?,
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(storage_error(error)),
        }
    }
    Ok(())
}

fn receipt(plan: &ProjectDeletionPlan, resumed: bool) -> ProjectDeletionReceipt {
    ProjectDeletionReceipt {
        plan_sha256: plan.plan_sha256.clone(),
        target: plan.target.clone(),
        project_root: plan.project_root.clone(),
        name: plan.name.clone(),
        files: plan.files(),
        bytes: plan.bytes(),
        kept: plan.kept.clone(),
        resumed,
    }
}
