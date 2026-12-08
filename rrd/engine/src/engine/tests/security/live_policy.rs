//! A live query takes its grant's data policy, on the first page, in later
//! deltas and through a durable subscription (POAM-097).

use super::*;
use rrd_contract::{
    LiveQueryDeltaResult, OpenSubscription, PollLiveQuery, SubscriptionDelivery, SubscriptionPoll,
    SubscriptionResume, SubscriptionStream,
};
use rrflow_core::{
    RuntimeCommit, RuntimeLogicalModel, RuntimeMutation, RuntimeProperties, RuntimePropertySchema,
    RuntimeRecord, RuntimeRecordSchema, RuntimeRef, RuntimeSchemaRegistry, RuntimeType,
    RuntimeValueType, ScopeId,
};
use rrflow_kv::Repositories;

const LIVE: &str = "FROM record:document AT VALID 100 KNOWN HEAD PROJECT *";

fn scope() -> ScopeId {
    ScopeId::new(format!("instance:{}", instance())).unwrap()
}

fn document(
    id: &str,
    tenant: &str,
    classification: &str,
    body: &str,
    secret: &str,
) -> RuntimeMutation {
    let text = |value: &str| RuntimeValue::String(value.into());
    RuntimeMutation::Record {
        record: RuntimeRecord {
            reference: RuntimeRef::new("document", id).unwrap(),
            valid_from: 10,
            valid_to: None,
            properties: RuntimeProperties::from([
                ("body".into(), text(body)),
                ("classification".into(), text(classification)),
                ("secret".into(), text(secret)),
                ("tenant_id".into(), text(tenant)),
            ]),
        },
    }
}

fn commit(engine: &RrdEngine, at: u64, mutations: Vec<RuntimeMutation>) -> u64 {
    let runtime = engine.storage.runtime();
    runtime
        .commit(&RuntimeCommit {
            scope: scope(),
            at,
            actor: "live-policy-test".into(),
            expected_cursor: runtime.cursor().unwrap(),
            mutations,
        })
        .unwrap();
    runtime.cursor().unwrap()
}

/// Commits the fixture, then turns security on with one principal whose live
/// poll admits tenant alpha's public rows and the `body` and `id` fields.
fn secured_fixture(engine: &RrdEngine) -> (rrd_contract::SessionLease, u64) {
    let mut registry = RuntimeSchemaRegistry::empty(1, "live policy fixture");
    let text = || RuntimePropertySchema::required(RuntimeValueType::String);
    registry
        .define_record_table(
            RuntimeType::new("document").unwrap(),
            RuntimeLogicalModel::Relational,
            RuntimeRecordSchema {
                properties: BTreeMap::from([
                    ("body".into(), text()),
                    ("classification".into(), text()),
                    ("secret".into(), text()),
                    ("tenant_id".into(), text()),
                ]),
                ..RuntimeRecordSchema::default()
            },
        )
        .unwrap();
    let cursor = commit(
        engine,
        10,
        vec![
            RuntimeMutation::Schema { registry },
            document("alpha-public", "tenant-alpha", "public", "visible", "s1"),
            document("alpha-private", "tenant-alpha", "private", "hidden", "s2"),
            document("beta-public", "tenant-beta", "public", "other", "s3"),
        ],
    );
    let resource = ResourcePath {
        segments: vec![ResourceId::new(ResourceKind::Instance, instance().as_str()).unwrap()],
    };
    let policy = DataPolicy {
        tenant: Some(PolicyPredicate {
            field: "tenant_id".into(),
            value: RuntimeValue::String("tenant-alpha".into()),
        }),
        rows: vec![PolicyPredicate {
            field: "classification".into(),
            value: RuntimeValue::String("public".into()),
        }],
        allowed_fields: Some(BTreeSet::from(["body".into(), "id".into()])),
    };
    let grant = |action, data_policy: Option<DataPolicy>| ResourceGrant {
        action,
        resource_prefix: resource.clone(),
        data_policy,
    };
    let principal_id = CanonicalId::new("live-reader").unwrap();
    let principal = Principal {
        id: principal_id.clone(),
        kind: PrincipalKind::Service,
        credential_sha256: digest::sha256_hex(b"live-reader-key"),
        credential_revision: 1,
        not_before_unix_ms: 1,
        expires_at_unix_ms: u64::MAX,
        disabled: false,
        role_ids: BTreeSet::new(),
        grants: vec![
            grant(SecurityAction::SessionCreate, None),
            grant(SecurityAction::SubscriptionOpen, None),
            grant(SecurityAction::SubscriptionConnect, None),
            grant(SecurityAction::QueryLivePoll, Some(policy.clone())),
            grant(SecurityAction::ChangefeedFollow, Some(policy)),
        ],
    };
    SecurityRepository::new(&engine.storage, instance())
        .initialize(
            SecurityState {
                format_version: rrflow_security::SECURITY_FORMAT,
                revision: 1,
                principals: BTreeMap::from([(principal_id.clone(), principal)]),
                roles: BTreeMap::new(),
                identity_bindings: BTreeMap::new(),
                jwt_issuers: BTreeMap::new(),
            },
            1,
            "live-policy-test",
            "request-live-policy-bootstrap",
            "operation-live-policy-bootstrap",
        )
        .unwrap();
    let lease = engine
        .create_authenticated_session(
            &principal_id,
            b"live-reader-key",
            &session_request(9_000, 2),
            &id("live-reader-session"),
            100,
            "request-live-reader-session",
            "operation-live-reader-session",
        )
        .unwrap();
    (lease, cursor)
}

