//! rrflowQL's NEAREST ranking through the engine: it runs as a query, needs
//! the vector-search grant, and needs a field policy to name its distance.

use super::*;
use rrd_contract::ExecuteQuery;
use rrflow_security::DataPolicy;

const NEAREST: &str =
    "FROM vector:embedding AT VALID 1 KNOWN HEAD NEAREST TO $q PROJECT id, _distance LIMIT 2";
/// Ranks without naming the distance: only the policy rule refuses these.
const NEAREST_UNNAMED: [&str; 2] = [
    "FROM vector:embedding AT VALID 1 KNOWN HEAD NEAREST TO $q PROJECT id LIMIT 2",
    "FROM vector:embedding AT VALID 1 KNOWN HEAD NEAREST TO $q LIMIT 2",
];
const PLAIN: &str = "FROM vector:embedding AT VALID 1 KNOWN HEAD PROJECT id";
/// A hybrid ranking by the words of a field the distance-only policy hides.
const HYBRID: &str = "FROM vector:embedding AT VALID 1 KNOWN HEAD NEAREST TO $q FUSE subject_kind MATCH \"document\" PROJECT id, _distance LIMIT 2";

/// Three documents at known cosine distances from [1, 0]: 0, 0.4 and 1.
fn commit_fixture(engine: &RrdEngine) -> rrd_contract::SessionLease {
    let lease = engine
        .create_session(
            &session_request(9_000, 4),
            &id("nearest-session"),
            100,
            "request-nearest-session",
            "operation-nearest-session",
        )
        .unwrap();
    ensure_documents_memory_tier(
        engine,
        &lease,
        VectorMemoryTier::Cached,
        "nearest-collection",
        200,
    );
    commit_vectors(
        engine,
        &lease,
        300,
        vec![
            TransactionMutation::PutSchema {
                registry: vector_fixture_schema(
                    "install nearest query fixture schema",
                    DataRecordSchema {
                        allow_additional_properties: true,
                        ..DataRecordSchema::default()
                    },
                ),
            },
            document_mutation("a", "alpha"),
            document_mutation("b", "beta"),
            document_mutation("c", "gamma"),
            vector_mutation("a", vec![1.0, 0.0]),
            vector_mutation("b", vec![0.6, 0.8]),
            vector_mutation("c", vec![0.0, 1.0]),
        ],
    );
    lease
}

fn run(
    engine: &RrdEngine,
    lease: &rrd_contract::SessionLease,
    text: &str,
    request: &str,
) -> std::result::Result<rrd_contract::QueryResult, ServiceError> {
    engine.execute_query(
        &lease.session_id,
        &lease.token,
        &ExecuteQuery {
            scope: format!("instance:{}", instance()),
            query: text.into(),
            parameters: BTreeMap::from([(
                "q".into(),
                QueryValue::List(vec![QueryValue::Integer(1), QueryValue::Integer(0)]),
            )]),
            budget: QueryBudget::default(),
        },
        500,
        request,
        "operation-nearest-query",
    )
}

fn identities(result: &rrd_contract::QueryResult) -> Vec<&str> {
    result
        .rows
        .iter()
        .map(|row| row.identity.as_str())
        .collect()
}

#[test]
fn nearest_ranks_through_the_engine_query_path() {
    let (_root, engine) = isolated_engine();
    let lease = commit_fixture(&engine);
    let result = run(&engine, &lease, NEAREST, "request-nearest").unwrap();
    assert_eq!(
        identities(&result),
        ["vector:embedding:a", "vector:embedding:b"]
    );
    let distance = |row: usize| match &result.rows[row].values["_distance"] {
        QueryValue::Decimal(text) => text.parse::<f64>().unwrap(),
        other => panic!("distance is {other:?}"),
    };
    assert!(distance(0).abs() < 1e-12);
    // 1 - 0.6, measured from the stored f32 values.
    assert!((distance(1) - 0.4).abs() < 1e-7);
    assert!(result
        .canonical_query
        .contains("NEAREST TO $q METRIC COSINE"));
}

