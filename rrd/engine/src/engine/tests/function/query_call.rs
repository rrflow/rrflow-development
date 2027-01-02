//! A stored function called from a query, row by row.

use super::*;
use crate::engine::function::{reset_test_execution_count, test_execution_count};
use rrd_contract::{ExecuteQuery, QueryBudget};

#[test]
pub(super) fn a_query_calls_a_stored_function_on_each_row() {
    let (_root, engine) = isolated_engine();
    let lease = engine
        .create_session(
            &session_request(9_000, 2),
            &id("query-function-session"),
            1_000,
            "request-query-function-session",
            "operation-query-function-session",
        )
        .unwrap();
    let mut emits = javascript("emits", "(input) => input");
    emits.capabilities = BTreeSet::from([FunctionCapability::EmitEvent]);
    install(
        &engine,
        &lease,
        0,
        catalogue(
            1,
            vec![
                javascript("shout", "(input) => input.toUpperCase() + '!'"),
                javascript("join-words", "(input) => input.join(' ')"),
                javascript("fails", "(input) => { throw new Error('no') }"),
                emits,
            ],
            vec![],
        ),
        "query-call",
    );
    let transaction = engine
        .begin_transaction(
            &lease.session_id,
            &lease.token,
            &BeginTransaction {
                scope: CanonicalId::new("data").unwrap(),
                timeout_ms: 1_000,
            },
            &mutation_context(
                &id("query-function-begin"),
                "request-query-function-begin",
                "operation-query-function-begin",
            ),
            1_200,
        )
        .unwrap();
    let note = |id: &str, title: &str, stars: u64| TransactionMutation::PutRecord {
        reference: DataReference {
            kind: CanonicalId::new("note").unwrap(),
            id: CanonicalId::new(id).unwrap(),
        },
        valid_from: 20,
        valid_to: None,
        properties: BTreeMap::from([
            ("title".into(), QueryValue::String(title.into())),
            ("stars".into(), QueryValue::Unsigned(stars)),
        ]),
    };
    let mutations = vec![
        TransactionMutation::PutSchema {
            schema: DataSchema {
                revision: 1,
                migration: "install the note table".into(),
                statements:
                    "TABLE note relational (title string REQUIRED, stars unsigned REQUIRED);".into(),
            },
        },
        note("a", "alpha", 5),
        note("b", "beta", 1),
        note("c", "gamma", 3),
    ];
    engine
        .commit_transaction(
            &lease.session_id,
            &lease.token,
            &transaction.transaction_id,
            &id("query-function-commit"),
            &CommitTransaction {
                operation_sha256: rrd_contract::transaction_operation_sha256(&mutations),
                mutations,
            },
            1_200,
            "request-query-function-commit",
            "operation-query-function-commit",
        )
        .unwrap();
    let run = |text: &str, request: &str| {
        engine.execute_query(
            &lease.session_id,
            &lease.token,
            &ExecuteQuery {
                scope: format!("instance:{}", instance()),
                query: text.into(),
                parameters: BTreeMap::new(),
                budget: QueryBudget::default(),
            },
            1_300,
            request,
            "operation-query-function",
        )
    };
    reset_test_execution_count();

    // In PROJECT, with one argument and with several, and compared in WHERE.
    let result = run(
        "FROM record:note AT VALID 20 KNOWN HEAD WHERE fn:shout(title) = \"BETA!\" OR stars > 4 \
         PROJECT id, fn:shout(title) AS loud, fn:join-words(title, \"has\", stars) AS line ORDER BY id",
        "request-query-function-rows",
    )
    .unwrap();
    let rows = result
        .rows
        .iter()
        .map(|row| (row.values["loud"].clone(), row.values["line"].clone()))
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        [
            (
                QueryValue::String("ALPHA!".into()),
                QueryValue::String("alpha has 5".into())
            ),
            (
                QueryValue::String("BETA!".into()),
                QueryValue::String("beta has 1".into())
            ),
        ]
    );
    // The comparison for each of the three rows, and the two columns for the
    // two rows that are returned.
    assert_eq!(test_execution_count(), 7);
    assert!(
        result.canonical_query.contains("fn:shout(title) AS loud"),
        "{}",
        result.canonical_query
    );

    let refusal = |text: &str, request: &str| match run(text, request) {
        Err(error) => error.to_string(),
        Ok(_) => panic!("accepted: {text}"),
    };
    assert!(refusal(
        "FROM record:note AT VALID 20 KNOWN HEAD PROJECT fn:nobody(title) AS x",
        "request-query-function-unknown"
    )
    .contains("fn:nobody is not in the function catalogue"));
    // A function that may do more than return a value is not a query's to call.
    assert!(refusal(
        "FROM record:note AT VALID 20 KNOWN HEAD PROJECT fn:emits(title) AS x",
        "request-query-function-capability"
    )
    .contains("a query calls only functions with no capability"));
    // A function that fails stops the query and says which one.
    assert!(refusal(
        "FROM record:note AT VALID 20 KNOWN HEAD PROJECT fn:fails(title) AS x",
        "request-query-function-fails"
    )
    .contains("fn:fails"));
}
