use super::*;
use rrflow_core::{Claim, Predicate, Producer, RuntimeCommit, RuntimeDataSnapshot, Subject};

fn scope() -> rrflow_core::ScopeId {
    rrflow_core::ScopeId::new("project:claim-rows").unwrap()
}

fn claim(object: &str, valid_from: u64, tx_time: u64) -> Claim {
    Claim::new(
        Subject::new("wp3").unwrap(),
        Predicate::new("status").unwrap(),
        object,
        valid_from,
        tx_time,
        Producer {
            actor: "test:claim-rows".into(),
            on_behalf_of: None,
            session: None,
        },
    )
}

fn change(cursor: u64, claim: Claim) -> RuntimeChange {
    let mutation = RuntimeMutation::Claim { claim };
    RuntimeChange::committed(
        cursor,
        &RuntimeCommit {
            scope: scope(),
            at: 1,
            actor: "test:claim-rows".into(),
            expected_cursor: cursor - 1,
            mutations: vec![mutation.clone()],
        },
        &format!("commit-{cursor}"),
        0,
        mutation,
        None,
    )
}

fn objects(rows: &[QueryRow]) -> Vec<String> {
    rows.iter()
        .map(|row| match row.values.get("object") {
            Some(RuntimeValue::String(object)) => object.clone(),
            other => panic!("a claim row carries its object as a string, found {other:?}"),
        })
        .collect()
}

/// A claim recorded later but backdated to an earlier valid time does not
/// displace the claim whose valid time starts later. The query path must
/// resolve exactly as the core snapshot reducer does.
#[test]
fn a_backdated_claim_does_not_displace_a_later_starting_claim() {
    let changes = vec![
        change(1, claim("ready", 100, 100)),
        change(2, claim("draft", 50, 200)),
    ];

    let rows = claim_rows(&changes, &scope(), None, 300, 2);

    let snapshot = RuntimeDataSnapshot::from_claim_changes(&changes, scope(), 300, 2)
        .expect("the core reducer accepts these changes");
    let expected: Vec<String> = snapshot
        .claims
        .iter()
        .map(|claim| claim.object.clone())
        .collect();
    assert_eq!(expected, vec!["ready".to_string()]);
    assert_eq!(objects(&rows), expected);
}

/// Two versions at one valid-time start are corrections; the newer one wins
/// whichever order the log recorded them in.
#[test]
fn the_newest_correction_wins_at_one_valid_time() {
    let changes = vec![
        change(1, claim("corrected", 100, 200)),
        change(2, claim("original", 100, 150)),
    ];

    assert_eq!(
        objects(&claim_rows(&changes, &scope(), None, 300, 2)),
        vec!["corrected"]
    );
}

/// A reader bounded to an earlier log cursor sees the claim as it was then.
#[test]
fn a_reader_at_an_earlier_cursor_does_not_see_a_later_correction() {
    let changes = vec![
        change(1, claim("original", 100, 150)),
        change(2, claim("corrected", 100, 200)),
    ];

    assert_eq!(
        objects(&claim_rows(&changes, &scope(), None, 300, 1)),
        vec!["original"]
    );
    assert_eq!(
        objects(&claim_rows(&changes, &scope(), None, 300, 2)),
        vec!["corrected"]
    );
}
