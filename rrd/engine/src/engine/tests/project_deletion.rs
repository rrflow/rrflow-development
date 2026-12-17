//! Deleting a project: what goes, what stays, and stopping half way.

use super::*;
use crate::engine::clock::FixedClock;
use crate::engine::{DeletedKind, ProjectDeletionPlan};
use rrd_contract::InstallationTargetKind;
use std::path::{Path, PathBuf};

const INSTALLED_AT: u64 = 1_800_000_000_000;
const NAME: &str = "work::atlas";

fn executable() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml")
}

fn install(project: &Path, identity: char) {
    let preview = RrdEngine::plan_installation(
        project,
        InstallationTargetKind::ExistingProject,
        &identity.to_string().repeat(64),
        "default",
        None,
        &executable(),
    )
    .unwrap();
    RrdEngine::apply_installation_at(
        project,
        InstallationTargetKind::ExistingProject,
        &preview,
        &preview.installation.plan_sha256,
        INSTALLED_AT,
        &executable(),
    )
    .unwrap();
}

fn installed_project() -> tempfile::TempDir {
    let project = tempfile::tempdir().unwrap();
    std::fs::write(project.path().join("README.md"), "project").unwrap();
    install(project.path(), '1');
    project
}

fn open(project: &Path) -> crate::engine::Result<RrdEngine> {
    RrdEngine::open_installed_with_clock(
        project,
        &executable(),
        &FixedClock::at(INSTALLED_AT + 1_000),
    )
}

fn plan(project: &Path) -> ProjectDeletionPlan {
    RrdEngine::plan_project_deletion(project, NAME, false).unwrap()
}

fn apply(
    project: &Path,
    plan: &ProjectDeletionPlan,
) -> crate::engine::Result<crate::engine::ProjectDeletionReceipt> {
    RrdEngine::apply_project_deletion(project, plan, &plan.plan_sha256, NAME)
}

/// Every path below the project, by name, with each file's bytes.
fn tree(project: &Path) -> Vec<(String, Option<Vec<u8>>)> {
    fn walk(root: &Path, at: &Path, found: &mut Vec<(String, Option<Vec<u8>>)>) {
        for entry in std::fs::read_dir(at).unwrap() {
            let path = entry.unwrap().path();
            let name = path.strip_prefix(root).unwrap().to_str().unwrap();
            let name = name.replace('\\', "/");
            if path.is_dir() {
                found.push((name, None));
                walk(root, &path, found);
            } else {
                found.push((name, Some(std::fs::read(&path).unwrap())));
            }
        }
    }
    let mut found = Vec::new();
    walk(project, project, &mut found);
    found.sort();
    found
}

