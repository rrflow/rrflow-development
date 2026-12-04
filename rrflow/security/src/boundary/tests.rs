use super::*;

fn project(name: &str) -> StoreAddress {
    StoreAddress::new("team", name).unwrap()
}

fn request(from: &str, to: &str, command: &str, access: BoundaryAccess) -> BoundaryRequest {
    BoundaryRequest {
        from: project(from),
        to: project(to),
        command: command.into(),
        access,
        run: "run-1".into(),
        context: "tracing a dependency".into(),
    }
}

fn rule(id: &str, effect: BoundaryEffect, scope: BoundaryScope) -> BoundaryRule {
    BoundaryRule {
        id: id.into(),
        effect,
        scope,
        decided_by: "user:owner".into(),
        decided_at: 100,
        revoked_at: None,
    }
}

fn profile(rules: Vec<BoundaryRule>) -> BoundaryProfile {
    let mut profile = BoundaryProfile::default();
    for rule in rules {
        profile.decide_rule(rule).unwrap();
    }
    profile
}

fn allowed_by(profile: &BoundaryProfile, request: &BoundaryRequest) -> Option<String> {
    match profile.decide(request).unwrap() {
        BoundaryDecision::Allowed { rule } => Some(rule),
        BoundaryDecision::SameProject => panic!("not a crossing"),
        BoundaryDecision::Interrupted(_) => None,
    }
}

use BoundaryAccess::{Read, Write};
use BoundaryEffect::{Allow, Block};

#[test]
fn with_no_rule_a_crossing_is_blocked_and_says_what_would_allow_it() {
    let asked = request("app", "site", "query-execute", Read);
    let BoundaryDecision::Interrupted(BoundaryInterrupt::TraversalBlocked {
        from,
        to,
        attempted_op,
        access,
        context,
        blocked_by,
        would_allow,
    }) = BoundaryProfile::default().decide(&asked).unwrap()
    else {
        panic!("an empty profile allowed a crossing");
    };
    assert_eq!((from, to), (project("app"), project("site")));
    assert_eq!(attempted_op, "query-execute");
    assert_eq!(access, Read);
    assert_eq!(context, "tracing a dependency");
    assert_eq!(blocked_by, None);
    assert_eq!(would_allow.len(), 5);
    assert!(matches!(would_allow[0], BoundaryScope::Once { .. }));
    assert!(matches!(would_allow[4], BoundaryScope::Global { .. }));

    // Every offered scope, made an allow, lets exactly this request through.
    for (index, scope) in would_allow.into_iter().enumerate() {
        let granted = profile(vec![rule(&format!("r{index}"), Allow, scope)]);
        assert_eq!(allowed_by(&granted, &asked), Some(format!("r{index}")));
    }
}

#[test]
fn a_write_is_offered_a_two_way_write_edge_and_never_a_read_edge() {
    let asked = request("app", "site", "transaction-commit", Write);
    let BoundaryDecision::Interrupted(BoundaryInterrupt::TraversalBlocked { would_allow, .. }) =
        BoundaryProfile::default().decide(&asked).unwrap()
    else {
        panic!("allowed");
    };
    assert!(would_allow.contains(&BoundaryScope::Project {
        from: project("app"),
        to: project("site"),
        direction: EdgeDirection::BiDirectionalReadWrite,
    }));
}

#[test]
fn a_request_inside_one_project_is_not_a_crossing() {
    let inside = request("app", "app", "query-execute", Write);
    assert_eq!(
        BoundaryProfile::default().decide(&inside).unwrap(),
        BoundaryDecision::SameProject
    );
}

#[test]
fn an_edge_allows_what_its_direction_says_and_nothing_else() {
    let edge = |direction| {
        profile(vec![rule(
            "edge",
            Allow,
            BoundaryScope::Project {
                from: project("app"),
                to: project("site"),
                direction,
            },
        )])
    };
    let forward_read = request("app", "site", "query-execute", Read);
    let backward_read = request("site", "app", "query-execute", Read);
    let forward_write = request("app", "site", "transaction-commit", Write);
    let backward_write = request("site", "app", "transaction-commit", Write);
    let elsewhere = request("app", "docs", "query-execute", Read);

    let one_way = edge(EdgeDirection::OneDirectionalRead);
    assert!(allowed_by(&one_way, &forward_read).is_some());
    for refused in [&backward_read, &forward_write, &backward_write, &elsewhere] {
        assert!(allowed_by(&one_way, refused).is_none(), "{refused:?}");
    }

    let two_way = edge(EdgeDirection::BiDirectional);
    assert!(allowed_by(&two_way, &forward_read).is_some());
    assert!(allowed_by(&two_way, &backward_read).is_some());
    for refused in [&forward_write, &backward_write, &elsewhere] {
        assert!(allowed_by(&two_way, refused).is_none(), "{refused:?}");
    }

    let read_write = edge(EdgeDirection::BiDirectionalReadWrite);
    for allowed in [
        &forward_read,
        &backward_read,
        &forward_write,
        &backward_write,
    ] {
        assert!(allowed_by(&read_write, allowed).is_some(), "{allowed:?}");
    }
    assert!(allowed_by(&read_write, &elsewhere).is_none());
}

