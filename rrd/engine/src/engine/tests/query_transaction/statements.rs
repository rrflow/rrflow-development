//! `PUT` and `RETIRE` statements through the one transaction authority.

use super::*;

const DEFINE: &str = "BEGIN; TABLE prompt document (title string REQUIRED UNIQUE, score decimal); \
    TABLE caused graph_relation FROM prompt TO prompt (weight decimal) UNIQUE PAIR ON DELETE FROM CASCADE; COMMIT;";
const WRITE: &str = "BEGIN; PUT record prompt:p1 AT VALID 1100 (title \"one\", score 1); \
    PUT record prompt:p2 AT VALID 1100 (title \"two\"); \
    PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (weight 0.5); COMMIT;";

fn session(engine: &RrdEngine, name: &str, open: u16) -> rrd_contract::SessionLease {
    engine
        .create_session(
            &session_request(8_000, open),
            &id(name),
            1_000,
            &format!("request-{name}"),
            &format!("operation-{name}"),
        )
        .unwrap()
}

fn run(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    program: &str,
    bindings: BTreeMap<String, TransactionMutation>,
    key: &str,
    now: u64,
) -> Result<rrd_contract::QueryTransactionResult, ServiceError> {
    engine.execute_query_transaction(
        &lease.session_id,
        &lease.token,
        &program_request(program, bindings),
        &mutation_context(
            &id(&format!("statement-{key}")),
            &format!("request-statement-{key}"),
            &format!("operation-statement-{key}"),
        ),
        now,
    )
}

fn rows(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    query: &str,
    suffix: &str,
) -> Vec<BTreeMap<String, QueryValue>> {
    engine
        .execute_query(
            &lease.session_id,
            &lease.token,
            &ExecuteQuery {
                scope: format!("instance:{}", instance()),
                query: query.into(),
                parameters: BTreeMap::new(),
                budget: QueryBudget::default(),
            },
            2_000,
            &format!("request-statement-read-{suffix}"),
            &format!("operation-statement-read-{suffix}"),
        )
        .unwrap_or_else(|error| panic!("{query}: {error}"))
        .rows
        .into_iter()
        .map(|row| row.values.into_iter().collect())
        .collect()
}

fn text(value: &str) -> QueryValue {
    QueryValue::String(value.into())
}

fn relations(snapshot: &rrd_contract::DataSnapshot) -> Vec<&TransactionMutation> {
    snapshot
        .entries
        .iter()
        .map(|entry| &entry.value)
        .filter(|value| matches!(value, TransactionMutation::PutRelation { .. }))
        .collect()
}