fn poll(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    query: &str,
    after_cursor: u64,
) -> std::result::Result<LiveQueryDeltaResult, ServiceError> {
    engine.poll_live_query(
        &lease.session_id,
        &lease.token,
        &PollLiveQuery {
            scope: format!("instance:{}", instance()),
            query: query.into(),
            parameters: BTreeMap::new(),
            after_cursor,
            result_identity_version: (after_cursor > 0)
                .then_some(rrflow_core::result_identity::RESULT_IDENTITY_VERSION),
            budget: QueryBudget::default(),
            max_delta_rows: 16,
            wait_timeout_ms: 0,
        },
        200,
        "request-live-policy-poll",
        "operation-live-policy-poll",
    )
}

fn fields(row: &rrd_contract::QueryRowSnapshot) -> BTreeSet<&str> {
    row.values.keys().map(String::as_str).collect()
}

#[test]
fn a_live_poll_holds_only_the_rows_and_fields_its_policy_admits() {
    let (_root, engine) = isolated_engine();
    let (lease, first) = secured_fixture(&engine);
    let page = poll(&engine, &lease, LIVE, 0).unwrap();
    assert_eq!(page.added.len(), 1);
    assert_eq!(page.added[0].identity, "record:document:alpha-public");
    assert_eq!(fields(&page.added[0]), BTreeSet::from(["body", "id"]));

    // A change to a hidden field, or to rows outside the policy, is no change.
    let hidden = commit(
        &engine,
        20,
        vec![
            document(
                "alpha-public",
                "tenant-alpha",
                "public",
                "visible",
                "s1-changed",
            ),
            document(
                "alpha-private",
                "tenant-alpha",
                "private",
                "hidden-changed",
                "s2",
            ),
            document("beta-new", "tenant-beta", "public", "other", "s4"),
        ],
    );
    let delta = poll(&engine, &lease, LIVE, first).unwrap();
    assert_eq!(delta.through_cursor, hidden);
    assert!(delta.added.is_empty() && delta.updated.is_empty() && delta.removed.is_empty());

    // Visible changes arrive with the allowed fields only.
    let visible = commit(
        &engine,
        30,
        vec![
            document(
                "alpha-public",
                "tenant-alpha",
                "public",
                "edited",
                "s1-changed",
            ),
            document("alpha-new", "tenant-alpha", "public", "fresh", "s5"),
        ],
    );
    let delta = poll(&engine, &lease, LIVE, hidden).unwrap();
    assert_eq!(delta.through_cursor, visible);
    assert_eq!(delta.added.len(), 1);
    assert_eq!(delta.added[0].identity, "record:document:alpha-new");
    assert_eq!(fields(&delta.added[0]), BTreeSet::from(["body", "id"]));
    assert_eq!(delta.updated.len(), 1);
    assert_eq!(
        fields(&delta.updated[0].after),
        BTreeSet::from(["body", "id"])
    );
    assert_eq!(
        delta.updated[0].after.values["body"],
        QueryValue::String("edited".into())
    );

    // A row the policy stops admitting leaves the result.
    let reclassified = commit(
        &engine,
        40,
        vec![document(
            "alpha-new",
            "tenant-alpha",
            "private",
            "fresh",
            "s5",
        )],
    );
    let delta = poll(&engine, &lease, LIVE, visible).unwrap();
    assert_eq!(delta.through_cursor, reclassified);
    assert_eq!(delta.removed.len(), 1);
    assert_eq!(delta.removed[0].identity, "record:document:alpha-new");

    // Filtering, sorting or projecting a hidden field would reveal it.
    for query in [
        "FROM record:document AT VALID 100 KNOWN HEAD WHERE secret = \"s1\" PROJECT id",
        "FROM record:document AT VALID 100 KNOWN HEAD PROJECT id ORDER BY secret",
        "FROM record:document AT VALID 100 KNOWN HEAD PROJECT id, secret",
    ] {
        assert!(
            matches!(
                poll(&engine, &lease, query, 0),
                Err(ServiceError::PermissionDenied)
            ),
            "{query}"
        );
    }
}

