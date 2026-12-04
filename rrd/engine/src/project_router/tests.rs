use super::*;
use rrflow_security::{BoundaryAccess, BoundaryEffect, BoundaryScope, EdgeDirection};

fn project(name: &str) -> StoreAddress {
    StoreAddress::new("team", name).unwrap()
}

fn local(directory: &str, service: &'static str) -> ProjectBackend<&'static str> {
    ProjectBackend::InProcess(LocalProjectHandle::new(
        Some(PathBuf::from(directory)),
        service,
    ))
}

fn router() -> InProcessRouter<&'static str> {
    let mut router = InProcessRouter::default();
    router
        .serve(project("app"), local("/data/team/app", "app-engine"))
        .unwrap();
    router
        .serve(project("site"), local("/data/team/site", "site-engine"))
        .unwrap();
    router
        .serve(
            project("remote"),
            ProjectBackend::DedicatedProcess(IpcHandle {
                endpoint: "pipe:remote".into(),
            }),
        )
        .unwrap();
    router
}

fn read(from: &str, to: &str) -> BoundaryRequest {
    BoundaryRequest {
        from: project(from),
        to: project(to),
        command: "query-execute".into(),
        access: BoundaryAccess::Read,
        run: "run-1".into(),
        context: "following an import".into(),
    }
}

fn edge(id: &str, effect: BoundaryEffect, from: &str, to: &str) -> BoundaryRule {
    BoundaryRule {
        id: id.into(),
        effect,
        scope: BoundaryScope::Project {
            from: project(from),
            to: project(to),
            direction: EdgeDirection::OneDirectionalRead,
        },
        decided_by: "user:owner".into(),
        decided_at: 10,
        revoked_at: None,
    }
}

#[test]
fn a_caller_enters_its_own_project_and_no_other_name() {
    let router = router();
    assert_eq!(
        router.projects(),
        vec![project("app"), project("remote"), project("site")]
    );
    assert_eq!(
        *router.enter(&project("app")).unwrap().service(),
        "app-engine"
    );
    assert_eq!(
        *router.enter(&project("site")).unwrap().service(),
        "site-engine"
    );
    assert_eq!(
        router.enter(&project("docs")).unwrap_err(),
        RouteRefusal::UnknownProject(project("docs"))
    );
    assert_eq!(router.sole(), None);
}

#[test]
fn a_project_in_a_process_of_its_own_is_held_and_not_reached() {
    let router = router();
    assert_eq!(
        router.enter(&project("remote")).unwrap_err(),
        RouteRefusal::DedicatedProcessNotBuilt(project("remote"))
    );
    assert_eq!(
        router.cross(&read("app", "remote")).unwrap_err(),
        RouteRefusal::DedicatedProcessNotBuilt(project("remote"))
    );
    assert_eq!(router.local_handles().count(), 2);
}

#[test]
fn two_projects_never_share_a_storage_directory() {
    let mut router = router();
    for shared in ["/data/team/app", "/data/team/app/nested", "/data/team"] {
        let refused = router
            .serve(project("docs"), local(shared, "docs-engine"))
            .unwrap_err();
        assert!(
            matches!(refused, RouteRefusal::Invalid(_)),
            "{shared}: {refused:?}"
        );
    }
    // A sibling with a longer name is a different directory.
    router
        .serve(project("docs"), local("/data/team/app-2", "docs-engine"))
        .unwrap();
    assert!(router
        .serve(project("app"), local("/data/elsewhere", "again"))
        .is_err());
    // A project in memory has no files to share.
    router
        .serve(
            project("scratch"),
            ProjectBackend::InProcess(LocalProjectHandle::new(None, "memory")),
        )
        .unwrap();
}

#[test]
fn a_crossing_is_interrupted_until_a_person_allows_it_and_again_once_revoked() {
    let router = router();
    let asked = read("app", "site");
    let RouteRefusal::Interrupted(interrupt) = router.cross(&asked).unwrap_err() else {
        panic!("a crossing with no rule was not interrupted");
    };
    let BoundaryInterrupt::TraversalBlocked {
        from,
        to,
        attempted_op,
        blocked_by,
        would_allow,
        ..
    } = *interrupt;
    assert_eq!((from, to), (project("app"), project("site")));
    assert_eq!(attempted_op, "query-execute");
    assert_eq!(blocked_by, None);
    assert_eq!(would_allow.len(), 5);

    router
        .decide_rule(edge("allow", BoundaryEffect::Allow, "app", "site"))
        .unwrap();
    assert_eq!(*router.cross(&asked).unwrap().service(), "site-engine");
    // The edge is one way: the other direction is still interrupted.
    assert!(matches!(
        router.cross(&read("site", "app")).unwrap_err(),
        RouteRefusal::Interrupted(_)
    ));

    router.revoke_rule("allow", 20).unwrap();
    assert!(matches!(
        router.cross(&asked).unwrap_err(),
        RouteRefusal::Interrupted(_)
    ));
    assert_eq!(router.profile().rules().len(), 1);
    assert!(router.revoke_rule("allow", 30).is_err());
}

#[test]
fn a_block_names_itself_and_allow_once_ends_with_its_run() {
    let router = router();
    let asked = read("app", "site");
    router
        .decide_rule(BoundaryRule {
            id: "once".into(),
            effect: BoundaryEffect::Allow,
            scope: BoundaryScope::Once {
                from: project("app"),
                to: project("site"),
                command: "query-execute".into(),
                run: "run-1".into(),
            },
            decided_by: "user:owner".into(),
            decided_at: 10,
            revoked_at: None,
        })
        .unwrap();
    assert!(router.cross(&asked).is_ok());
    router.end_run("run-1");
    assert!(router.cross(&asked).is_err());

    router
        .decide_rule(edge("allow", BoundaryEffect::Allow, "app", "site"))
        .unwrap();
    router
        .decide_rule(edge("wall", BoundaryEffect::Block, "app", "site"))
        .unwrap();
    let RouteRefusal::Interrupted(interrupt) = router.cross(&asked).unwrap_err() else {
        panic!("a block did not stop the crossing");
    };
    let BoundaryInterrupt::TraversalBlocked { blocked_by, .. } = *interrupt;
    assert_eq!(blocked_by.as_deref(), Some("wall"));
}

#[test]
fn a_crossing_from_or_into_an_unserved_project_offers_no_grant() {
    let router = router();
    assert_eq!(
        router.cross(&read("app", "docs")).unwrap_err(),
        RouteRefusal::UnknownProject(project("docs"))
    );
    assert_eq!(
        router.cross(&read("docs", "app")).unwrap_err(),
        RouteRefusal::UnknownProject(project("docs"))
    );
    // Reaching into one's own project is not a crossing.
    assert_eq!(
        *router.cross(&read("app", "app")).unwrap().service(),
        "app-engine"
    );
    let mut bad = read("app", "site");
    bad.command = "Not A Command".into();
    assert!(matches!(
        router.cross(&bad).unwrap_err(),
        RouteRefusal::Invalid(_)
    ));
}

#[test]
fn one_served_project_is_the_sole_one() {
    let mut router = InProcessRouter::default();
    assert_eq!(router.sole(), None);
    router
        .serve(project("app"), local("/data/app", "app-engine"))
        .unwrap();
    assert_eq!(router.sole(), Some(&project("app")));
}