#[test]
fn statements_define_write_relate_query_and_survive_reopen() {
    let (root, engine) = isolated_engine();
    let lease = session(&engine, "statement-flow-session", 1);
    let none = BTreeMap::new;

    // Before any schema a statement has no table to bind to, and the refusal
    // leaves the session's one lease free.
    let unbound = run(&engine, &lease, WRITE, none(), "no-schema", 1_050).unwrap_err();
    assert!(
        matches!(&unbound, ServiceError::Query(reason) if reason.contains("no schema is committed")),
        "{unbound}"
    );

    let defined = run(&engine, &lease, DEFINE, none(), "define", 1_060).unwrap();
    assert_eq!(defined.mutation_count, 1);
    let written = run(&engine, &lease, WRITE, none(), "write", 1_100).unwrap();
    assert_eq!(written.state, TransactionState::Committed);
    assert_eq!(
        written.canonical_program,
        "BEGIN; PUT record prompt:p1 AT VALID 1100 (score 1, title \"one\"); \
         PUT record prompt:p2 AT VALID 1100 (title \"two\"); \
         PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 (weight 0.5); COMMIT;"
    );
    // Every write statement is one mutation of the one commit.
    assert_eq!(written.mutation_count, 3);
    let receipt = written.commit.clone().unwrap();
    assert_eq!(receipt.mutation_count, 3);
    assert!(!receipt.idempotent_replay);

    let read = |engine: &RrdEngine, suffix: &str| {
        let mut prompts = rows(
            engine,
            &lease,
            "FROM record:prompt AT VALID 1200 KNOWN HEAD PROJECT id, title, score",
            &format!("prompts-{suffix}"),
        );
        prompts.sort_by_key(|row| format!("{:?}", row["id"]));
        assert_eq!(prompts.len(), 2, "{prompts:?}");
        assert_eq!(prompts[0]["id"], text("p1"));
        assert_eq!(prompts[0]["title"], text("one"));
        // The whole number took the field's declared type.
        assert_eq!(prompts[0]["score"], QueryValue::Decimal("1".into()));
        assert_eq!(prompts[1]["title"], text("two"));
        assert_eq!(prompts[1]["score"], QueryValue::Null);
        let reached = rows(
            engine,
            &lease,
            "FROM traverse:caused START prompt:p1 DIRECTION OUTGOING DEPTH 1 AT VALID 1200 KNOWN HEAD PROJECT node_id",
            &format!("walk-{suffix}"),
        );
        assert!(
            reached.iter().any(|row| row["node_id"] == text("p2")),
            "{reached:?}"
        );
        let stored = snapshot(engine, &lease, 1_200, &format!("statement-{suffix}"));
        assert!(
            relations(&stored).iter().any(|relation| matches!(
                relation,
                TransactionMutation::PutRelation { reference: named, from, to, properties, .. }
                    if named == &reference("caused", "c1")
                        && from == &reference("prompt", "p1")
                        && to == &reference("prompt", "p2")
                        && properties["weight"] == QueryValue::Decimal("0.5".into())
            )),
            "{stored:?}"
        );
    };
    read(&engine, "written");

    // A program that defines a table binds its own statements to it, in the
    // order written with a typed binding between them.
    let own = run(
        &engine,
        &lease,
        "BEGIN; TABLE note document (body string REQUIRED); \
         PUT record note:n1 AT VALID 1150 (body \"first\"); MUTATE $second; \
         PUT relation caused:c2 FROM prompt:p2 TO prompt:p1 AT VALID 1150; COMMIT;",
        BTreeMap::from([(
            "second".into(),
            TransactionMutation::PutRecord {
                reference: reference("note", "n2"),
                valid_from: 1_150,
                valid_to: None,
                properties: BTreeMap::from([("body".into(), text("second"))]),
            },
        )]),
        "own-schema",
        1_150,
    )
    .unwrap();
    assert_eq!(own.mutation_count, 4);
    assert_eq!(
        rows(
            &engine,
            &lease,
            "FROM record:note AT VALID 1200 KNOWN HEAD PROJECT id",
            "notes"
        )
        .len(),
        2
    );

    // A cancelled program writes nothing and lowers nothing: it names a
    // table that does not exist and still only opens and aborts its lease.
    let cancelled = run(
        &engine,
        &lease,
        "BEGIN; PUT record ghost:g1 AT VALID 1160; CANCEL;",
        none(),
        "cancel",
        1_160,
    )
    .unwrap();
    assert_eq!(cancelled.state, TransactionState::Aborted);
    assert_eq!(cancelled.mutation_count, 1);
    assert!(cancelled.commit.is_none());

    // An exact retry returns the stored receipt. It lowers nothing: the
    // catalogue has moved on, and the retry is still the same commit.
    run(
        &engine,
        &lease,
        "BEGIN; TABLE prompt document (title string REQUIRED UNIQUE, score decimal, body string); COMMIT;",
        none(),
        "widen",
        1_170,
    )
    .unwrap();
    let replay = run(&engine, &lease, WRITE, none(), "write", 1_180).unwrap();
    assert_eq!(replay.transaction_id, written.transaction_id);
    assert_eq!(replay.mutation_count, 3);
    let replayed = replay.commit.unwrap();
    assert!(replayed.idempotent_replay);
    assert_eq!(
        replayed.runtime_commit_sha256,
        receipt.runtime_commit_sha256
    );
    assert_eq!(replayed.last_runtime_cursor, receipt.last_runtime_cursor);
    // The same key with other statements is a different intent.
    assert!(matches!(
        run(
            &engine,
            &lease,
            "BEGIN; PUT record prompt:p9 AT VALID 1100 (title \"nine\"); COMMIT;",
            none(),
            "write",
            1_181,
        ),
        Err(ServiceError::IdempotencyConflict)
    ));

    drop(engine);
    let reopened = RrdEngine::open(root.path(), instance(), TOKEN_KEY).unwrap();
    read(&reopened, "reopened");
    let after = run(&reopened, &lease, WRITE, none(), "write", 1_500).unwrap();
    let after = after.commit.unwrap();
    assert!(after.idempotent_replay);
    assert_eq!(after.runtime_commit_sha256, receipt.runtime_commit_sha256);
}

