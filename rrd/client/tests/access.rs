//! The public access read: who may sign in and what they may do, read over HTTP.
//! Uses only this test's temporary installed engram; nothing outside it is called.

use rrd_client::operations::AccessRead;
use rrd_client::{ClientConfig, Error, RequestOptions, RrdClient, Session};
use rrd_contract::{
    AccessPrincipalKind, CanonicalId, CreateSession, ErrorCode, InstallationManagedPathKind,
    InstallationTargetKind, QueryValue, ReadAccess, ResourceId, ResourceKind, ResourcePath,
    SessionLimits,
};
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use rrflow_core::{digest, RuntimeValue};
use rrflow_kv::RrflowKvStore;
use rrflow_security::{
    Action, DataPolicy, IdentityBinding, JwtIssuer, PolicyPredicate, Principal, PrincipalKind,
    ResourceGrant, Role, SecurityRepository,
};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const READER_KEY: &[u8] = b"test-access-reader-key";
const ANALYST_KEY: &[u8] = b"test-access-analyst-key";
const ISSUER_KEY: &[u8] = b"test-access-issuer-signing-key";

fn read_options(label: &str) -> RequestOptions {
    RequestOptions::read(&format!("request-{label}"), &format!("operation-{label}")).unwrap()
}

fn write_options(label: &str, key: &str) -> RequestOptions {
    let deadline = u64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis(),
    )
    .unwrap()
        + 30_000;
    RequestOptions::new(
        &format!("request-{label}"),
        &format!("operation-{label}"),
        Some(key),
        Some(deadline),
    )
    .unwrap()
}

async fn session(client: &RrdClient, principal: &str, key: &[u8]) -> Session {
    client
        .create_session(
            CanonicalId::new(principal).unwrap(),
            std::str::from_utf8(key).unwrap(),
            CreateSession {
                limits: SessionLimits {
                    idle_timeout_ms: 60_000,
                    absolute_timeout_ms: 300_000,
                    max_open_transactions: 1,
                },
            },
            write_options(principal, principal),
        )
        .await
        .unwrap()
}

fn id(value: &str) -> CanonicalId {
    CanonicalId::new(value).unwrap()
}

fn grant(action: Action, instance: &CanonicalId) -> ResourceGrant {
    ResourceGrant {
        action,
        resource_prefix: ResourcePath {
            segments: vec![ResourceId::new(ResourceKind::Instance, instance.as_str()).unwrap()],
        },
        data_policy: None,
    }
}

fn principal(
    name: &str,
    kind: PrincipalKind,
    credential: &[u8],
    grants: Vec<ResourceGrant>,
) -> Principal {
    Principal {
        id: id(name),
        kind,
        credential_sha256: digest::sha256_hex(credential),
        credential_revision: 1,
        not_before_unix_ms: 1,
        expires_at_unix_ms: u64::MAX,
        disabled: false,
        role_ids: Default::default(),
        grants,
    }
}

