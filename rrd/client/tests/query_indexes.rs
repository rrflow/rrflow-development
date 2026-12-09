//! A client of a real server ensures a full-text query index, replays it with
//! the same key, lists it, and a word search uses it.
use rrd_client::{ClientConfig, RequestOptions, RrdClient};
use rrd_contract::*;
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use rrflow_core::digest;
use rrflow_kv::RrflowKvStore;
use rrflow_security::{
    Action, Principal, PrincipalKind, ResourceGrant, SecurityRepository, SecurityState,
    SECURITY_FORMAT,
};
use std::collections::BTreeMap;

const DEFINITION: &str = "FROM record:document AT VALID 1 KNOWN HEAD PROJECT title";

fn mutation(id: &str) -> RequestOptions {
    RequestOptions::mutation(id, id, id).unwrap()
}
fn read(id: &str) -> RequestOptions {
    RequestOptions::read(id, id).unwrap()
}
fn canonical(value: &str) -> CanonicalId {
    CanonicalId::new(value).unwrap()
}

fn documents() -> Vec<TransactionMutation> {
    let mut mutations = vec![TransactionMutation::PutSchema {
        schema: DataSchema {
            revision: 1,
            migration: "install query index fixture".into(),
            statements: "TABLE document document (title string);\n".into(),
        },
    }];
    for (id, title) in [
        ("d1", "river stones"),
        ("d2", "mountain river"),
        ("d3", "dry sand"),
    ] {
        mutations.push(TransactionMutation::PutRecord {
            reference: DataReference {
                kind: canonical("document"),
                id: canonical(id),
            },
            valid_from: 1,
            valid_to: None,
            properties: DataProperties::from([("title".into(), QueryValue::String(title.into()))]),
        });
    }
    mutations
}

fn principal(name: &str, actions: Vec<Action>, resource: &ResourcePath) -> Principal {
    Principal {
        id: canonical(name),
        kind: PrincipalKind::Service,
        credential_sha256: digest::sha256_hex(name.as_bytes()),
        credential_revision: 1,
        not_before_unix_ms: 1,
        expires_at_unix_ms: u64::MAX,
        disabled: false,
        role_ids: Default::default(),
        grants: actions
            .into_iter()
            .map(|action| ResourceGrant {
                action,
                resource_prefix: resource.clone(),
                data_policy: None,
            })
            .collect(),
    }
}