/// One write path: the statements and the typed bindings they stand for are
/// the same runtime commit, digest for digest, on engines with equal history.
#[test]
fn a_statement_and_its_binding_commit_the_same_runtime_commit() {
    let record = |id: &str, properties: &[(&str, QueryValue)]| TransactionMutation::PutRecord {
        reference: reference("prompt", id),
        valid_from: 1_100,
        valid_to: None,
        properties: properties
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect(),
    };
    let first = record(
        "p1",
        &[
            ("title", text("one")),
            ("score", QueryValue::Decimal("1".into())),
        ],
    );
    let second = record("p2", &[("title", text("two"))]);
    let edge = TransactionMutation::PutRelation {
        reference: reference("caused", "c1"),
        from: reference("prompt", "p1"),
        to: reference("prompt", "p2"),
        valid_from: 1_100,
        valid_to: Some(1_900),
        properties: BTreeMap::from([("weight".into(), QueryValue::Decimal("0.5".into()))]),
    };
    let retire = TransactionMutation::RetireData {
        model: DataLogicalModel::GraphRelation,
        target: DataTarget::Reference {
            reference: reference("caused", "c1"),
        },
        effective_at: 1_200,
    };
    let statements = "BEGIN; PUT record prompt:p1 AT VALID 1100 (title \"one\", score 1); \
         PUT record prompt:p2 AT VALID 1100 (title \"two\"); \
         PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 UNTIL 1900 (weight 0.5); COMMIT;";
    let programs: [(&str, BTreeMap<String, TransactionMutation>); 3] = [
        (statements, BTreeMap::new()),
        (
            "BEGIN; MUTATE $first; MUTATE $second; MUTATE $edge; COMMIT;",
            BTreeMap::from([
                ("first".into(), first.clone()),
                ("second".into(), second.clone()),
                ("edge".into(), edge.clone()),
            ]),
        ),
        (
            "BEGIN; PUT record prompt:p1 AT VALID 1100 (score 1, title \"one\"); MUTATE $second; \
             PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 UNTIL 1900 (weight 0.5); COMMIT;",
            BTreeMap::from([("second".into(), second.clone())]),
        ),
    ];
    let retirements: [(&str, BTreeMap<String, TransactionMutation>); 3] = [
        (
            "BEGIN; RETIRE relation caused:c1 AT VALID 1200; COMMIT;",
            BTreeMap::new(),
        ),
        (
            "BEGIN; MUTATE $retire; COMMIT;",
            BTreeMap::from([("retire".into(), retire)]),
        ),
        (
            "BEGIN; RETIRE relation caused:c1 AT VALID 1200; COMMIT;",
            BTreeMap::new(),
        ),
    ];
    let mut commits = Vec::new();
    for ((program, bindings), (retirement, retire_bindings)) in programs.iter().zip(&retirements) {
        let (_root, engine) = isolated_engine();
        let lease = session(&engine, "statement-equal-session", 2);
        run(&engine, &lease, DEFINE, BTreeMap::new(), "define", 1_060).unwrap();
        let written = run(&engine, &lease, program, bindings.clone(), "write", 1_100).unwrap();
        let retired = run(
            &engine,
            &lease,
            retirement,
            retire_bindings.clone(),
            "retire",
            1_200,
        )
        .unwrap();
        assert_eq!(written.mutation_count, 3);
        commits.push((
            written.commit.unwrap().runtime_commit_sha256.unwrap(),
            retired.commit.unwrap().runtime_commit_sha256.unwrap(),
            snapshot(&engine, &lease, 1_300, "statement-equal"),
        ));
    }
    assert_eq!(commits[0], commits[1], "statements against typed bindings");
    assert_eq!(commits[0], commits[2], "statements mixed with a binding");
}

