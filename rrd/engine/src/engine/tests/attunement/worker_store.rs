use super::*;
use rrflow_core::{Claim, Predicate, Producer, RuntimeCommit, RuntimeMutation, Subject};
use rrflow_kv::Repositories;

fn clock(after: u64) -> FixedClock {
    FixedClock::at(BASE + after)
}

/// One claim, written as any caller of this engine writes.
fn claim(engine: &RrdEngine, subject: &str, object: &str) {
    let actor = "agent:worker-store-test";
    engine
        .storage
        .runtime()
        .commit(&RuntimeCommit {
            scope: ScopeId::new(format!("instance:{}", engine.instance_id())).unwrap(),
            at: BASE + 10,
            actor: actor.into(),
            expected_cursor: engine.storage.runtime().cursor().unwrap(),
            mutations: vec![RuntimeMutation::Claim {
                claim: Claim::new(
                    Subject::new(subject).unwrap(),
                    Predicate::new("status").unwrap(),
                    object,
                    BASE,
                    BASE + 10,
                    Producer {
                        actor: actor.into(),
                        on_behalf_of: None,
                        session: None,
                    },
                ),
            }],
        })
        .unwrap();
}

fn worker(installed: &Installed, name: &str, after: u64) -> RrdEngine {
    RrdEngine::open_installed_worker_with_clock(
        installed.root.path(),
        &installed.executable,
        &clock(after),
        name,
    )
    .unwrap()
}

/// A project gets a worker with a store of its own. The worker and the
/// project each write while the other does not wait; the worker's store is
/// then folded in by a plan and its digest, and the project holds both.
#[test]
fn a_worker_writes_in_a_store_of_its_own_and_is_folded_into_the_project() {
    let (installed, engine, _session) = Installed::new(InstallationTargetKind::ExistingProject);
    let project = installed.root.path();
    let executable = installed.executable.as_path();
    let start = engine.storage.runtime().cursor().unwrap();
    drop(engine);

    let made = RrdEngine::create_worker_store_with_clock(
        project,
        executable,
        &clock(50_000),
        "one",
        BASE + 50_000,
    )
    .unwrap();
    assert_eq!((made.worker.as_str(), made.fork_cursor), ("one", start));
    // A second worker of the same name is refused; another name is not.
    assert!(RrdEngine::create_worker_store_with_clock(
        project,
        executable,
        &clock(50_100),
        "one",
        BASE + 50_100
    )
    .is_err());

    // The worker's store is the same installation, open beside the project's
    // own, and it does not learn the project's files.
    // The project is running when its worker's store is opened, as it is
    // when both are served.
    let main = installed.reopen(BASE + 51_000);
    let one = worker(&installed, "one", 51_000);
    assert_eq!(one.worker_store(), Some("one"));
    assert_eq!(main.worker_store(), None);
    assert_eq!(one.instance_id(), main.instance_id());
    assert!(matches!(
        one.follow_attunement_with_clock(&clock(51_500), None)
            .unwrap()
            .outcome,
        crate::FollowOutcome::Disabled
    ));
    claim(&one, "worker-note", "written by the worker");
    claim(&one, "worker-note", "written by the worker again");
    claim(&main, "project-note", "written by the project");
    assert_eq!(one.storage.runtime().cursor().unwrap(), start + 2);
    assert_eq!(main.storage.runtime().cursor().unwrap(), start + 1);

    // A request to stop is left beside the running worker's store, where the
    // process that serves it looks.
    assert!(RrdEngine::worker_is_running(project, "one").unwrap());
    assert!(RrdEngine::request_worker_stop(project, "one").unwrap());
    let request = RrdEngine::worker_stop_request_path(project, "one").unwrap();
    assert!(request.is_file());

    // Both are running: neither can be folded.
    assert!(
        RrdEngine::plan_worker_fold_with_clock(project, executable, &clock(52_000), "one").is_err()
    );
    drop(one);
    drop(main);

    // Asked of a worker nobody serves, nothing is left behind, and the
    // request that was there is gone.
    assert!(!RrdEngine::worker_is_running(project, "one").unwrap());
    assert!(!RrdEngine::request_worker_stop(project, "one").unwrap());
    assert!(!request.exists());

    let stores = RrdEngine::worker_stores(project).unwrap();
    assert_eq!(stores.len(), 1);
    assert_eq!(
        (
            stores[0].worker.as_str(),
            stores[0].running,
            stores[0].fork_cursor,
            stores[0].cursor,
            stores[0].folded_through
        ),
        ("one", false, Some(start), Some(start + 2), Some(start))
    );

    let plan =
        RrdEngine::plan_worker_fold_with_clock(project, executable, &clock(53_000), "one").unwrap();
    assert_eq!((plan.fold.commits, plan.fold.cursor_before), (2, start + 1));
    assert!(RrdEngine::apply_worker_fold_with_clock(
        project,
        executable,
        &clock(53_100),
        "one",
        &plan,
        &"0".repeat(64),
        BASE + 53_100
    )
    .is_err());
    let folded = RrdEngine::apply_worker_fold_with_clock(
        project,
        executable,
        &clock(53_200),
        "one",
        &plan,
        &plan.plan_sha256,
        BASE + 53_200,
    )
    .unwrap();
    assert_eq!(folded.fold.cursor_after, start + 3);

    let main = installed.reopen(BASE + 54_000);
    assert_eq!(main.storage.runtime().cursor().unwrap(), start + 3);
    drop(main);
    assert_eq!(
        RrdEngine::worker_stores(project).unwrap()[0].folded_through,
        Some(start + 2)
    );
    // The same plan again: the project has changed since, so it is refused,
    // and a new plan finds nothing left.
    assert!(RrdEngine::apply_worker_fold_with_clock(
        project,
        executable,
        &clock(55_000),
        "one",
        &plan,
        &plan.plan_sha256,
        BASE + 55_000
    )
    .is_err());
    let nothing =
        RrdEngine::plan_worker_fold_with_clock(project, executable, &clock(55_100), "one").unwrap();
    assert_eq!((nothing.fold.commits, nothing.fold.already_folded), (0, 2));

    // The engine is updated: the worker's store goes on with the later
    // executable too, by the project's one upgrade.
    let builds = tempfile::tempdir().unwrap();
    let later = builds.path().join("later");
    std::fs::write(&later, "a later build of the engine").unwrap();
    let upgrade = RrdEngine::plan_upgrade(project, &later).unwrap();
    RrdEngine::apply_upgrade(
        project,
        &later,
        &upgrade,
        &upgrade.plan_sha256,
        BASE + 56_000,
    )
    .unwrap();
    drop(
        RrdEngine::open_installed_worker_with_clock(project, &later, &clock(57_000), "one")
            .unwrap(),
    );
    assert!(RrdEngine::open_installed_worker_with_clock(
        project,
        executable,
        &clock(57_000),
        "one"
    )
    .is_err());

    // Folded whole, the worker's store is removed; the project is as it was.
    let removed = RrdEngine::remove_worker_store(project, "one", false).unwrap();
    assert_eq!(removed.folded_through, removed.cursor);
    assert!(RrdEngine::worker_stores(project).unwrap().is_empty());
    assert!(RrdEngine::remove_worker_store(project, "one", false).is_err());
}

