//! The committed profile, read as the tool reads it. No server is contacted.

use rrflow_lab_compatibility::profile::{CellKind, Profile};
use rrflow_lab_compatibility::report::{read_expected, run, Status};
use rrflow_lab_compatibility::target::Target;
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../eval/compatibility/postgresql-core-1")
}

#[test]
fn every_cell_of_the_matrix_has_a_case_and_the_definitions_agree() {
    let profile = Profile::load(&root()).expect("the profile is sound");
    assert_eq!(profile.id, "postgresql-core-1");
    assert_eq!(profile.areas.len(), 14);
    assert!(profile.areas.iter().all(|area| !area.cells.is_empty()));
    assert!(profile
        .areas
        .iter()
        .flat_map(|area| &area.cells)
        .any(|cell| cell.kind == CellKind::Denied));
    assert_eq!(profile.allowlists.limits.len(), 15);
}

#[test]
fn the_reference_answered_every_case_the_harness_can_run_and_only_those() {
    let profile = Profile::load(&root()).expect("the profile is sound");
    for area in &profile.areas {
        let expected = read_expected(&profile, &area.id).expect("the recorded answers");
        assert_eq!(
            expected.reference, profile.lock.reference.image,
            "{} was recorded from another image",
            area.id
        );
        let cases = &profile.cases[&area.id];
        for case in cases {
            match expected.cases.get(&case.id) {
                Some(steps) => {
                    assert!(
                        case.needs.is_empty(),
                        "{} is recorded but says it cannot be run",
                        case.id
                    );
                    assert_eq!(
                        steps.len(),
                        case.steps.len(),
                        "{} has an answer per step",
                        case.id
                    );
                }
                None => assert!(!case.needs.is_empty(), "{} has no recorded answer", case.id),
            }
        }
        for id in expected.cases.keys() {
            assert!(
                cases.iter().any(|case| case.id == *id),
                "{id} is recorded for a case that is gone"
            );
        }
    }
}

#[test]
fn a_server_with_no_listener_is_unimplemented_for_every_case_and_never_passes() {
    let profile = Profile::load(&root()).expect("the profile is sound");
    let mut target = Target::load(&root().join("targets/rrflow.toml")).expect("the target");
    // A port nothing listens on.
    target.port = std::net::TcpListener::bind("127.0.0.1:0")
        .expect("a port")
        .local_addr()
        .expect("its address")
        .port();
    let report = run(&profile, &target).expect("the run");
    assert!(!report.qualifies());
    assert_eq!(
        report.cases.len(),
        profile.case_count() + profile.allowlists.limits.len() * 3
    );
    assert!(report
        .cases
        .iter()
        .all(|case| matches!(case.status, Status::Unimplemented | Status::NotRun)));
    assert!(report
        .cases
        .iter()
        .any(|case| case.status == Status::Unimplemented));
    assert_eq!(report.totals.get("pass"), None);
}