#[test]
fn statement_writes_meet_relation_rules_and_grants() {
    let (_root, engine) = isolated_engine();
    // One lease at a time: a refused program that left its lease open would
    // make every later program fail with a quota refusal.
    let lease = session(&engine, "statement-rules-session", 1);
    let none = BTreeMap::new;
    run(&engine, &lease, DEFINE, none(), "define", 1_060).unwrap();
    run(&engine, &lease, WRITE, none(), "write", 1_100).unwrap();
    let before = snapshot(&engine, &lease, 1_200, "rules-before");
    let cursor = engine.storage.runtime().cursor().unwrap();

    // The commit path keeps every rule it holds for a typed binding.
    for (key, program, says) in [
        (
            "pair",
            "BEGIN; PUT relation caused:c2 FROM prompt:p1 TO prompt:p2 AT VALID 1150; COMMIT;",
            "",
        ),
        (
            "unique",
            "BEGIN; PUT record prompt:p3 AT VALID 1150 (title \"one\"); COMMIT;",
            "",
        ),
        (
            "required",
            "BEGIN; PUT record prompt:p3 AT VALID 1150 (score 2); COMMIT;",
            "",
        ),
        (
            "endpoint",
            "BEGIN; PUT relation caused:c3 FROM prompt:p1 TO prompt:missing AT VALID 1150; COMMIT;",
            "",
        ),
        // Binding refusals name the table or the field.
        (
            "table",
            "BEGIN; PUT record ghost:g1 AT VALID 1150; COMMIT;",
            "table ghost is not defined",
        ),
        (
            "family",
            "BEGIN; RETIRE record caused:c1 AT VALID 1150; COMMIT;",
            "table caused has model graph_relation and is not a record table",
        ),
        (
            "field",
            "BEGIN; PUT record prompt:p3 AT VALID 1150 (title \"three\", colour \"red\"); COMMIT;",
            "table prompt declares no field \"colour\"",
        ),
        (
            "type",
            "BEGIN; PUT record prompt:p3 AT VALID 1150 (title \"three\", score \"high\"); COMMIT;",
            "field \"score\" of table prompt is decimal, not string",
        ),
        (
            "engine",
            "BEGIN; PUT record rrflow-seat:s1 AT VALID 1150; COMMIT;",
            "table rrflow-seat belongs to the engine",
        ),
    ] {
        let refused = run(&engine, &lease, program, none(), key, 1_150).unwrap_err();
        assert!(
            !matches!(refused, ServiceError::TransactionQuota),
            "{key}: an earlier refusal left its lease open"
        );
        assert!(
            refused.to_string().contains(says),
            "{key}: {refused} does not say {says:?}"
        );
        assert_eq!(engine.storage.runtime().cursor().unwrap(), cursor, "{key}");
        // A refused program is refused again under the same key, and writes
        // nothing the second time either.
        assert!(run(&engine, &lease, program, none(), key, 1_151).is_err());
    }
    assert_eq!(snapshot(&engine, &lease, 1_200, "rules-refused"), before);
    assert_eq!(relations(&before).len(), 1);

    // Retiring the record a relation starts from retires the relation, as
    // its table's ON DELETE FROM CASCADE says.
    let retired = run(
        &engine,
        &lease,
        "BEGIN; RETIRE record prompt:p1 AT VALID 1300; COMMIT;",
        none(),
        "cascade",
        1_300,
    )
    .unwrap();
    assert_eq!(retired.mutation_count, 1);
    let after = snapshot(&engine, &lease, 1_400, "rules-cascaded");
    assert!(relations(&after).is_empty(), "{after:?}");
    assert_eq!(after.entries.len(), 1);
    assert_eq!(
        relations(&snapshot(&engine, &lease, 1_250, "rules-history")).len(),
        1
    );
}

