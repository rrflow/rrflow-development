//! Principals added, re-keyed and removed over HTTP: the engine issues a key
//! once, that key signs in, and an old or removed key stops working.
//! Uses only this test's temporary installed engram; nothing outside it is called.

use rrd_client::operations::{AccessApply, AccessPreview, AccessRead};
use rrd_client::{ClientConfig, Error, RequestOptions, RrdClient, Session};
use rrd_contract::{
    AccessChange, AccessGrant, AccessPrincipalKind, CanonicalId, ChangeAccess, CreateSession,
    ErrorCode, InstallationManagedPathKind, InstallationTargetKind, NewAccessPrincipal, ReadAccess,
    ResourceId, ResourceKind, ResourcePath, SecurityAction, SessionLimits,
};
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use rrflow_core::digest;
use rrflow_kv::RrflowKvStore;
use rrflow_security::{Action, Principal, PrincipalKind, ResourceGrant, SecurityRepository};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ADMIN_KEY: &[u8] = b"test-principals-admin-key";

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
    try_session(client, principal, key, principal)
        .await
        .unwrap()
}

async fn try_session(
    client: &RrdClient,
    principal: &str,
    key: &[u8],
    label: &str,
) -> Result<Session, Error> {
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
            write_options(label, label),
        )
        .await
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
async fn a_principal_is_added_rekeyed_and_removed_and_only_its_current_key_signs_in() {
    let temporary = tempfile::tempdir().unwrap();
    let project = temporary
        .path()
        .join("disposable-access-principals-project");
    std::fs::create_dir_all(&project).unwrap();
    let executable = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let preview = RrdEngine::plan_installation(
        &project,
        InstallationTargetKind::ExistingProject,
        &digest::sha256_hex(b"access-principals-installed-test"),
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
    let admin = principal(
        "principals-admin",
        PrincipalKind::User,
        ADMIN_KEY,
        vec![
            grant(Action::SessionCreate, &instance),
            grant(Action::SecurityRead, &instance),
            grant(Action::SecurityAdmin, &instance),
        ],
    );
    security.principals.insert(admin.id.clone(), admin);
    repository
        .replace(
            installed,
            security,
            2,
            "access-principals-test",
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
    let admin = session(&client, "principals-admin", ADMIN_KEY).await;
    let read = |session: Session, label: &'static str| {
        let client = &client;
        async move {
            client
                .call_operation::<AccessRead>(&session, ReadAccess {}, read_options(label))
                .await
        }
    };
    let on_instance = |action| AccessGrant {
        action,
        resource_prefix: ResourcePath {
            segments: vec![ResourceId::new(ResourceKind::Instance, instance.as_str()).unwrap()],
        },
        data_policy: None,
    };
    let add = ChangeAccess {
        expected_revision: start,
        changes: vec![AccessChange::AddPrincipal {
            principal: NewAccessPrincipal {
                id: id("new-analyst"),
                kind: AccessPrincipalKind::User,
                role_ids: Default::default(),
                grants: vec![
                    on_instance(SecurityAction::SessionCreate),
                    on_instance(SecurityAction::SecurityRead),
                ],
                expires_at_unix_ms: None,
            },
        }],
    };

    // A preview lists the principal, issues no key and stores nothing.
    let previewed = client
        .call_operation::<AccessPreview>(&admin, add.clone(), read_options("preview-add"))
        .await
        .unwrap();
    assert!(previewed.issued.is_empty());
    assert!(previewed
        .access
        .principals
        .iter()
        .any(|principal| principal.id == id("new-analyst")));
    assert_eq!(
        read(admin.clone(), "after-preview").await.unwrap().revision,
        start
    );

    // Applying stores it and returns its key once.
    let added = client
        .call_operation::<AccessApply>(&admin, add.clone(), write_options("add", "add-analyst"))
        .await
        .unwrap();
    // It is what the preview showed, except that the principal is valid from
    // the moment it was stored, which is later than the moment it was previewed.
    let valid_from = |access: &rrd_contract::AccessSnapshot| {
        access
            .principals
            .iter()
            .find(|principal| principal.id == id("new-analyst"))
            .map(|principal| principal.not_before_unix_ms)
            .unwrap()
    };
    assert!(valid_from(&added.access) >= valid_from(&previewed.access));
    let mut as_previewed = added.access.clone();
    for principal in &mut as_previewed.principals {
        if principal.id == id("new-analyst") {
            principal.not_before_unix_ms = valid_from(&previewed.access);
        }
    }
    assert_eq!(as_previewed, previewed.access);
    assert_eq!(added.issued.len(), 1);
    let first = added.issued[0].clone();
    assert_eq!(first.principal_id, id("new-analyst"));
    assert_eq!(first.credential_revision, 1);
    assert_eq!(first.credential.len(), 64);
    assert!(!format!("{added:?}").contains(&first.credential));

    // The key is kept nowhere a read can reach: not itself, not its digest.
    let stored = read(admin.clone(), "after-add").await.unwrap();
    let wire = serde_json::to_string(&stored).unwrap();
    assert!(!wire.contains(&first.credential));
    assert!(!wire.contains(&digest::sha256_hex(first.credential.as_bytes())));

    // That key signs in and does what the principal was granted; another does not.
    let analyst = session(&client, "new-analyst", first.credential.as_bytes()).await;
    assert_eq!(
        read(analyst.clone(), "analyst-reads").await.unwrap(),
        stored
    );
    assert!(try_session(&client, "new-analyst", b"a-guess", "wrong-key")
        .await
        .is_err());

    // Adding it again is refused.
    let again = ChangeAccess {
        expected_revision: start + 1,
        changes: add.changes.clone(),
    };
    assert_eq!(
        code(
            client
                .call_operation::<AccessApply>(&admin, again, write_options("again", "add-again"))
                .await
                .unwrap_err()
        ),
        ErrorCode::InvalidArgument
    );

    // A new key replaces the old one: the old key and its session stop working.
    let rotate = ChangeAccess {
        expected_revision: start + 1,
        changes: vec![AccessChange::RotateCredential {
            principal_id: id("new-analyst"),
        }],
    };
    let rotation_preview = client
        .call_operation::<AccessPreview>(&admin, rotate.clone(), read_options("preview-rotate"))
        .await
        .unwrap();
    assert!(rotation_preview.issued.is_empty());
    let rotated = client
        .call_operation::<AccessApply>(&admin, rotate, write_options("rotate", "rotate-analyst"))
        .await
        .unwrap();
    assert_eq!(rotated.issued.len(), 1);
    let second = rotated.issued[0].clone();
    assert_eq!(second.credential_revision, 2);
    assert_ne!(second.credential, first.credential);
    assert!(read(analyst, "old-session").await.is_err());
    assert!(try_session(
        &client,
        "new-analyst",
        first.credential.as_bytes(),
        "old-key"
    )
    .await
    .is_err());
    let analyst = try_session(
        &client,
        "new-analyst",
        second.credential.as_bytes(),
        "new-key",
    )
    .await
    .unwrap();
    assert_eq!(
        read(analyst.clone(), "analyst-new-key")
            .await
            .unwrap()
            .revision,
        start + 2
    );

    // The person making changes cannot remove themself.
    assert_eq!(
        code(
            client
                .call_operation::<AccessApply>(
                    &admin,
                    ChangeAccess {
                        expected_revision: start + 2,
                        changes: vec![AccessChange::RemovePrincipal {
                            principal_id: id("principals-admin"),
                        }],
                    },
                    write_options("self", "remove-self"),
                )
                .await
                .unwrap_err()
        ),
        ErrorCode::InvalidArgument
    );

    // Removing the analyst ends its session and its key.
    let removed = client
        .call_operation::<AccessApply>(
            &admin,
            ChangeAccess {
                expected_revision: start + 2,
                changes: vec![AccessChange::RemovePrincipal {
                    principal_id: id("new-analyst"),
                }],
            },
            write_options("remove", "remove-analyst"),
        )
        .await
        .unwrap();
    assert!(removed.issued.is_empty());
    assert!(!removed
        .access
        .principals
        .iter()
        .any(|principal| principal.id == id("new-analyst")));
    assert!(read(analyst, "removed-session").await.is_err());
    assert!(try_session(
        &client,
        "new-analyst",
        second.credential.as_bytes(),
        "removed-key"
    )
    .await
    .is_err());

    let _ = shutdown.send(());
    task.await.unwrap().unwrap();
}
