use super::*;
use crate::run::tests::sample;

fn checkout(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("rrflow-console-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    let record = folder.join(COVERAGE_FILE);
    std::fs::create_dir_all(record.parent().unwrap()).unwrap();
    std::fs::write(&record, "{}").unwrap();
    folder.canonicalize().unwrap()
}

#[test]
fn the_checkout_is_found_from_a_folder_inside_it() {
    let folder = checkout("inside");
    let inside = folder.join("lab/console/src");
    std::fs::create_dir_all(&inside).unwrap();
    assert_eq!(root(&inside).unwrap(), folder);
    assert_eq!(root(&folder).unwrap(), folder);
}

#[test]
fn outside_any_checkout_the_one_it_was_built_from_is_used() {
    let outside = std::env::temp_dir();
    let found = root(&outside).unwrap();
    assert!(found.join(COVERAGE_FILE).is_file(), "{}", found.display());
}

#[test]
fn the_evidence_runs_are_shown_until_this_machine_has_its_own() {
    let folder = checkout("runs");
    let local = folder.join(DEFAULT_RUNS_DIR);
    assert_eq!(runs_to_show(&folder, None).unwrap(), local);
    run::save(&folder.join(EVIDENCE_RUNS_DIR), &sample("evidence", 1)).unwrap();
    assert_eq!(
        runs_to_show(&folder, None).unwrap(),
        folder.join(EVIDENCE_RUNS_DIR)
    );
    assert_eq!(
        runs_to_save(&folder, None),
        local,
        "new runs never go into the evidence"
    );
    run::save(&local, &sample("local", 2)).unwrap();
    assert_eq!(runs_to_show(&folder, None).unwrap(), local);
    let asked = Some("elsewhere");
    assert_eq!(
        runs_to_show(&folder, asked).unwrap(),
        PathBuf::from("elsewhere")
    );
}