#[test]
fn a_command_rule_is_exact_and_directed() {
    let granted = profile(vec![rule(
        "cmd",
        Allow,
        BoundaryScope::Command {
            from: project("app"),
            to: project("site"),
            command: "vector-search".into(),
        },
    )]);
    assert!(allowed_by(&granted, &request("app", "site", "vector-search", Read)).is_some());
    assert!(allowed_by(&granted, &request("app", "site", "vector-search-all", Read)).is_none());
    assert!(allowed_by(&granted, &request("site", "app", "vector-search", Read)).is_none());
    assert!(allowed_by(&granted, &request("app", "docs", "vector-search", Read)).is_none());
}

#[test]
fn a_project_pattern_reaches_into_one_project_from_any_other() {
    let granted = profile(vec![rule(
        "pattern",
        Allow,
        BoundaryScope::ProjectPattern {
            project: project("docs"),
            pattern: CommandPattern::new("vector-*").unwrap(),
        },
    )]);
    assert!(allowed_by(&granted, &request("app", "docs", "vector-search", Read)).is_some());
    assert!(allowed_by(&granted, &request("site", "docs", "vector-upsert", Write)).is_some());
    assert!(allowed_by(&granted, &request("app", "docs", "query-execute", Read)).is_none());
    assert!(allowed_by(&granted, &request("docs", "app", "vector-search", Read)).is_none());
}

#[test]
fn a_global_rule_reaches_between_any_two_projects() {
    let granted = profile(vec![rule(
        "global",
        Allow,
        BoundaryScope::Global {
            pattern: CommandPattern::new("schema-read").unwrap(),
        },
    )]);
    assert!(allowed_by(&granted, &request("app", "site", "schema-read", Read)).is_some());
    assert!(allowed_by(&granted, &request("docs", "app", "schema-read", Read)).is_some());
    assert!(allowed_by(&granted, &request("app", "site", "schema-write", Write)).is_none());
}

#[test]
fn allow_once_holds_for_its_run_and_is_never_written_down() {
    let asked = request("app", "site", "query-execute", Read);
    let mut granted = profile(vec![
        rule(
            "once",
            Allow,
            BoundaryScope::Once {
                from: project("app"),
                to: project("site"),
                command: "query-execute".into(),
                run: "run-1".into(),
            },
        ),
        rule(
            "kept",
            Allow,
            BoundaryScope::Global {
                pattern: CommandPattern::new("schema-read").unwrap(),
            },
        ),
    ]);
    assert_eq!(allowed_by(&granted, &asked).as_deref(), Some("once"));
    let mut next_run = asked.clone();
    next_run.run = "run-2".into();
    assert!(allowed_by(&granted, &next_run).is_none());

    let persisted = granted.persisted();
    assert_eq!(persisted.rules().len(), 1);
    assert_eq!(persisted.rules()[0].id, "kept");

    granted.end_run("run-1");
    assert!(allowed_by(&granted, &asked).is_none());
    assert_eq!(granted.rules().len(), 1);
}

#[test]
fn a_block_wins_over_every_allow_and_names_itself() {
    let asked = request("app", "site", "query-execute", Read);
    let walled = profile(vec![
        rule(
            "allow-all",
            Allow,
            BoundaryScope::Global {
                pattern: CommandPattern::new("*").unwrap(),
            },
        ),
        rule(
            "wall",
            Block,
            BoundaryScope::Project {
                from: project("app"),
                to: project("site"),
                direction: EdgeDirection::BiDirectionalReadWrite,
            },
        ),
    ]);
    let BoundaryDecision::Interrupted(BoundaryInterrupt::TraversalBlocked {
        blocked_by,
        would_allow,
        ..
    }) = walled.decide(&asked).unwrap()
    else {
        panic!("a block did not win");
    };
    assert_eq!(blocked_by.as_deref(), Some("wall"));
    assert!(would_allow.is_empty());
    // The block covers both directions; the global allow still holds elsewhere.
    assert!(allowed_by(&walled, &request("site", "app", "query-execute", Read)).is_none());
    assert_eq!(
        allowed_by(&walled, &request("app", "docs", "query-execute", Read)).as_deref(),
        Some("allow-all")
    );
}

#[test]
fn every_rule_can_be_taken_back_and_stays_as_history() {
    let asked = request("app", "site", "query-execute", Read);
    let mut held = profile(vec![
        rule(
            "allow",
            Allow,
            BoundaryScope::Global {
                pattern: CommandPattern::new("query-*").unwrap(),
            },
        ),
        rule(
            "wall",
            Block,
            BoundaryScope::Command {
                from: project("app"),
                to: project("site"),
                command: "query-execute".into(),
            },
        ),
    ]);
    assert!(allowed_by(&held, &asked).is_none());

    // Unblock: the allow underneath decides again.
    held.revoke("wall", 200).unwrap();
    assert_eq!(allowed_by(&held, &asked).as_deref(), Some("allow"));

    // Revoke the allow: back to blocked by default, with choices offered.
    held.revoke("allow", 300).unwrap();
    let BoundaryDecision::Interrupted(BoundaryInterrupt::TraversalBlocked {
        blocked_by,
        would_allow,
        ..
    }) = held.decide(&asked).unwrap()
    else {
        panic!("a revoked allow still allowed");
    };
    assert_eq!(blocked_by, None);
    assert_eq!(would_allow.len(), 5);

    assert_eq!(held.rules().len(), 2);
    assert!(held.rules().iter().all(|rule| !rule.is_live()));
    assert!(held.revoke("wall", 400).is_err());
    assert!(held.revoke("missing", 400).is_err());
    held.validate().unwrap();
}