/// S2: a principal that may begin but not commit is refused before its
/// statements are bound, so it learns no table or field name and holds no
/// lease.
#[test]
fn a_begin_only_principal_learns_nothing_from_a_statement() {
    let (_root, engine) = isolated_engine();
    let owner = session(&engine, "statement-owner-session", 1);
    run(&engine, &owner, DEFINE, BTreeMap::new(), "define", 1_060).unwrap();

    let principal_id = CanonicalId::new("statement-begin-only").unwrap();
    let resource = ResourcePath {
        segments: vec![ResourceId::new(ResourceKind::Instance, instance().as_str()).unwrap()],
    };
    let grant = |action| ResourceGrant {
        action,
        resource_prefix: resource.clone(),
        data_policy: None,
    };
    SecurityRepository::new(&engine.storage, instance())
        .initialize(
            SecurityState {
                format_version: rrflow_security::SECURITY_FORMAT,
                revision: 1,
                principals: [(
                    principal_id.clone(),
                    Principal {
                        id: principal_id.clone(),
                        kind: PrincipalKind::Service,
                        credential_sha256: digest::sha256_hex(b"statement-key"),
                        credential_revision: 1,
                        not_before_unix_ms: 1,
                        expires_at_unix_ms: u64::MAX,
                        disabled: false,
                        role_ids: Default::default(),
                        grants: vec![
                            grant(SecurityAction::SessionCreate),
                            grant(SecurityAction::TransactionBegin),
                            grant(SecurityAction::TransactionAbort),
                        ],
                    },
                )]
                .into_iter()
                .collect(),
                roles: Default::default(),
                identity_bindings: Default::default(),
                jwt_issuers: Default::default(),
            },
            1,
            "statement-security",
            "request-statement-security",
            "operation-statement-security",
        )
        .unwrap();
    let lease = engine
        .create_authenticated_session(
            &principal_id,
            b"statement-key",
            &session_request(5_000, 1),
            &id("statement-begin-only-session"),
            1_000,
            "request-statement-begin-only-session",
            "operation-statement-begin-only-session",
        )
        .unwrap();
    let cursor = engine.storage.runtime().cursor().unwrap();
    for (key, program) in [
        // Each of these is a binding refusal for a principal that may commit.
        (
            "ghost",
            "BEGIN; PUT record ghost:g1 AT VALID 1100 (secret 1); COMMIT;",
        ),
        (
            "field",
            "BEGIN; PUT record prompt:p1 AT VALID 1100 (title \"one\", colour \"red\"); COMMIT;",
        ),
        (
            "type",
            "BEGIN; PUT record prompt:p1 AT VALID 1100 (title 7); COMMIT;",
        ),
        (
            "retire",
            "BEGIN; RETIRE relation prompt:p1 AT VALID 1100; COMMIT;",
        ),
        // And this one would commit.
        (
            "valid",
            "BEGIN; PUT record prompt:p1 AT VALID 1100 (title \"one\"); COMMIT;",
        ),
    ] {
        let denied = run(&engine, &lease, program, BTreeMap::new(), key, 1_100).unwrap_err();
        assert!(
            matches!(denied, ServiceError::PermissionDenied),
            "{key}: {denied}"
        );
        let said = denied.to_string();
        for name in ["ghost", "prompt", "secret", "colour", "title", "document"] {
            assert!(!said.contains(name), "{key}: {said} names {name}");
        }
        assert_eq!(engine.storage.runtime().cursor().unwrap(), cursor, "{key}");
    }
    // No denied program recorded a lease: the session's one lease is free.
    // A program that cancels lowers no statement, so the same principal may
    // open and abort one, and learns nothing from it either.
    let cancelled = run(
        &engine,
        &lease,
        "BEGIN; PUT record ghost:g1 AT VALID 1100 (secret 1); CANCEL;",
        BTreeMap::new(),
        "cancel",
        1_100,
    )
    .unwrap();
    assert_eq!(cancelled.state, TransactionState::Aborted);
    assert_eq!(engine.storage.runtime().cursor().unwrap(), cursor);
}