#[test]
fn nearest_needs_vector_search_and_a_policy_that_names_the_distance() {
    let (_root, engine) = isolated_engine();
    // The fixture is written before security is turned on.
    commit_fixture(&engine);
    let resource = ResourcePath {
        segments: vec![ResourceId::new(ResourceKind::Instance, instance().as_str()).unwrap()],
    };
    let grant = |action, allowed: Option<&[&str]>| ResourceGrant {
        action,
        resource_prefix: resource.clone(),
        data_policy: allowed.map(|fields| DataPolicy {
            tenant: None,
            rows: Vec::new(),
            allowed_fields: Some(fields.iter().map(|field| (*field).into()).collect()),
        }),
    };
    let principal = |name: &str, grants: Vec<ResourceGrant>| {
        let principal_id = CanonicalId::new(name).unwrap();
        let mut all = vec![grant(SecurityAction::SessionCreate, None)];
        all.extend(grants);
        (
            principal_id.clone(),
            Principal {
                id: principal_id,
                kind: PrincipalKind::Service,
                credential_sha256: digest::sha256_hex(name.as_bytes()),
                credential_revision: 1,
                not_before_unix_ms: 1,
                expires_at_unix_ms: u64::MAX,
                disabled: false,
                role_ids: Default::default(),
                grants: all,
            },
        )
    };
    SecurityRepository::new(&engine.storage, instance())
        .initialize(
            SecurityState {
                format_version: rrflow_security::SECURITY_FORMAT,
                revision: 1,
                principals: BTreeMap::from([
                    principal(
                        "query-only",
                        vec![grant(SecurityAction::QueryExecute, None)],
                    ),
                    principal(
                        "hides-distance",
                        vec![
                            grant(SecurityAction::QueryExecute, Some(&["id"])),
                            grant(SecurityAction::VectorSearch, None),
                        ],
                    ),
                    principal(
                        "names-distance",
                        vec![
                            grant(SecurityAction::QueryExecute, Some(&["_distance", "id"])),
                            grant(SecurityAction::VectorSearch, None),
                        ],
                    ),
                    principal(
                        "names-text",
                        vec![
                            grant(
                                SecurityAction::QueryExecute,
                                Some(&["_distance", "id", "subject_kind"]),
                            ),
                            grant(SecurityAction::VectorSearch, None),
                        ],
                    ),
                ]),
                roles: Default::default(),
                identity_bindings: Default::default(),
                jwt_issuers: Default::default(),
            },
            1,
            "nearest-security-test",
            "request-nearest-security",
            "operation-nearest-security",
        )
        .unwrap();
    let session = |name: &str| {
        engine
            .create_authenticated_session(
                &CanonicalId::new(name).unwrap(),
                name.as_bytes(),
                &session_request(5_000, 2),
                &id(&format!("{name}-session")),
                400,
                &format!("request-{name}-session"),
                &format!("operation-{name}-session"),
            )
            .unwrap()
    };
    // Each refused caller can still read the rows: the refusal is the ranking.
    for name in ["query-only", "hides-distance"] {
        let lease = session(name);
        assert_eq!(
            run(&engine, &lease, PLAIN, &format!("request-{name}-plain"))
                .unwrap()
                .rows
                .len(),
            3,
            "{name}"
        );
        for (index, text) in std::iter::once(NEAREST).chain(NEAREST_UNNAMED).enumerate() {
            assert!(
                matches!(
                    run(
                        &engine,
                        &lease,
                        text,
                        &format!("request-{name}-nearest-{index}")
                    ),
                    Err(ServiceError::PermissionDenied)
                ),
                "{name} ranked: {text}"
            );
        }
    }
    let lease = session("names-distance");
    for (index, text) in NEAREST_UNNAMED.into_iter().enumerate() {
        let result = run(&engine, &lease, text, &format!("request-unnamed-{index}")).unwrap();
        assert_eq!(
            identities(&result),
            ["vector:embedding:a", "vector:embedding:b"],
            "{text}"
        );
    }
    // Ranking by a field's words reveals it, so FUSE needs the field too.
    assert!(matches!(
        run(&engine, &lease, HYBRID, "request-hybrid-hidden-field"),
        Err(ServiceError::PermissionDenied)
    ));
    let lease_text = session("names-text");
    let hybrid = run(&engine, &lease_text, HYBRID, "request-hybrid-named-field").unwrap();
    assert_eq!(
        identities(&hybrid),
        ["vector:embedding:a", "vector:embedding:b"]
    );
    assert!(hybrid
        .canonical_query
        .contains("FUSE subject_kind MATCH \"document\" RRF 60"));
    let result = run(&engine, &lease, NEAREST, "request-names-distance").unwrap();
    assert_eq!(
        identities(&result),
        ["vector:embedding:a", "vector:embedding:b"]
    );
    assert!(result.rows.iter().all(|row| row
        .values
        .keys()
        .all(|field| field == "id" || field == "_distance")));
}
