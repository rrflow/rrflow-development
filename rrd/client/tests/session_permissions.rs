//! What the calling session may do, read over HTTP: a principal's own grants and
//! its roles', and the same read after an administrator changes its roles.
//! Uses only this test's temporary installed engram; nothing outside it is called.

use rrd_client::operations::{AccessApply, SessionPermissionsRead};
use rrd_client::{ClientConfig, RequestOptions, RrdClient, Session};
use rrd_contract::{
    AccessChange, CanonicalId, ChangeAccess, CreateSession, InstallationManagedPathKind,
    InstallationTargetKind, QueryValue, ReadSessionPermissions, ResourceId, ResourceKind,
    ResourcePath, SecurityAction, SessionLimits,
};
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use rrflow_core::{digest, RuntimeValue};
use rrflow_kv::RrflowKvStore;
use rrflow_security::{
    Action, DataPolicy, PolicyPredicate, Principal, PrincipalKind, ResourceGrant, Role,
    SecurityRepository,
};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ADMIN_KEY: &[u8] = b"test-permissions-admin-key";
const MEMBER_KEY: &[u8] = b"test-permissions-member-key";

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
async fn a_session_reads_what_it_may_do_and_sees_a_role_change() {
    let temporary = tempfile::tempdir().unwrap();
    let project = temporary
        .path()
        .join("disposable-session-permissions-project");
    std::fs::create_dir_all(&project).unwrap();
    let executable = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let preview = RrdEngine::plan_installation(
        &project,
        InstallationTargetKind::ExistingProject,
        &digest::sha256_hex(b"session-permissions-installed-test"),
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
    let instance = preview.installation.target.instance_id.clone();
    let storage_root = project.join(
        &preview
            .installation
            .managed_path(InstallationManagedPathKind::StorageRoot)
            .relative_path,
    );
    let storage = RrflowKvStore::open(&storage_root).unwrap();
    let repository = SecurityRepository::new(&storage, instance.clone());
    let mut security = repository.load().unwrap().unwrap();
    let installed = security.revision;
    security.revision += 1;
    let mut team_read = grant(Action::QueryExecute, &instance);
    team_read.data_policy = Some(DataPolicy {
        tenant: None,
        rows: vec![PolicyPredicate {
            field: "team".into(),
            value: RuntimeValue::String("red".into()),
        }],
        allowed_fields: None,
    });
    security.roles.insert(
        id("base"),
        Role {
            id: id("base"),
            inherits: Default::default(),
            grants: vec![grant(Action::QueryIndexList, &instance)],
        },
    );
    security.roles.insert(
        id("team"),
        Role {
            id: id("team"),
            inherits: [id("base")].into(),
            grants: vec![team_read],
        },
    );
    let mut member = principal(
        "permissions-member",
        PrincipalKind::User,
        MEMBER_KEY,
        vec![grant(Action::SessionCreate, &instance)],
    );
    member.role_ids = [id("team")].into();
    for principal in [
        principal(
            "permissions-admin",
            PrincipalKind::User,
            ADMIN_KEY,
            vec![
                grant(Action::SessionCreate, &instance),
                grant(Action::SecurityAdmin, &instance),
            ],
        ),
        member,
    ] {
        security.principals.insert(principal.id.clone(), principal);
    }
    repository
        .replace(
            installed,
            security,
            2,
            "session-permissions-test",
            "request-test-security",
            "operation-test-security",
        )
        .unwrap();
    drop(storage);
    let start = installed + 1;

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
    let admin = session(&client, "permissions-admin", ADMIN_KEY).await;
    let member = session(&client, "permissions-member", MEMBER_KEY).await;
    let permissions = |session: Session, label: &'static str| {
        let client = &client;
        async move {
            client
                .call_operation::<SessionPermissionsRead>(
                    &session,
                    ReadSessionPermissions {},
                    read_options(label),
                )
                .await
                .unwrap()
        }
    };

    // The member's own grant comes first, then each role's as it is reached.
    let before = permissions(member.clone(), "member-before").await;
    assert!(before.enforced);
    assert_eq!(before.revision, start);
    assert_eq!(before.principal_id, Some(id("permissions-member")));
    assert_eq!(
        before
            .grants
            .iter()
            .map(|grant| grant.action)
            .collect::<Vec<_>>(),
        [
            SecurityAction::SessionCreate,
            SecurityAction::QueryExecute,
            SecurityAction::QueryIndexList
        ]
    );
    let narrowed = before.grants[1].data_policy.as_ref().unwrap();
    assert_eq!(narrowed.rows[0].field, "team");
    assert_eq!(narrowed.rows[0].value, QueryValue::String("red".into()));

    // The administrator sees their own, not the member's.
    let own = permissions(admin.clone(), "admin").await;
    assert_eq!(own.principal_id, Some(id("permissions-admin")));
    assert_eq!(own.grants.len(), 2);

    // When the member's roles are taken away, the same session reads less.
    client
        .call_operation::<AccessApply>(
            &admin,
            ChangeAccess {
                expected_revision: start,
                changes: vec![AccessChange::SetPrincipalRoles {
                    principal_id: id("permissions-member"),
                    role_ids: Default::default(),
                }],
            },
            write_options("take-roles", "take-roles"),
        )
        .await
        .unwrap();
    let after = permissions(member, "member-after").await;
    assert_eq!(after.revision, start + 1);
    assert_eq!(after.grants.len(), 1);
    assert_eq!(after.grants[0].action, SecurityAction::SessionCreate);

    let _ = shutdown.send(());
    task.await.unwrap().unwrap();
}