/// The worker and the project both said something about the same subject.
/// The fold is refused and the project keeps what it had.
#[test]
fn what_both_the_worker_and_the_project_wrote_is_not_folded() {
    let (installed, engine, _session) = Installed::new(InstallationTargetKind::ExistingProject);
    let project = installed.root.path();
    let executable = installed.executable.as_path();
    let start = engine.storage.runtime().cursor().unwrap();
    drop(engine);
    RrdEngine::create_worker_store_with_clock(
        project,
        executable,
        &clock(50_000),
        "one",
        BASE + 50_000,
    )
    .unwrap();
    let one = worker(&installed, "one", 51_000);
    claim(&one, "other-note", "the worker's own");
    claim(&one, "shared-note", "the worker's view");
    drop(one);
    let main = installed.reopen(BASE + 51_000);
    claim(&main, "shared-note", "the project's view");
    drop(main);

    let refused =
        RrdEngine::plan_worker_fold_with_clock(project, executable, &clock(52_000), "one")
            .unwrap_err();
    assert!(
        matches!(&refused, ServiceError::StorageConflict(message) if message.contains("Nothing was folded")),
        "{refused:?}"
    );
    let main = installed.reopen(BASE + 53_000);
    assert_eq!(main.storage.runtime().cursor().unwrap(), start + 1);
    drop(main);
    // It holds what the project does not: removing it has to be meant.
    assert!(RrdEngine::remove_worker_store(project, "one", false).is_err());
    RrdEngine::remove_worker_store(project, "one", true).unwrap();
    assert!(RrdEngine::worker_stores(project).unwrap().is_empty());
}

/// A name that is no worker's, and one that is not a name.
#[test]
fn a_worker_that_does_not_exist_is_not_opened_or_folded() {
    let (installed, engine, _session) = Installed::new(InstallationTargetKind::ExistingProject);
    drop(engine);
    let project = installed.root.path();
    for name in ["absent", "Not A Name", "../roots"] {
        assert!(RrdEngine::open_installed_worker_with_clock(
            project,
            &installed.executable,
            &clock(50_000),
            name
        )
        .is_err());
        assert!(RrdEngine::plan_worker_fold_with_clock(
            project,
            &installed.executable,
            &clock(50_000),
            name
        )
        .is_err());
    }
    assert!(RrdEngine::worker_stores(project).unwrap().is_empty());
}
