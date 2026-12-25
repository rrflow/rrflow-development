use super::*;

fn step(sql: &str) -> Step {
    toml::from_str(&format!("sql = {sql:?}")).expect("a step")
}

fn case(id: &str, cell: &str) -> Case {
    Case {
        id: id.into(),
        cell: cell.into(),
        title: "a case".into(),
        needs: Vec::new(),
        setup: Vec::new(),
        steps: vec![step("SELECT 1")],
        profile_sqlstate: None,
    }
}

fn profile(cases: Vec<Case>) -> Profile {
    Profile {
        root: PathBuf::new(),
        id: "p".into(),
        title: "P".into(),
        case_prefix: "P1".into(),
        contract: "contract".into(),
        areas: vec![Area {
            id: "area".into(),
            title: "Area".into(),
            cells: vec![
                Cell { id: "wanted".into(), kind: CellKind::Required, text: "wanted".into() },
                Cell { id: "refused".into(), kind: CellKind::Denied, text: "refused".into() },
            ],
        }],
        cases: BTreeMap::from([("area".to_owned(), cases)]),
        allowlists: Allowlists {
            parameters: vec![limit::Entry { name: "a".into(), why: "b".into() }],
            functions: vec![limit::Entry { name: "a".into(), why: "b".into() }],
            types: vec![limit::Entry { name: "a".into(), why: "b".into() }],
            limits: Vec::new(),
        },
        lock: toml::from_str(&format!(
            "client = []\n[reference]\nfamily = 'f'\nversion = 'v'\nimage = 'i@sha256:{0}'\nplatform = 'p'\nreports = 'r'\nsource_url = 'u'\nsource_sha256 = '{0}'\nserver_arguments = []\nenvironment = []\n",
            "a".repeat(64)
        ))
        .expect("a lock"),
    }
}

fn denied(id: &str) -> Case {
    let mut case = case(id, "refused");
    case.profile_sqlstate = Some("0A000".into());
    case.steps[0].denied = true;
    case
}

#[test]
fn a_profile_whose_every_cell_has_a_well_formed_case_is_sound() {
    assert_eq!(
        profile(vec![case("P1-AREA-001", "wanted"), denied("P1-AREA-002")]).problems(),
        Vec::<String>::new()
    );
}

#[test]
fn a_cell_without_a_case_is_a_problem() {
    let problems = profile(vec![case("P1-AREA-001", "wanted")]).problems();
    assert_eq!(problems, vec!["cell area/refused has no case".to_owned()]);
}

#[test]
fn a_case_is_named_for_its_area_once_and_covers_a_cell_that_exists() {
    let problems = profile(vec![
        case("P1-AREA-001", "wanted"),
        case("P1-AREA-001", "wanted"),
        case("P1-OTHER-002", "wanted"),
        case("P1-AREA-3", "nowhere"),
        denied("P1-AREA-004"),
    ])
    .problems();
    assert!(
        problems.contains(&"case P1-AREA-001 is defined twice".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems.contains(&"case P1-OTHER-002 is not named P1-AREA-NNN".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems.contains(&"case P1-AREA-3 is not named P1-AREA-NNN".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("covers the cell \"nowhere\"")),
        "{problems:?}"
    );
}

#[test]
fn a_denial_names_its_sqlstate_and_marks_one_step_and_a_required_case_carries_none() {
    let mut unmarked = denied("P1-AREA-002");
    unmarked.steps[0].denied = false;
    let mut unnamed = denied("P1-AREA-003");
    unnamed.profile_sqlstate = None;
    let mut wrong = case("P1-AREA-001", "wanted");
    wrong.steps[0].denied = true;
    let problems = profile(vec![wrong, unmarked, unnamed]).problems();
    assert!(
        problems.contains(&"required case P1-AREA-001 carries a denial".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems
            .contains(&"denied case P1-AREA-002 must mark exactly one step as denied".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems.contains(&"denied case P1-AREA-003 names no five-character SQLSTATE".to_owned()),
        "{problems:?}"
    );
}

#[test]
fn a_case_with_no_step_must_say_what_it_needs() {
    let mut empty = case("P1-AREA-001", "wanted");
    empty.steps.clear();
    let mut waiting = empty.clone();
    waiting.id = "P1-AREA-003".into();
    waiting.needs = vec!["a listener".into()];
    let problems = profile(vec![empty, denied("P1-AREA-002"), waiting]).problems();
    assert_eq!(
        problems,
        vec!["case P1-AREA-001 has no step and names nothing it needs".to_owned()]
    );
}

#[test]
fn a_limit_has_a_default_within_its_cap_and_three_cases_of_its_own() {
    let mut sound = profile(vec![case("P1-AREA-001", "wanted"), denied("P1-AREA-002")]);
    sound.allowlists.limits = vec![Limit {
        id: "rows".into(),
        text: "rows".into(),
        unit: "rows".into(),
        default: 10,
        hard_cap: 5,
        below: "P1-LIMIT-001".into(),
        at: "P1-LIMIT-001".into(),
        over: "P1-AREA-001".into(),
    }];
    let problems = sound.problems();
    assert!(
        problems.contains(&"limit rows has default 10 and hard cap 5".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems.contains(&"case P1-LIMIT-001 is defined twice".to_owned()),
        "{problems:?}"
    );
    assert!(
        problems
            .iter()
            .any(|problem| problem.contains("names the case P1-AREA-001, not P1-LIMIT-NNN")),
        "{problems:?}"
    );
}

#[test]
fn a_reference_named_by_a_tag_is_not_a_lock() {
    let mut moving = profile(vec![case("P1-AREA-001", "wanted"), denied("P1-AREA-002")]);
    moving.lock.reference.image = "postgres:18".into();
    assert_eq!(
        moving.problems(),
        vec!["the reference image is not named by a sha256 digest".to_owned()]
    );
}