/// A session of a principal that holds exactly `actions` on the instance.
fn granted_session(
    engine: &RrdEngine,
    name: &str,
    actions: &[SecurityAction],
) -> rrd_contract::SessionLease {
    let principal_id = CanonicalId::new(name).unwrap();
    let resource = ResourcePath {
        segments: vec![ResourceId::new(ResourceKind::Instance, instance().as_str()).unwrap()],
    };
    SecurityRepository::new(&engine.storage, instance())
        .initialize(
            SecurityState {
                format_version: rrflow_security::SECURITY_FORMAT,
                revision: 1,
                principals: [(
                    principal_id.clone(),
                    Principal {
                        id: principal_id.clone(),
                        kind: PrincipalKind::Service,
                        credential_sha256: digest::sha256_hex(name.as_bytes()),
                        credential_revision: 1,
                        not_before_unix_ms: 1,
                        expires_at_unix_ms: u64::MAX,
                        disabled: false,
                        role_ids: Default::default(),
                        grants: actions
                            .iter()
                            .map(|action| ResourceGrant {
                                action: *action,
                                resource_prefix: resource.clone(),
                                data_policy: None,
                            })
                            .collect(),
                    },
                )]
                .into_iter()
                .collect(),
                roles: Default::default(),
                identity_bindings: Default::default(),
                jwt_issuers: Default::default(),
            },
            1,
            &format!("{name}-security"),
            &format!("request-{name}-security"),
            &format!("operation-{name}-security"),
        )
        .unwrap();
    engine
        .create_authenticated_session(
            &principal_id,
            name.as_bytes(),
            &session_request(5_000, 1),
            &id(&format!("{name}-session")),
            1_000,
            &format!("request-{name}-session"),
            &format!("operation-{name}-session"),
        )
        .unwrap()
}

/// A relation statement reaches no engine-owned record through an end it
/// names: the ends pass the allow-list the written table passes.
#[test]
fn a_relation_statement_refuses_an_engine_owned_endpoint() {
    let (_root, engine) = isolated_engine();
    let lease = session(&engine, "statement-endpoint-session", 1);
    run(
        &engine,
        &lease,
        "BEGIN; TABLE prompt document SCHEMALESS; TABLE rrflow-seat document SCHEMALESS; \
         TABLE job lifecycle_record; \
         TABLE holds graph_relation FROM prompt|rrflow-seat|job TO prompt|rrflow-seat|job; \
         PUT record prompt:p1 AT VALID 1100; MUTATE $seat; MUTATE $job; COMMIT;",
        BTreeMap::from([
            (
                "seat".into(),
                TransactionMutation::PutRecord {
                    reference: reference("rrflow-seat", "s1"),
                    valid_from: 1_100,
                    valid_to: None,
                    properties: BTreeMap::new(),
                },
            ),
            (
                "job".into(),
                TransactionMutation::PutRecord {
                    reference: reference("job", "j1"),
                    valid_from: 1_100,
                    valid_to: None,
                    properties: BTreeMap::new(),
                },
            ),
        ]),
        "endpoint-define",
        1_100,
    )
    .unwrap();
    let before = snapshot(&engine, &lease, 1_200, "endpoint-before");
    let cursor = engine.storage.runtime().cursor().unwrap();
    for (key, program, says) in [
        (
            "to",
            "BEGIN; PUT relation holds:h1 FROM prompt:p1 TO rrflow-seat:s1 AT VALID 1150; COMMIT;",
            "table rrflow-seat belongs to the engine",
        ),
        (
            "from",
            "BEGIN; PUT relation holds:h1 FROM rrflow-seat:s1 TO prompt:p1 AT VALID 1150; COMMIT;",
            "table rrflow-seat belongs to the engine",
        ),
        (
            "absent",
            "BEGIN; PUT relation holds:h1 FROM prompt:p1 TO rrflow-absent:x AT VALID 1150; COMMIT;",
            "table rrflow-absent belongs to the engine",
        ),
        (
            "model",
            "BEGIN; PUT relation holds:h1 FROM prompt:p1 TO job:j1 AT VALID 1150; COMMIT;",
            "table job has model lifecycle_record, which the engine writes",
        ),
    ] {
        let refused = run(&engine, &lease, program, BTreeMap::new(), key, 1_150).unwrap_err();
        assert!(
            matches!(&refused, ServiceError::Query(reason) if reason.contains(says)),
            "{key}: {refused} does not say {says:?}"
        );
        assert_eq!(engine.storage.runtime().cursor().unwrap(), cursor, "{key}");
    }
    assert_eq!(snapshot(&engine, &lease, 1_200, "endpoint-refused"), before);
    assert!(relations(&before).is_empty());
    // The session's one lease is free, and a project end is still written.
    let written = run(
        &engine,
        &lease,
        "BEGIN; PUT relation holds:h1 FROM prompt:p1 TO prompt:p1 AT VALID 1150; COMMIT;",
        BTreeMap::new(),
        "project-end",
        1_150,
    )
    .unwrap();
    assert_eq!(written.mutation_count, 1);
}

