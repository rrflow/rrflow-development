//! Stored parameters through the engine: written by a schema statement in a
//! transaction, listed and read by queries, with any value a caller sends.

use super::*;
use rrd_contract::{DataReference, DataSchema, ExecuteQuery, QueryBudget, QueryValue};
use std::collections::BTreeMap;

#[test]
fn a_stored_parameter_is_written_listed_and_read_and_a_caller_sends_any_value() {
    let (_root, engine) = isolated_engine();
    let lease = engine
        .create_session(
            &session_request(9_000, 2),
            &id("parameter-session"),
            1_000,
            "request-parameter-session",
            "operation-parameter-session",
        )
        .unwrap();
    let commit = |revision: u64, statements: &str, records: Vec<TransactionMutation>, at: u64| {
        let transaction = engine
            .begin_transaction(
                &lease.session_id,
                &lease.token,
                &BeginTransaction {
                    scope: CanonicalId::new("data").unwrap(),
                    timeout_ms: 1_000,
                },
                &mutation_context(
                    &id(&format!("parameter-begin-{revision}")),
                    &format!("request-parameter-begin-{revision}"),
                    &format!("operation-parameter-begin-{revision}"),
                ),
                at,
            )
            .unwrap();
        let mut mutations = vec![TransactionMutation::PutSchema {
            schema: DataSchema {
                revision,
                migration: format!("parameters, revision {revision}"),
                statements: statements.into(),
            },
        }];
        mutations.extend(records);
        engine
            .commit_transaction(
                &lease.session_id,
                &lease.token,
                &transaction.transaction_id,
                &id(&format!("parameter-commit-{revision}")),
                &CommitTransaction {
                    operation_sha256: rrd_contract::transaction_operation_sha256(&mutations),
                    mutations,
                },
                at,
                &format!("request-parameter-commit-{revision}"),
                &format!("operation-parameter-commit-{revision}"),
            )
            .unwrap();
    };
    let note = |id: &str, team: &str, stars: u64| TransactionMutation::PutRecord {
        reference: DataReference {
            kind: CanonicalId::new("note").unwrap(),
            id: CanonicalId::new(id).unwrap(),
        },
        valid_from: 20,
        valid_to: None,
        properties: BTreeMap::from([
            ("team".into(), QueryValue::String(team.into())),
            ("stars".into(), QueryValue::Unsigned(stars)),
        ]),
    };
    const TABLE: &str = "TABLE note relational (team string REQUIRED, stars unsigned REQUIRED);\n";
    commit(
        1,
        &format!("{TABLE}PARAM teams VALUE (\"red\", \"blue\");\nPARAM least VALUE 2 DESCRIPTION \"Fewest stars shown\";\n"),
        vec![note("a", "red", 5), note("b", "blue", 1), note("c", "green", 3)],
        1_200,
    );
    let run = |text: &str, parameters: BTreeMap<String, QueryValue>, request: &str| {
        engine.execute_query(
            &lease.session_id,
            &lease.token,
            &ExecuteQuery {
                scope: format!("instance:{}", instance()),
                query: text.into(),
                parameters,
                budget: QueryBudget::default(),
            },
            1_300,
            request,
            "operation-parameter-query",
        )
    };
    let ids = |result: &rrd_contract::QueryResult| {
        result
            .rows
            .iter()
            .map(|row| row.values["id"].clone())
            .collect::<Vec<_>>()
    };
    let text = "FROM record:note AT VALID 20 KNOWN HEAD WHERE team IN ($teams) AND stars >= $least PROJECT id ORDER BY id";

    // Both names come from the schema.
    let stored = run(text, BTreeMap::new(), "request-parameter-stored").unwrap();
    assert_eq!(ids(&stored), [QueryValue::String("a".into())]);
    // The caller's list, with the stored number: a list is a value now.
    let sent = run(
        text,
        BTreeMap::from([(
            "teams".into(),
            QueryValue::List(vec![
                QueryValue::String("green".into()),
                QueryValue::String("red".into()),
            ]),
        )]),
        "request-parameter-sent",
    )
    .unwrap();
    assert_eq!(
        ids(&sent),
        [
            QueryValue::String("a".into()),
            QueryValue::String("c".into())
        ]
    );
    // A map and a decimal are values too.
    let mixed = run(
        "FROM record:note AT VALID 20 KNOWN HEAD WHERE $half < stars AND length($shape) = 2 PROJECT id ORDER BY id",
        BTreeMap::from([
            ("half".into(), QueryValue::Decimal("2.5".into())),
            (
                "shape".into(),
                QueryValue::Map(BTreeMap::from([
                    ("w".into(), QueryValue::Unsigned(1)),
                    ("h".into(), QueryValue::Unsigned(2)),
                ])),
            ),
        ]),
        "request-parameter-mixed",
    )
    .unwrap();
    assert_eq!(
        ids(&mixed),
        [
            QueryValue::String("a".into()),
            QueryValue::String("c".into())
        ]
    );
    // Nesting has a bound.
    let mut deep = QueryValue::Unsigned(1);
    for _ in 0..9 {
        deep = QueryValue::List(vec![deep]);
    }
    assert!(run(
        text,
        BTreeMap::from([("teams".into(), deep)]),
        "request-parameter-deep"
    )
    .unwrap_err()
    .to_string()
    .contains("nest at most 8 deep"));

    // The schema lists them, with the statement that writes each.
    let listed = run(
        "FROM schema:parameter AT VALID 20 KNOWN HEAD PROJECT parameter, value, value_type, description, statement ORDER BY parameter",
        BTreeMap::new(),
        "request-parameter-list",
    )
    .unwrap();
    assert_eq!(listed.rows.len(), 2);
    assert_eq!(
        listed.rows[0].values["parameter"],
        QueryValue::String("least".into())
    );
    assert_eq!(listed.rows[0].values["value"], QueryValue::Unsigned(2));
    assert_eq!(
        listed.rows[0].values["description"],
        QueryValue::String("Fewest stars shown".into())
    );
    assert_eq!(
        listed.rows[1].values["value"],
        QueryValue::List(vec![
            QueryValue::String("red".into()),
            QueryValue::String("blue".into())
        ])
    );
    assert_eq!(
        listed.rows[1].values["statement"],
        QueryValue::String("PARAM teams VALUE (\"red\", \"blue\");\n".into())
    );

    // The next schema revision changes one and leaves the other out.
    commit(
        2,
        &format!("{TABLE}PARAM least VALUE 4;\n"),
        Vec::new(),
        1_400,
    );
    let after = run(
        "FROM record:note AT VALID 20 KNOWN HEAD WHERE stars >= $least PROJECT id",
        BTreeMap::new(),
        "request-parameter-after",
    )
    .unwrap();
    assert_eq!(ids(&after), [QueryValue::String("a".into())]);
    assert!(run(text, BTreeMap::new(), "request-parameter-gone")
        .unwrap_err()
        .to_string()
        .contains("missing query parameter $teams"));
}