#[tokio::test]
async fn a_client_ensures_lists_and_searches_a_full_text_index() {
    let root = tempfile::tempdir().unwrap();
    let instance = canonical("query-indexes");
    let scope = format!("instance:{instance}");
    let storage = RrflowKvStore::open(root.path()).unwrap();
    let resource = ResourcePath {
        segments: vec![ResourceId::new(ResourceKind::Instance, "query-indexes").unwrap()],
    };
    let builder = principal(
        "builder",
        vec![
            Action::SessionCreate,
            Action::TransactionBegin,
            Action::TransactionCommit,
            Action::QueryExecute,
            Action::QueryIndexEnsure,
            Action::QueryIndexList,
        ],
        &resource,
    );
    let reader = principal(
        "reader",
        vec![Action::SessionCreate, Action::QueryExecute],
        &resource,
    );
    SecurityRepository::new(&storage, instance.clone())
        .initialize(
            SecurityState {
                format_version: SECURITY_FORMAT,
                revision: 1,
                principals: BTreeMap::from([
                    (builder.id.clone(), builder),
                    (reader.id.clone(), reader),
                ]),
                roles: BTreeMap::new(),
                identity_bindings: BTreeMap::new(),
                jwt_issuers: BTreeMap::new(),
            },
            1,
            "bootstrap",
            "bootstrap",
            "bootstrap",
        )
        .unwrap();
    drop(storage);
    let engine = RrdEngine::open(root.path(), instance.clone(), [0x5a; 32]).unwrap();
    let server = RrdHttpServer::bind(engine, "127.0.0.1:0".parse().unwrap()).unwrap();
    let client = RrdClient::connect_local(
        server.local_addr(),
        instance.clone(),
        ClientConfig::default(),
    )
    .unwrap();
    let (shutdown, receiver) = tokio::sync::oneshot::channel();
    let running = tokio::spawn(server.serve_until(async move {
        let _ = receiver.await;
    }));
    let limits = || CreateSession {
        limits: SessionLimits {
            idle_timeout_ms: 60_000,
            absolute_timeout_ms: 300_000,
            max_open_transactions: 1,
        },
    };
    let session = client
        .create_session(
            canonical("builder"),
            "builder",
            limits(),
            mutation("session-builder"),
        )
        .await
        .unwrap();
    let reader = client
        .create_session(
            canonical("reader"),
            "reader",
            limits(),
            mutation("session-reader"),
        )
        .await
        .unwrap();

    let transaction = client
        .begin_transaction(
            &session,
            BeginTransaction {
                scope: canonical("data"),
                timeout_ms: 30_000,
            },
            mutation("begin"),
        )
        .await
        .unwrap();
    let mutations = documents();
    client
        .commit_transaction(
            &session,
            &transaction.transaction_id,
            CommitTransaction {
                operation_sha256: transaction_operation_sha256(&mutations),
                mutations,
            },
            RequestOptions::new(
                "commit",
                "commit",
                Some("commit"),
                Some(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_millis() as u64
                        + 60_000,
                ),
            )
            .unwrap(),
        )
        .await
        .unwrap();

    let request = || EnsureQueryIndex {
        scope: scope.clone(),
        index_id: canonical("document-title-search"),
        definition_query: DEFINITION.into(),
        unique: false,
        kind: QueryIndexKind::Bm25,
        full_text: Some(QueryFullTextConfiguration::default()),
        budget: QueryBudget::default(),
    };
    let ensured = client
        .ensure_query_index(&session, request(), mutation("ensure-title"))
        .await
        .unwrap();
    assert_eq!(ensured.index.kind, QueryIndexKind::Bm25);
    assert_eq!(ensured.index.artifact_rows, Some(3));
    assert!(!ensured.idempotent_replay);

    let replayed = client
        .ensure_query_index(&session, request(), mutation("ensure-title"))
        .await
        .unwrap();
    assert!(replayed.idempotent_replay);
    assert_eq!(replayed.index.generation, ensured.index.generation);

    // A full-text configuration on any other kind is refused before it is sent.
    let mismatched = EnsureQueryIndex {
        kind: QueryIndexKind::Scalar,
        ..request()
    };
    assert!(matches!(
        client
            .ensure_query_index(&session, mismatched, mutation("ensure-mismatched"))
            .await,
        Err(rrd_client::Error::Contract(_))
    ));

    // A session without the ensure grant is refused by the engine.
    let refused = client
        .ensure_query_index(&reader, request(), mutation("ensure-reader"))
        .await
        .unwrap_err();
    assert!(
        matches!(&refused, rrd_client::Error::Api { error, .. } if error.code == ErrorCode::PermissionDenied),
        "{refused:?}"
    );

    let listed = client
        .list_query_indexes(
            &session,
            ListQueryIndexes {
                scope: scope.clone(),
            },
            read("list"),
        )
        .await
        .unwrap();
    let index = listed
        .indexes
        .iter()
        .find(|index| index.index_id.as_str() == "document-title-search")
        .expect("the ensured index is listed");
    assert_eq!(index.definition_query, ensured.index.definition_query);

    let found = client
        .execute_query(
            &reader,
            ExecuteQuery {
                scope: scope.clone(),
                query: "FROM record:document AT VALID 1 KNOWN HEAD WHERE title MATCH \"river\" PROJECT *"
                    .into(),
                parameters: BTreeMap::new(),
                budget: QueryBudget::default(),
            },
            read("search"),
        )
        .await
        .unwrap();
    assert_eq!(found.rows.len(), 2);
    for row in &found.rows {
        assert!(row.values.contains_key("_score"));
    }

    shutdown.send(()).unwrap();
    running.await.unwrap().unwrap();
}