/// A program of typed bindings alone needs what it needed before write
/// statements: begin to open its lease, commit asked for only at commit.
#[test]
fn a_program_of_bindings_alone_needs_the_grants_it_needed_before() {
    let claim = || {
        program_request(
            "BEGIN; MUTATE $claim; COMMIT;",
            BTreeMap::from([(
                "claim".into(),
                TransactionMutation::AssertClaim {
                    subject: CanonicalId::new("document-alpha").unwrap(),
                    predicate: CanonicalId::new("state").unwrap(),
                    object: "ready".into(),
                    valid_from: 1_100,
                    tx_time: 1_100,
                    producer: CanonicalId::new("statement-grants-test").unwrap(),
                    confidence: None,
                },
            )]),
        )
    };
    let context = mutation_context(
        &id("bindings-alone"),
        "request-bindings-alone",
        "operation-bindings-alone",
    );

    let (_root, engine) = isolated_engine();
    let lease = granted_session(
        &engine,
        "bindings-begin-commit",
        &[
            SecurityAction::SessionCreate,
            SecurityAction::TransactionBegin,
            SecurityAction::TransactionCommit,
        ],
    );
    let committed = engine
        .execute_query_transaction(&lease.session_id, &lease.token, &claim(), &context, 1_100)
        .unwrap();
    assert_eq!(committed.state, TransactionState::Committed);
    assert_eq!(committed.mutation_count, 1);

    // Begin alone: the lease is opened and recorded, and the refusal comes
    // from the commit, as it did before. Were commit asked for at begin, no
    // lease would exist and the session's one slot would be free.
    let (_root, engine) = isolated_engine();
    let lease = granted_session(
        &engine,
        "bindings-begin-only",
        &[
            SecurityAction::SessionCreate,
            SecurityAction::TransactionBegin,
        ],
    );
    let cursor = engine.storage.runtime().cursor().unwrap();
    let denied = engine.execute_query_transaction(
        &lease.session_id,
        &lease.token,
        &claim(),
        &context,
        1_100,
    );
    assert!(
        matches!(denied, Err(ServiceError::PermissionDenied)),
        "{denied:?}"
    );
    assert_eq!(engine.storage.runtime().cursor().unwrap(), cursor);
    let second = engine.begin_transaction(
        &lease.session_id,
        &lease.token,
        &BeginTransaction {
            scope: CanonicalId::new("data").unwrap(),
            timeout_ms: 1_000,
        },
        &mutation_context(
            &id("bindings-alone-second"),
            "request-bindings-alone-second",
            "operation-bindings-alone-second",
        ),
        1_101,
    );
    assert!(
        matches!(second, Err(ServiceError::TransactionQuota)),
        "{second:?}"
    );
}