#[test]
fn a_rule_that_makes_no_sense_cannot_enter_the_profile() {
    let mut profile = BoundaryProfile::default();
    let once = BoundaryScope::Once {
        from: project("app"),
        to: project("site"),
        command: "query-execute".into(),
        run: "run-1".into(),
    };
    let same = BoundaryScope::Project {
        from: project("app"),
        to: project("app"),
        direction: EdgeDirection::BiDirectional,
    };
    let bad_command = BoundaryScope::Command {
        from: project("app"),
        to: project("site"),
        command: "Query Execute".into(),
    };
    assert!(profile.decide_rule(rule("a", Block, once.clone())).is_err());
    assert!(profile.decide_rule(rule("b", Allow, same)).is_err());
    assert!(profile.decide_rule(rule("c", Allow, bad_command)).is_err());
    assert!(profile.decide_rule(rule("", Allow, once.clone())).is_err());
    let mut revoked = rule("d", Allow, once.clone());
    revoked.revoked_at = Some(150);
    assert!(profile.decide_rule(revoked).is_err());
    assert!(profile.rules().is_empty());

    profile.decide_rule(rule("e", Allow, once.clone())).unwrap();
    assert!(profile.decide_rule(rule("e", Allow, once)).is_err());
    assert!(profile.revoke("e", 99).is_err());

    for refused in ["", "*x", "a**", "Vector-*", "a b", &"a".repeat(129)] {
        assert!(CommandPattern::new(refused).is_err(), "{refused:?}");
    }
    for accepted in ["*", "vector-*", "query-execute", "v1.schema-read"] {
        assert!(CommandPattern::new(accepted).is_ok(), "{accepted:?}");
    }
}

#[test]
fn a_request_is_checked_before_it_is_decided() {
    let profile = BoundaryProfile::default();
    let mut bad = request("app", "site", "Query", Read);
    assert!(profile.decide(&bad).is_err());
    bad.command = "query-execute".into();
    bad.run = String::new();
    assert!(profile.decide(&bad).is_err());
    bad.run = "run-1".into();
    bad.context = "x".repeat(MAX_BOUNDARY_CONTEXT_BYTES + 1);
    assert!(profile.decide(&bad).is_err());
}

#[test]
fn a_profile_and_an_interrupt_keep_their_written_form() {
    let held = profile(vec![rule(
        "edge",
        Allow,
        BoundaryScope::Project {
            from: project("app"),
            to: project("site"),
            direction: EdgeDirection::OneDirectionalRead,
        },
    )]);
    let written = serde_json::to_string(&held).unwrap();
    assert_eq!(
        written,
        r#"{"rules":[{"id":"edge","effect":"allow","scope":{"scope":"project","from":{"namespace":"team","project":"app"},"to":{"namespace":"team","project":"site"},"direction":"one_directional_read"},"decided_by":"user:owner","decided_at":100}]}"#
    );
    let read: BoundaryProfile = serde_json::from_str(&written).unwrap();
    read.validate().unwrap();
    assert_eq!(read, held);

    let BoundaryDecision::Interrupted(interrupt) = held
        .decide(&request("site", "app", "query-execute", Read))
        .unwrap()
    else {
        panic!("a one-way edge allowed the other way");
    };
    let written = serde_json::to_value(&interrupt).unwrap();
    assert_eq!(written["interrupt"], "traversal_blocked");
    assert_eq!(written["attempted_op"], "query-execute");
    assert_eq!(written["from"]["project"], "site");
    assert_eq!(written["would_allow"][0]["scope"], "once");
    assert_eq!(
        serde_json::from_value::<BoundaryInterrupt>(written).unwrap(),
        interrupt
    );

    // A stored profile with a repeated id or an unknown field is refused.
    let twice = r#"{"rules":[{"id":"a","effect":"allow","scope":{"scope":"global","pattern":"*"},"decided_by":"u","decided_at":1},{"id":"a","effect":"allow","scope":{"scope":"global","pattern":"*"},"decided_by":"u","decided_at":1}]}"#;
    assert!(serde_json::from_str::<BoundaryProfile>(twice)
        .unwrap()
        .validate()
        .is_err());
    assert!(serde_json::from_str::<BoundaryProfile>(r#"{"rules":[],"more":1}"#).is_err());
    assert!(serde_json::from_str::<CommandPattern>(r#""Bad Pattern""#).is_err());
}