#[tokio::test]
async fn access_is_read_over_http_without_any_credential_digest() {
    let temporary = tempfile::tempdir().unwrap();
    let project = temporary.path().join("disposable-access-project");
    std::fs::create_dir_all(&project).unwrap();
    let executable = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let preview = RrdEngine::plan_installation(
        &project,
        InstallationTargetKind::ExistingProject,
        &digest::sha256_hex(b"access-read-installed-test"),
        "default",
        None,
        &executable,
    )
    .unwrap();
    RrdEngine::apply_installation(
        &project,
        InstallationTargetKind::ExistingProject,
        &preview,
        &preview.installation.plan_sha256,
        &executable,
    )
    .unwrap();
    let identity = preview.installation.target.clone();
    let instance = identity.instance_id.clone();
    let storage_root = project.join(
        &preview
            .installation
            .managed_path(InstallationManagedPathKind::StorageRoot)
            .relative_path,
    );
    let storage = RrflowKvStore::open(&storage_root).unwrap();
    let repository = SecurityRepository::new(&storage, instance.clone());
    let mut security = repository.load().unwrap().unwrap();
    let installed_principals = security.principals.len();
    let revision = security.revision;
    security.revision += 1;

    // A role that reads one team's rows and two fields, and a role inheriting it.
    let mut team_read = grant(Action::QueryExecute, &instance);
    team_read.data_policy = Some(DataPolicy {
        tenant: None,
        rows: vec![PolicyPredicate {
            field: "team".into(),
            value: RuntimeValue::String("red".into()),
        }],
        allowed_fields: Some(["name".to_owned(), "team".to_owned()].into()),
    });
    security.roles.insert(
        id("team-reader"),
        Role {
            id: id("team-reader"),
            inherits: Default::default(),
            grants: vec![team_read],
        },
    );
    security.roles.insert(
        id("team-lead"),
        Role {
            id: id("team-lead"),
            inherits: [id("team-reader")].into(),
            grants: vec![grant(Action::QueryIndexList, &instance)],
        },
    );
    let mut analyst = principal(
        "access-analyst",
        PrincipalKind::User,
        ANALYST_KEY,
        vec![grant(Action::SessionCreate, &instance)],
    );
    analyst.role_ids = [id("team-lead")].into();
    analyst.expires_at_unix_ms = 4_000_000_000_000;
    for principal in [
        principal(
            "access-reader",
            PrincipalKind::Service,
            READER_KEY,
            vec![
                grant(Action::SessionCreate, &instance),
                grant(Action::SecurityRead, &instance),
            ],
        ),
        analyst,
    ] {
        security.principals.insert(principal.id.clone(), principal);
    }
    security.jwt_issuers.insert(
        id("company-sign-in"),
        JwtIssuer {
            id: id("company-sign-in"),
            issuer: "https://sign-in.example.test".into(),
            audience: "rrflow".into(),
            key_id: id("key-2026"),
            signing_key_sha256: digest::sha256_hex(ISSUER_KEY),
            not_before_unix_ms: 1,
            expires_at_unix_ms: 4_000_000_000_000,
            disabled: false,
        },
    );
    security.identity_bindings.insert(
        id("analyst-at-company"),
        IdentityBinding {
            id: id("analyst-at-company"),
            issuer: "https://sign-in.example.test".into(),
            subject: "analyst@example.test".into(),
            audience: "rrflow".into(),
            principal_id: id("access-analyst"),
            disabled: false,
        },
    );
    repository
        .replace(
            revision,
            security,
            2,
            "access-public-test",
            "request-test-security",
            "operation-test-security",
        )
        .unwrap();
    drop(storage);

    let server = RrdHttpServer::bind(
        RrdEngine::open_installed(&project, &executable).unwrap(),
        "127.0.0.1:0".parse().unwrap(),
    )
    .unwrap();
    let client = RrdClient::connect_local(
        server.local_addr(),
        instance.clone(),
        ClientConfig {
            request_timeout: Duration::from_secs(30),
            ..ClientConfig::default()
        },
    )
    .unwrap();
    let (shutdown, receiver) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(server.serve_until(async move {
        let _ = receiver.await;
    }));

    // The catalogue lists the operation, so a client can find it.
    let catalogue = client.endpoint_catalogue().await.unwrap();
    let endpoint = catalogue
        .endpoints
        .iter()
        .find(|endpoint| endpoint.operation.as_str() == "access-read")
        .expect("access-read is in the catalogue");
    assert_eq!(endpoint.path, "/v1/access/read");
    assert!(!endpoint.mutation);

    let reader = session(&client, "access-reader", READER_KEY).await;
    let analyst = session(&client, "access-analyst", ANALYST_KEY).await;

    let access = client
        .call_operation::<AccessRead>(&reader, ReadAccess {}, read_options("access"))
        .await
        .unwrap();
    assert!(access.enforced);
    assert_eq!(access.revision, revision + 1);
    assert_eq!(access.principals.len(), installed_principals + 2);

    let listed = access
        .principals
        .iter()
        .find(|principal| principal.id.as_str() == "access-analyst")
        .expect("the analyst is listed");
    assert_eq!(listed.kind, AccessPrincipalKind::User);
    assert_eq!(listed.credential_revision, 1);
    assert_eq!(listed.expires_at_unix_ms, 4_000_000_000_000);
    assert!(!listed.disabled);
    assert_eq!(listed.role_ids, [id("team-lead")].into());
    assert_eq!(listed.grants.len(), 1);
    assert_eq!(listed.grants[0].action, Action::SessionCreate);

    let lead = access
        .roles
        .iter()
        .find(|role| role.id.as_str() == "team-lead")
        .expect("the inheriting role is listed");
    assert_eq!(lead.inherits, [id("team-reader")].into());
    let policy = access
        .roles
        .iter()
        .find(|role| role.id.as_str() == "team-reader")
        .and_then(|role| role.grants[0].data_policy.as_ref())
        .expect("the row and field policy is listed");
    assert_eq!(policy.rows.len(), 1);
    assert_eq!(policy.rows[0].field, "team");
    assert_eq!(policy.rows[0].value, QueryValue::String("red".into()));
    assert_eq!(
        policy.allowed_fields,
        Some(["name".to_owned(), "team".to_owned()].into())
    );

    assert_eq!(access.issuers.len(), 1);
    assert_eq!(access.issuers[0].issuer, "https://sign-in.example.test");
    assert_eq!(access.issuers[0].key_id, id("key-2026"));
    assert_eq!(access.bindings.len(), 1);
    assert_eq!(access.bindings[0].subject, "analyst@example.test");
    assert_eq!(access.bindings[0].principal_id, id("access-analyst"));

    // Nothing that could be used to sign in, or to check a guess, is returned.
    let wire = serde_json::to_string(&access).unwrap();
    for secret in [READER_KEY, ANALYST_KEY, ISSUER_KEY] {
        assert!(!wire.contains(&digest::sha256_hex(secret)));
    }
    assert!(!wire.contains("credential_sha256"));
    assert!(!wire.contains("signing_key_sha256"));

    // A principal without SecurityRead is refused, and sees nothing.
    let refused = client
        .call_operation::<AccessRead>(&analyst, ReadAccess {}, read_options("access-refused"))
        .await
        .unwrap_err();
    match refused {
        Error::Api { error, .. } => assert_eq!(error.code, ErrorCode::PermissionDenied),
        other => panic!("expected a public permission refusal, got {other:?}"),
    }

    // The same read again answers the same snapshot.
    let again = client
        .call_operation::<AccessRead>(&reader, ReadAccess {}, read_options("access-again"))
        .await
        .unwrap();
    assert_eq!(again, access);

    let _ = shutdown.send(());
    task.await.unwrap().unwrap();
}
