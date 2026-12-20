use super::*;
use rrflow_kv::Repositories;

fn another_build(directory: &Path, name: &str) -> PathBuf {
    let path = directory.join(name);
    std::fs::write(&path, format!("a later build of the engine: {name}")).unwrap();
    path
}

/// After the engine is updated, a project and what it holds go on with the new
/// executable through one deliberate step. Before it the new executable is
/// refused; after it the old one is. Nothing of the project's data changes.
#[test]
fn an_installed_project_goes_on_with_a_later_executable_only_by_an_upgrade() {
    let (installed, engine, _session) = Installed::new(InstallationTargetKind::ExistingProject);
    let cursor = engine.storage.runtime().cursor().unwrap();
    drop(engine);
    let builds = tempfile::tempdir().unwrap();
    let second = another_build(builds.path(), "second");
    let project = installed.root.path();
    let open = |executable: &Path| {
        RrdEngine::open_installed_with_clock(project, executable, &FixedClock::at(BASE + 50_000))
    };

    // A later executable is not the one that installed this project.
    assert!(matches!(
        open(&second),
        Err(ServiceError::ProjectBindingMismatch)
    ));

    let plan = RrdEngine::plan_upgrade(project, &second).unwrap();
    assert_eq!(plan.from_revision, 0);
    assert_eq!(
        plan.from_executable_sha256,
        installed.preview.installation.executable_sha256
    );
    assert_ne!(plan.to_executable_sha256, plan.from_executable_sha256);
    // A plan changes nothing, and is not applied by any digest but its own.
    assert!(open(&second).is_err());
    assert!(
        RrdEngine::apply_upgrade(project, &second, &plan, &"0".repeat(64), BASE + 60_000).is_err()
    );
    assert_eq!(RrdEngine::plan_upgrade(project, &second).unwrap(), plan);

    let receipt =
        RrdEngine::apply_upgrade(project, &second, &plan, &plan.plan_sha256, BASE + 60_000)
            .unwrap();
    assert_eq!(receipt.binding.revision, 1);
    assert!(!receipt.resumed);

    // The project goes on with the later executable, holding what it held.
    let reopened = open(&second).unwrap();
    assert_eq!(reopened.storage.runtime().cursor().unwrap(), cursor);
    assert_eq!(
        reopened.installed_engram_identity(),
        Some(&installed.preview.installation.target)
    );
    drop(reopened);
    // And no longer with the one it left.
    assert!(matches!(
        open(&installed.executable),
        Err(ServiceError::ProjectBindingMismatch)
    ));

    // The same plan again finds its work done; this executable has nothing
    // left to plan.
    let again = RrdEngine::apply_upgrade(project, &second, &plan, &plan.plan_sha256, BASE + 70_000)
        .unwrap();
    assert!(again.resumed);
    assert_eq!(again.binding, receipt.binding);
    assert!(RrdEngine::plan_upgrade(project, &second).is_err());

    // A second update follows the first, and names what it left.
    let third = another_build(builds.path(), "third");
    let next = RrdEngine::plan_upgrade(project, &third).unwrap();
    assert_eq!(next.from_revision, 1);
    assert_eq!(
        next.from_executable_sha256,
        receipt.binding.executable_sha256
    );
    let bound =
        RrdEngine::apply_upgrade(project, &third, &next, &next.plan_sha256, BASE + 80_000).unwrap();
    assert_eq!(bound.binding.revision, 2);
    assert_eq!(
        bound.binding.previous_executable_sha256,
        receipt.binding.executable_sha256
    );
    drop(open(&third).unwrap());
    assert!(open(&second).is_err());
}

/// A project that is open cannot be upgraded under the process that has it.
#[test]
fn a_running_project_is_not_upgraded() {
    let (installed, engine, _session) = Installed::new(InstallationTargetKind::ExistingProject);
    let builds = tempfile::tempdir().unwrap();
    let second = another_build(builds.path(), "second");
    let project = installed.root.path();
    drop(engine);
    let plan = RrdEngine::plan_upgrade(project, &second).unwrap();
    let running = installed.reopen(BASE + 50_000);
    assert!(matches!(
        RrdEngine::apply_upgrade(project, &second, &plan, &plan.plan_sha256, BASE + 60_000),
        Err(ServiceError::StorageConflict(_))
    ));
    drop(running);
    // Still the executable that installed it.
    drop(installed.reopen(BASE + 70_000));
}