#[test]
fn a_live_subscription_takes_its_policy_and_a_changefeed_still_refuses_one() {
    let (_root, engine) = isolated_engine();
    let (lease, first) = secured_fixture(&engine);
    let open = |subscription: &str, stream: SubscriptionStream, after_cursor: u64| {
        engine.open_subscription(
            &lease.session_id,
            &lease.token,
            &id(&format!("{subscription}-open")),
            &OpenSubscription {
                subscription_id: id(subscription),
                stream,
                after_cursor,
                batch_size: 8,
                max_in_flight: 1,
                retention_cursor_window: 128,
                lease_ms: 5_000,
                heartbeat_interval_ms: 100,
            },
            300,
            &format!("request-{subscription}-open"),
            &format!("operation-{subscription}-open"),
        )
    };
    let live = |query: &str| SubscriptionStream::LiveQuery {
        scope: format!("instance:{}", instance()),
        query: query.into(),
        parameters: BTreeMap::new(),
        budget: QueryBudget::default(),
        max_delta_rows: 16,
        result_identity_version: Some(rrflow_core::result_identity::RESULT_IDENTITY_VERSION),
    };
    // A changefeed cannot withhold rows or fields, so its policy refuses it.
    assert!(matches!(
        open(
            "changefeed",
            SubscriptionStream::Changefeed {
                scope: format!("instance:{}", instance()),
            },
            first,
        ),
        Err(ServiceError::PermissionDenied)
    ));
    // A query the policy refuses fails when it is opened, not at delivery.
    assert!(matches!(
        open(
            "hidden-filter",
            live("FROM record:document AT VALID 100 KNOWN HEAD WHERE secret = \"s1\" PROJECT id"),
            first,
        ),
        Err(ServiceError::PermissionDenied)
    ));
    let opened = open("allowed", live(LIVE), first).unwrap();
    commit(
        &engine,
        20,
        vec![
            document(
                "alpha-public",
                "tenant-alpha",
                "public",
                "edited",
                "s1-changed",
            ),
            document("beta-new", "tenant-beta", "public", "other", "s4"),
        ],
    );
    let connected = engine
        .connect_subscription(
            &lease.session_id,
            &lease.token,
            &SubscriptionResume::from_snapshot(&opened.subscription),
            310,
            "request-allowed-connect",
            "operation-allowed-connect",
        )
        .unwrap();
    let frame = engine
        .next_subscription_delivery(
            &lease.session_id,
            &lease.token,
            &id("allowed"),
            connected.connection_generation,
            320,
            "request-allowed-next",
            "operation-allowed-next",
        )
        .unwrap();
    let SubscriptionPoll::Delivery { batch } = frame else {
        panic!("expected a delivery, got {frame:?}")
    };
    let SubscriptionDelivery::LiveQuery { delta } = batch.delivery else {
        panic!("expected a live query delivery")
    };
    assert!(delta.added.is_empty() && delta.removed.is_empty());
    assert_eq!(delta.updated.len(), 1);
    assert_eq!(
        delta.updated[0].after.identity,
        "record:document:alpha-public"
    );
    assert_eq!(
        fields(&delta.updated[0].after),
        BTreeSet::from(["body", "id"])
    );
}