fn names(project: &Path) -> Vec<String> {
    tree(project).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn a_plan_changes_nothing_and_applying_it_leaves_only_the_persons_files() {
    let project = installed_project();
    let before = tree(project.path());
    let planned = plan(project.path());
    assert_eq!(tree(project.path()), before);
    assert!(planned.files() > 5 && planned.bytes() > 1_000);
    assert!(planned
        .deleted
        .iter()
        .any(|path| path.kind == DeletedKind::Data && path.files > 2));

    let receipt = apply(project.path(), &planned).unwrap();
    assert!(!receipt.resumed);
    assert_eq!(names(project.path()), [".rrflow-install.lock", "README.md"]);
    assert!(open(project.path()).is_err());

    // Asked again, it says that it was done; the folder can hold a new project.
    assert!(apply(project.path(), &planned).unwrap().resumed);
    install(project.path(), '2');
    open(project.path()).unwrap();
    assert!(apply(project.path(), &planned).is_err());
    open(project.path()).unwrap();
}

#[test]
fn what_a_person_wrote_and_what_is_not_known_stay() {
    let project = installed_project();
    let engram = project.path().join(".rrflow");
    RrdEngine::refresh_project_map(project.path()).unwrap();
    let map = engram.join("project-map.md");
    let noted = std::fs::read_to_string(&map).unwrap().replace(
        "Write anything that helps",
        "The billing rules are in docs/",
    );
    std::fs::write(&map, &noted).unwrap();
    std::fs::write(engram.join("my-own.txt"), "mine").unwrap();
    std::fs::write(engram.join("credentials").join("mapping.json"), "{}").unwrap();

    let planned = plan(project.path());
    let kept: Vec<&str> = planned
        .kept
        .iter()
        .map(|path| path.relative_path.as_str())
        .collect();
    for expected in [
        ".rrflow/project-map.md",
        ".rrflow/my-own.txt",
        ".rrflow/credentials/mapping.json",
    ] {
        assert!(kept.contains(&expected), "{expected} in {kept:?}");
    }
    apply(project.path(), &planned).unwrap();
    assert_eq!(std::fs::read_to_string(&map).unwrap(), noted);
    assert_eq!(
        names(project.path()),
        [
            ".rrflow",
            ".rrflow-install.lock",
            ".rrflow/credentials",
            ".rrflow/credentials/mapping.json",
            ".rrflow/my-own.txt",
            ".rrflow/project-map.md",
            "README.md",
        ]
    );
}

#[test]
fn a_map_without_notes_goes_with_the_project() {
    let project = installed_project();
    RrdEngine::refresh_project_map(project.path()).unwrap();
    apply(project.path(), &plan(project.path())).unwrap();
    assert!(!project.path().join(".rrflow").exists());
}

#[test]
fn backups_stay_unless_they_are_asked_for() {
    for asked in [false, true] {
        let project = installed_project();
        let instance = RrdEngine::read_project_locator(project.path())
            .unwrap()
            .identity
            .instance_id;
        let backups = project
            .path()
            .join(".rrflow/rrd/backups")
            .join(instance.as_str());
        std::fs::create_dir_all(&backups).unwrap();
        std::fs::write(backups.join("backup"), "bytes").unwrap();
        let planned = RrdEngine::plan_project_deletion(project.path(), NAME, asked).unwrap();
        apply(project.path(), &planned).unwrap();
        assert_eq!(backups.join("backup").exists(), !asked);
        assert_eq!(project.path().join(".rrflow").exists(), !asked);
    }
}

#[test]
fn it_is_refused_without_the_digest_the_name_or_a_stopped_unchanged_project() {
    let project = installed_project();
    let planned = plan(project.path());
    let before = tree(project.path());
    let refuse = |digest: &str, name: &str| {
        RrdEngine::apply_project_deletion(project.path(), &planned, digest, name)
            .unwrap_err()
            .to_string()
    };
    assert!(refuse(&"0".repeat(64), NAME).contains("digest"));
    assert!(refuse(&planned.plan_sha256, "atlas").contains("work::atlas"));
    let mut forged = planned.clone();
    forged.deleted[0].relative_path = "README.md".into();
    assert!(apply(project.path(), &forged).is_err());

    let engine = open(project.path()).unwrap();
    for refused in [
        RrdEngine::plan_project_deletion(project.path(), NAME, false).map(drop),
        apply(project.path(), &planned).map(drop),
    ] {
        assert!(refused.unwrap_err().to_string().contains("running"));
    }
    drop(engine);
    assert!(before
        .iter()
        .all(|(name, _)| project.path().join(name).exists()));

    // Opening it wrote to it, so the plan read before is no longer this project's.
    std::fs::write(project.path().join(".rrflow/serving.json"), "{}").unwrap();
    assert!(apply(project.path(), &planned)
        .unwrap_err()
        .to_string()
        .contains("changed"));
    apply(project.path(), &plan(project.path())).unwrap();
}

#[test]
fn a_damaged_database_can_still_be_deleted() {
    let project = installed_project();
    let locator = RrdEngine::read_project_locator(project.path()).unwrap();
    let root = project.path().join(&locator.storage_root);
    std::fs::write(root.join("CURRENT"), "not a pointer").unwrap();
    assert!(open(project.path()).is_err());
    let planned = plan(project.path());
    // What RRFlow wrote cannot be proven without the database, so it stays.
    assert!(planned
        .kept
        .iter()
        .any(|path| path.relative_path == ".rrflow/bootstrap.md"));
    apply(project.path(), &planned).unwrap();
    assert!(!root.exists());
}

/// Leaves what an interruption can: the plan kept, the locator aside, and the
/// first `gone` named paths removed.
fn interrupt(project: &Path, planned: &ProjectDeletionPlan, gone: usize) {
    let engram = project.join(".rrflow");
    crate::engine::token_key::write_private_new(
        &engram.join("deletion.json"),
        &serde_json::to_vec(planned).unwrap(),
    )
    .unwrap();
    std::fs::rename(engram.join("config.toml"), engram.join(".config.deleting")).unwrap();
    for path in &planned.deleted[..gone] {
        let path = project.join(&path.relative_path);
        if path.is_dir() {
            std::fs::remove_dir_all(path).unwrap();
        } else if path.exists() {
            std::fs::remove_file(path).unwrap();
        }
    }
}

#[test]
fn an_interrupted_deletion_cannot_be_opened_and_is_finished_by_its_own_plan() {
    let mut gone = 0;
    loop {
        let project = installed_project();
        let planned = plan(project.path());
        if gone > planned.deleted.len() {
            break;
        }
        interrupt(project.path(), &planned, gone);
        assert!(open(project.path()).is_err(), "opened after {gone}");
        assert_eq!(plan(project.path()), planned, "another plan after {gone}");
        assert!(apply(project.path(), &planned).unwrap().resumed);
        assert_eq!(names(project.path()), [".rrflow-install.lock", "README.md"]);
        gone += 1;
    }
    assert!(gone > 4, "only {gone} stops were tried");
}
