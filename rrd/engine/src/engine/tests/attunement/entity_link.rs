//! EntityLink on an installed project the engine follows: what Parse recorded
//! is joined into relations between files, an edit changes them, and the links
//! of an earlier time stay readable at that time.

use super::*;
use std::collections::BTreeSet;

/// A clock that moves forward from the fixture's base with real time.
struct Advancing(std::time::Instant);

impl Advancing {
    fn at(&self) -> u64 {
        BASE + 10_000 + self.0.elapsed().as_millis() as u64
    }
}

impl crate::engine::clock::ClockSource for Advancing {
    fn observe(
        &self,
    ) -> std::result::Result<crate::ClockObservation, crate::engine::clock::ClockObservationFailure>
    {
        crate::engine::clock::FixedClock::at(self.at()).observe()
    }
}

/// Every link valid at `valid`, as (from, to, names, uses, sample).
fn links(
    engine: &RrdEngine,
    session: &SessionLease,
    valid: u64,
    at: u64,
) -> BTreeSet<(String, String, u64, u64, String)> {
    let result = engine
        .execute_query(
            &session.session_id,
            &session.token,
            &rrd_contract::ExecuteQuery {
                scope: format!("instance:{}", engine.instance_id()),
                query: format!(
                    "FROM relation:source-uses AT VALID {valid} KNOWN HEAD PROJECT from_path, to_path, names, uses, sample"
                ),
                parameters: Default::default(),
                budget: rrd_contract::QueryBudget::default(),
            },
            at,
            &format!("request-links-{at}"),
            &format!("operation-links-{at}"),
        )
        .unwrap();
    result
        .rows
        .into_iter()
        .map(|row| {
            let text = |key: &str| match row.values.get(key) {
                Some(rrd_contract::QueryValue::String(value)) => value.clone(),
                other => panic!("{key} is {other:?}"),
            };
            let number = |key: &str| match row.values.get(key) {
                Some(rrd_contract::QueryValue::Unsigned(value)) => *value,
                other => panic!("{key} is {other:?}"),
            };
            (
                text("from_path"),
                text("to_path"),
                number("names"),
                number("uses"),
                text("sample"),
            )
        })
        .collect()
}

fn attuned(tick: &crate::FollowTick) {
    assert!(
        matches!(
            tick.outcome,
            crate::FollowOutcome::Attuned {
                state: State::Succeeded,
                ..
            }
        ),
        "{tick:?}"
    );
}

#[test]
fn a_followed_project_is_linked_relinked_on_an_edit_and_keeps_its_earlier_links() {
    let directory = tempfile::tempdir().unwrap();
    let configuration = directory.path().join("follow.toml");
    std::fs::write(
        &configuration,
        format!(
            "{}\n[attunement_follow]\ninterval_ms = 1000\n",
            include_str!("../../../../assets/install/default-engram-configuration-v3.toml")
        ),
    )
    .unwrap();
    let (installed, engine, _session) = Installed::with_configuration(
        InstallationTargetKind::ExistingProject,
        None,
        |root| {
            std::fs::write(root.join("store.rs"), b"fn save() {}\n\nfn close() {}\n").unwrap();
            std::fs::write(
                root.join("memory.rs"),
                b"fn remember() {\n    save();\n    save();\n    close();\n}\n",
            )
            .unwrap();
            // Refers to nothing another file defines.
            std::fs::write(root.join("alone.rs"), b"fn alone() {\n    nowhere();\n}\n").unwrap();
        },
        Some(&configuration),
    );
    let clock = Advancing(std::time::Instant::now());

    let first = engine.follow_attunement_with_clock(&clock, None).unwrap();
    attuned(&first);
    let session = installed.session(&engine, "link-reader", clock.at());
    let linked = BTreeSet::from([(
        "memory.rs".to_owned(),
        "store.rs".to_owned(),
        2,
        3,
        "close, save".to_owned(),
    )]);
    let then = clock.at();
    assert_eq!(links(&engine, &session, then, then), linked);

    // Nothing changed: nothing is written, and the links stand.
    let unchanged = engine
        .follow_attunement_with_clock(&clock, first.fingerprint.as_deref())
        .unwrap();
    assert_eq!(unchanged.outcome, crate::FollowOutcome::Unchanged);

    // memory.rs stops using store.rs, and alone.rs starts to.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(
        installed.root.path().join("memory.rs"),
        b"fn remember() {}\n",
    )
    .unwrap();
    std::fs::write(
        installed.root.path().join("alone.rs"),
        b"fn alone() {\n    close();\n}\n",
    )
    .unwrap();
    let edited = engine
        .follow_attunement_with_clock(&clock, unchanged.fingerprint.as_deref())
        .unwrap();
    attuned(&edited);
    let now = clock.at();
    assert_eq!(
        links(&engine, &session, now, now),
        BTreeSet::from([(
            "alone.rs".to_owned(),
            "store.rs".to_owned(),
            1,
            1,
            "close".to_owned(),
        )])
    );
    // What the project's files used of each other before the edit is still
    // there to be read at the time it held.
    assert_eq!(links(&engine, &session, then, clock.at()), linked);

    // A file no grammar reads changes. The plan is new, Parse has nothing to
    // parse and the links nothing to change: the job still runs to its end.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::write(installed.root.path().join("NOTES.md"), b"a note\n").unwrap();
    let noted = engine
        .follow_attunement_with_clock(&clock, edited.fingerprint.as_deref())
        .unwrap();
    attuned(&noted);
    let after_note = clock.at();
    assert_eq!(links(&engine, &session, after_note, after_note).len(), 1);
    let edited = noted;

    // A file that leaves takes its links with it.
    std::thread::sleep(std::time::Duration::from_millis(20));
    std::fs::remove_file(installed.root.path().join("store.rs")).unwrap();
    let removed = engine
        .follow_attunement_with_clock(&clock, edited.fingerprint.as_deref())
        .unwrap();
    attuned(&removed);
    let last = clock.at();
    assert!(links(&engine, &session, last, last).is_empty());
}
