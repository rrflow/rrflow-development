//! The public access changes: a role put and given to a principal over HTTP, and
//! what that principal may do changing with it. Every refusal is checked too.
//! Uses only this test's temporary installed engram; nothing outside it is called.

use rrd_client::operations::{AccessApply, AccessPreview, AccessRead};
use rrd_client::{ClientConfig, Error, RequestOptions, RrdClient, Session};
use rrd_contract::{
    AccessChange, AccessGrant, AccessRole, CanonicalId, ChangeAccess, CreateSession, ErrorCode,
    InstallationManagedPathKind, InstallationTargetKind, ReadAccess, ResourceId, ResourceKind,
    ResourcePath, SecurityAction, SessionLimits,
};
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use rrflow_core::digest;
use rrflow_kv::RrflowKvStore;
use rrflow_security::{Action, Principal, PrincipalKind, ResourceGrant, SecurityRepository};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ADMIN_KEY: &[u8] = b"test-change-admin-key";
const ANALYST_KEY: &[u8] = b"test-change-analyst-key";
const READER_KEY: &[u8] = b"test-change-reader-key";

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

fn code(error: Error) -> ErrorCode {
    match error {
        Error::Api { error, .. } => error.code,
        other => panic!("expected a public refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn a_role_is_given_over_http_and_changes_what_its_holder_may_do() {
    let temporary = tempfile::tempdir().unwrap();
    let project = temporary.path().join("disposable-access-change-project");
    std::fs::create_dir_all(&project).unwrap();
    let executable = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let preview = RrdEngine::plan_installation(
        &project,
        InstallationTargetKind::ExistingProject,
        &digest::sha256_hex(b"access-change-installed-test"),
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
    for principal in [
        principal(
            "change-admin",
            PrincipalKind::User,
            ADMIN_KEY,
            vec![
                grant(Action::SessionCreate, &instance),
                grant(Action::SecurityRead, &instance),
                grant(Action::SecurityAdmin, &instance),
            ],
        ),
        principal(
            "change-analyst",
            PrincipalKind::User,
            ANALYST_KEY,
            vec![grant(Action::SessionCreate, &instance)],
        ),
        principal(
            "change-reader",
            PrincipalKind::Service,
            READER_KEY,
            vec![
                grant(Action::SessionCreate, &instance),
                grant(Action::SecurityRead, &instance),
            ],
        ),
    ] {
        security.principals.insert(principal.id.clone(), principal);
    }
    repository
        .replace(
            installed,
            security,
            2,
            "access-change-test",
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

    let admin = session(&client, "change-admin", ADMIN_KEY).await;
    let analyst = session(&client, "change-analyst", ANALYST_KEY).await;
    let reader = session(&client, "change-reader", READER_KEY).await;
    let read = |session: Session, label: &'static str| {
        let client = &client;
        async move {
            client
                .call_operation::<AccessRead>(&session, ReadAccess {}, read_options(label))
                .await
        }
    };

    // Before anything changes the analyst may not read access.
    assert_eq!(
        code(read(analyst.clone(), "analyst-before").await.unwrap_err()),
        ErrorCode::PermissionDenied
    );

    let auditor = AccessRole {
        id: id("auditor"),
        inherits: Default::default(),
        grants: vec![AccessGrant {
            action: SecurityAction::SecurityRead,
            resource_prefix: ResourcePath {
                segments: vec![ResourceId::new(ResourceKind::Instance, instance.as_str()).unwrap()],
            },
            data_policy: None,
        }],
    };
    let give_auditor = ChangeAccess {
        expected_revision: start,
        changes: vec![
            AccessChange::PutRole {
                role: auditor.clone(),
            },
            AccessChange::SetPrincipalRoles {
                principal_id: id("change-analyst"),
                role_ids: [id("auditor")].into(),
            },
        ],
    };

    // Someone who may only read access may neither preview nor apply a change.
    assert_eq!(
        code(
            client
                .call_operation::<AccessPreview>(
                    &reader,
                    give_auditor.clone(),
                    read_options("reader-preview")
                )
                .await
                .unwrap_err()
        ),
        ErrorCode::PermissionDenied
    );
    assert_eq!(
        code(
            client
                .call_operation::<AccessApply>(
                    &reader,
                    give_auditor.clone(),
                    write_options("reader-apply", "reader-apply")
                )
                .await
                .unwrap_err()
        ),
        ErrorCode::PermissionDenied
    );

    // A preview says what the change would leave and stores nothing.
    let previewed = client
        .call_operation::<AccessPreview>(&admin, give_auditor.clone(), read_options("preview"))
        .await
        .unwrap();
    assert!(!previewed.applied);
    assert_eq!(previewed.access.revision, start + 1);
    assert!(previewed.access.roles.contains(&auditor));
    let unchanged = read(admin.clone(), "after-preview").await.unwrap();
    assert_eq!(unchanged.revision, start);
    assert!(unchanged.roles.is_empty());
    assert_eq!(
        code(
            read(analyst.clone(), "analyst-after-preview")
                .await
                .unwrap_err()
        ),
        ErrorCode::PermissionDenied
    );

    // Applying it stores exactly what the preview showed.
    let applied = client
        .call_operation::<AccessApply>(
            &admin,
            give_auditor.clone(),
            write_options("apply", "give-auditor"),
        )
        .await
        .unwrap();
    assert!(applied.applied);
    assert_eq!(applied.access, previewed.access);
    let stored = read(admin.clone(), "after-apply").await.unwrap();
    assert_eq!(stored, applied.access);

    // The analyst's own session can now do what the role allows, and no more.
    let seen_by_analyst = read(analyst.clone(), "analyst-after-apply").await.unwrap();
    assert_eq!(seen_by_analyst, stored);
    assert_eq!(
        code(
            client
                .call_operation::<AccessPreview>(
                    &analyst,
                    ChangeAccess {
                        expected_revision: start + 1,
                        changes: vec![AccessChange::RemoveRole {
                            role_id: id("auditor")
                        }],
                    },
                    read_options("analyst-preview")
                )
                .await
                .unwrap_err()
        ),
        ErrorCode::PermissionDenied
    );

    // A change made from a revision that is no longer current is refused.
    assert_eq!(
        code(
            client
                .call_operation::<AccessApply>(
                    &admin,
                    give_auditor,
                    write_options("stale", "give-auditor-stale"),
                )
                .await
                .unwrap_err()
        ),
        ErrorCode::Conflict
    );

    // Each of these is refused whole, and the stored access does not move.
    for (label, changes) in [
        (
            "lock-out",
            vec![AccessChange::SetPrincipalDisabled {
                principal_id: id("change-admin"),
                disabled: true,
            }],
        ),
        (
            "held-role",
            vec![AccessChange::RemoveRole {
                role_id: id("auditor"),
            }],
        ),
        (
            "unknown-principal",
            vec![AccessChange::SetPrincipalDisabled {
                principal_id: id("nobody"),
                disabled: true,
            }],
        ),
        (
            "unknown-role",
            vec![AccessChange::SetPrincipalRoles {
                principal_id: id("change-analyst"),
                role_ids: [id("ghost")].into(),
            }],
        ),
        (
            "half-good",
            vec![
                AccessChange::SetPrincipalDisabled {
                    principal_id: id("change-reader"),
                    disabled: true,
                },
                AccessChange::RemoveRole {
                    role_id: id("ghost"),
                },
            ],
        ),
    ] {
        let refused = client
            .call_operation::<AccessApply>(
                &admin,
                ChangeAccess {
                    expected_revision: start + 1,
                    changes,
                },
                write_options(label, label),
            )
            .await
            .unwrap_err();
        assert_eq!(code(refused), ErrorCode::InvalidArgument, "{label}");
    }
    assert_eq!(read(admin.clone(), "after-refusals").await.unwrap(), stored);

    // Disabling the analyst ends what its open session may do.
    let disabled = client
        .call_operation::<AccessApply>(
            &admin,
            ChangeAccess {
                expected_revision: start + 1,
                changes: vec![AccessChange::SetPrincipalDisabled {
                    principal_id: id("change-analyst"),
                    disabled: true,
                }],
            },
            write_options("disable", "disable-analyst"),
        )
        .await
        .unwrap();
    assert_eq!(disabled.access.revision, start + 2);
    assert!(read(analyst, "analyst-disabled").await.is_err());

    let _ = shutdown.send(());
    task.await.unwrap().unwrap();
}
