use super::*;
use crate::observation::{ErrorSeen, ResultSet};

fn rows(values: &[&str]) -> Observation {
    Observation {
        results: vec![ResultSet {
            columns: vec!["v".into()],
            rows: values
                .iter()
                .map(|value| vec![Some((*value).to_owned())])
                .collect(),
            affected: Some(values.len() as u64),
            ..ResultSet::default()
        }],
        error: None,
    }
}

fn failed(sqlstate: &str, message: &str) -> Observation {
    Observation::failed(ErrorSeen {
        sqlstate: sqlstate.into(),
        message: message.into(),
        ..ErrorSeen::default()
    })
}

fn case(definition: &str) -> Case {
    toml::from_str(&format!(
        "id = 'P1-A-001'\ncell = 'c'\ntitle = 't'\n{definition}"
    ))
    .expect("a case")
}

#[test]
fn a_required_step_passes_when_the_server_answers_as_the_reference_did() {
    let case = case("step = [{ sql = 'SELECT v' }, { sql = 'SELECT 1 / 0' }]");
    let reference = vec![rows(&["1", "2"]), failed("22012", "division by zero")];
    let same = vec![rows(&["1", "2"]), failed("22012", "worded differently")];
    assert_eq!(judge(&case, Some(&reference), &same).0, Status::Pass);
    let other_rows = vec![rows(&["2", "1"]), failed("22012", "division by zero")];
    let (status, detail) = judge(&case, Some(&reference), &other_rows);
    assert_eq!(status, Status::Fail);
    assert!(detail.starts_with("step 1: reference"), "{detail}");
    let other_code = vec![rows(&["1", "2"]), failed("22003", "division by zero")];
    assert_eq!(judge(&case, Some(&reference), &other_code).0, Status::Fail);
}

#[test]
fn a_step_that_promises_no_order_is_compared_as_a_multiset() {
    assert_eq!(
        rows(&["2", "1"]).as_multiset(),
        rows(&["1", "2"]).as_multiset()
    );
    assert_ne!(rows(&["2", "1"]), rows(&["1", "2"]));
    assert_eq!(rows(&["a", "b"]).shape(), rows(&["x", "y"]).shape());
    assert_ne!(rows(&["a", "b"]).shape(), rows(&["x"]).shape());
}

#[test]
fn a_denied_step_passes_only_with_the_profiles_own_sqlstate() {
    let case = case("profile_sqlstate = '0A000'\nstep = [{ sql = 'VACUUM', denied = true }]");
    // The reference runs the statement; its answer is not the oracle.
    let reference = vec![rows(&[])];
    assert_eq!(
        judge(&case, Some(&reference), &[failed("0A000", "not offered")]).0,
        Status::Pass
    );
    let (status, detail) = judge(&case, Some(&reference), &[rows(&[])]);
    assert_eq!(status, Status::Fail);
    assert!(detail.contains("answered with success"), "{detail}");
    assert_eq!(
        judge(&case, Some(&reference), &[failed("42601", "syntax")]).0,
        Status::Fail
    );
}

#[test]
fn a_step_with_the_profiles_own_rows_is_judged_by_them() {
    let case =
        case("step = [{ sql = 'SHOW server_version', profile_rows = [['18.0 (profile)']] }]");
    let reference = vec![rows(&["18.6 (Debian)"])];
    assert_eq!(
        judge(&case, Some(&reference), &[rows(&["18.0 (profile)"])]).0,
        Status::Pass
    );
    assert_eq!(judge(&case, Some(&reference), &reference).0, Status::Fail);
}

#[test]
fn a_case_without_a_recorded_answer_or_with_missing_steps_does_not_pass() {
    let case = case("step = [{ sql = 'SELECT 1' }]");
    assert_eq!(judge(&case, None, &[rows(&["1"])]).0, Status::NotRecorded);
    assert_eq!(
        judge(&case, Some(&[]), &[rows(&["1"])]).0,
        Status::NotRecorded
    );
    assert_eq!(judge(&case, Some(&[rows(&["1"])]), &[]).0, Status::Fail);
}

#[test]
fn a_report_qualifies_only_when_every_case_passed() {
    let result = |status| CaseResult {
        id: "P1-A-001".into(),
        area: "a".into(),
        cell: "c".into(),
        kind: CellKind::Required,
        status,
        detail: String::new(),
    };
    let report = |cases: Vec<CaseResult>| Report {
        profile: "p".into(),
        target: "t".into(),
        reference: "r".into(),
        totals: BTreeMap::new(),
        cases,
    };
    assert!(report(vec![result(Status::Pass)]).qualifies());
    assert!(!report(Vec::new()).qualifies());
    for status in [
        Status::Fail,
        Status::Unimplemented,
        Status::NotRun,
        Status::NotRecorded,
    ] {
        let mixed = report(vec![result(Status::Pass), result(status)]);
        assert!(!mixed.qualifies(), "{status:?}");
        assert!(mixed.markdown().contains("does not qualify"));
    }
}
