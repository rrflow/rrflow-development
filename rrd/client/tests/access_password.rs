//! Signing in with a name and a password, over HTTP: a password is set as a
//! verifier, signs in, is throttled when guessed, and ends sessions when changed.
//! Uses only this test's temporary installed engram; nothing outside it is called.

use rrd_client::operations::{AccessApply, AccessRead};
use rrd_client::{ClientConfig, Error, RequestOptions, RrdClient, Session};
use rrd_contract::{
    AccessChange, AccessGrant, AccessPrincipalKind, CanonicalId, ChangeAccess, CreateSession,
    ErrorCode, InstallationManagedPathKind, InstallationTargetKind, NewAccessPrincipal,
    PasswordAlgorithm, PasswordVerifier, ReadAccess, ResourceId, ResourceKind, ResourcePath,
    SecurityAction, SessionLimits, MIN_PASSWORD_ITERATIONS,
};
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use rrflow_core::digest;
use rrflow_kv::RrflowKvStore;
use rrflow_security::{Action, Principal, PrincipalKind, ResourceGrant, SecurityRepository};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const ADMIN_KEY: &[u8] = b"test-password-admin-key";
const USER_KEY: &[u8] = b"test-password-user-key";
const FIRST: &str = "correct horse battery staple";
const SECOND: &str = "an entirely different passphrase";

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

/// Signs in with a name and a password; each call is its own request.
async fn sign_in(
    client: &RrdClient,
    principal: &str,
    password: &str,
    label: &str,
) -> Result<Session, Error> {
    client
        .create_session_with_password(
            id(principal),
            password,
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

#[tokio::test]
async fn a_password_is_set_signs_in_is_throttled_and_ends_sessions_when_changed() {
    let temporary = tempfile::tempdir().unwrap();
    let project = temporary.path().join("disposable-access-password-project");
    std::fs::create_dir_all(&project).unwrap();
    let executable = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let preview = RrdEngine::plan_installation(
        &project,
        InstallationTargetKind::ExistingProject,
        &digest::sha256_hex(b"access-password-installed-test"),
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
            "password-admin",
            PrincipalKind::User,
            ADMIN_KEY,
            vec![
                grant(Action::SessionCreate, &instance),
                grant(Action::SecurityRead, &instance),
                grant(Action::SecurityAdmin, &instance),
            ],
        ),
        principal(
            "password-user",
            PrincipalKind::User,
            USER_KEY,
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
            "access-password-test",
            "request-test-security",
            "operation-test-security",
        )
        .unwrap();
    drop(storage);
    let mut revision = installed + 1;

    let server = RrdHttpServer::bind(
        RrdEngine::open_installed(&project, &executable).unwrap(),
        "127.0.0.1:0".parse().unwrap(),
    )
    .unwrap();
    let client = RrdClient::connect_local(
        server.local_addr(),
        instance.clone(),
        ClientConfig {
            request_timeout: Duration::from_secs(60),
            ..ClientConfig::default()
        },
    )
    .unwrap();
    let (shutdown, receiver) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(server.serve_until(async move {
        let _ = receiver.await;
    }));
    let admin = session(&client, "password-admin", ADMIN_KEY).await;
    let by_key = session(&client, "password-user", USER_KEY).await;
    let read = |session: Session, label: &'static str| {
        let client = &client;
        async move {
            client
                .call_operation::<AccessRead>(&session, ReadAccess {}, read_options(label))
                .await
        }
    };
    let mut apply = async |changes: Vec<AccessChange>, label: &'static str| {
        let result = client
            .call_operation::<AccessApply>(
                &admin,
                ChangeAccess {
                    expected_revision: revision,
                    changes,
                },
                write_options(label, label),
            )
            .await;
        if result.is_ok() {
            revision += 1;
        }
        result
    };
    let verifier = |password: &str, salt: u8| {
        PasswordVerifier::derive(password, &[salt; 16], MIN_PASSWORD_ITERATIONS).unwrap()
    };
    let has_password = |access: &rrd_contract::AccessSnapshot, name: &str| {
        access
            .principals
            .iter()
            .find(|principal| principal.id == id(name))
            .unwrap()
            .has_password
    };

    // Nobody has a password yet, so none signs in.
    assert_eq!(
        code(
            sign_in(&client, "password-user", FIRST, "before")
                .await
                .unwrap_err()
        ),
        ErrorCode::Unauthenticated
    );

    // A verifier too cheap to resist guessing is refused.
    let weak = PasswordVerifier {
        algorithm: PasswordAlgorithm::Pbkdf2HmacSha256,
        iterations: 1_000,
        salt: "ab".repeat(16),
        hash: "cd".repeat(32),
    };
    // The client will not even send it; the engine applies the same check.
    let refused = apply(
        vec![AccessChange::SetPassword {
            principal_id: id("password-user"),
            verifier: weak,
        }],
        "weak",
    )
    .await
    .unwrap_err();
    assert!(
        matches!(&refused, Error::Contract(message) if message.contains("600000")),
        "{refused:?}"
    );

    // The administrator sets the password by sending its verifier.
    let first = verifier(FIRST, 7);
    let set = apply(
        vec![AccessChange::SetPassword {
            principal_id: id("password-user"),
            verifier: first.clone(),
        }],
        "set",
    )
    .await
    .unwrap();
    assert!(has_password(&set.access, "password-user"));
    assert!(!has_password(&set.access, "password-admin"));
    let wire = serde_json::to_string(&read(admin.clone(), "after-set").await.unwrap()).unwrap();
    for secret in [FIRST, first.hash.as_str(), first.salt.as_str()] {
        assert!(!wire.contains(secret));
    }

    // What the principal signs in with changed, so the session it had ends.
    assert!(read(by_key, "old-key-session").await.is_err());

    // The name and the password open a session that does what was granted.
    let by_password = sign_in(&client, "password-user", FIRST, "first")
        .await
        .unwrap();
    assert!(has_password(
        &read(by_password.clone(), "by-password").await.unwrap(),
        "password-user"
    ));
    assert_eq!(
        code(
            sign_in(&client, "password-user", "not the password!", "wrong")
                .await
                .unwrap_err()
        ),
        ErrorCode::Unauthenticated
    );
    // A name that does not exist is refused the same way.
    assert_eq!(
        code(
            sign_in(&client, "nobody-at-all", FIRST, "nobody")
                .await
                .unwrap_err()
        ),
        ErrorCode::Unauthenticated
    );

    // A new password replaces the old one and ends the session opened with it.
    apply(
        vec![AccessChange::SetPassword {
            principal_id: id("password-user"),
            verifier: verifier(SECOND, 9),
        }],
        "change",
    )
    .await
    .unwrap();
    assert!(read(by_password, "old-password-session").await.is_err());
    assert_eq!(
        code(
            sign_in(&client, "password-user", FIRST, "old")
                .await
                .unwrap_err()
        ),
        ErrorCode::Unauthenticated
    );
    sign_in(&client, "password-user", SECOND, "second")
        .await
        .unwrap();

    // Guessing is held back: six wrong passwords in a row, and then even the
    // right one is refused without being checked.
    apply(
        vec![
            AccessChange::AddPrincipal {
                principal: NewAccessPrincipal {
                    id: id("password-guessed"),
                    kind: AccessPrincipalKind::User,
                    role_ids: Default::default(),
                    grants: vec![AccessGrant {
                        action: SecurityAction::SessionCreate,
                        resource_prefix: ResourcePath {
                            segments: vec![ResourceId::new(
                                ResourceKind::Instance,
                                instance.as_str(),
                            )
                            .unwrap()],
                        },
                        data_policy: None,
                    }],
                    expires_at_unix_ms: None,
                },
            },
            AccessChange::SetPassword {
                principal_id: id("password-guessed"),
                verifier: verifier(FIRST, 11),
            },
        ],
        "guessed",
    )
    .await
    .unwrap();
    for attempt in 0..6 {
        assert_eq!(
            code(
                sign_in(
                    &client,
                    "password-guessed",
                    "wrong wrong wrong",
                    &format!("guess-{attempt}")
                )
                .await
                .unwrap_err()
            ),
            ErrorCode::Unauthenticated,
            "guess {attempt}"
        );
    }
    let held = sign_in(&client, "password-guessed", FIRST, "held")
        .await
        .unwrap_err();
    match held {
        Error::Api { error, .. } => {
            assert_eq!(error.code, ErrorCode::ResourceExhausted);
            assert!(error.message.contains("try again in"), "{}", error.message);
        }
        other => panic!("expected a public refusal, got {other:?}"),
    }
    // Holding one principal back does not hold another.
    sign_in(&client, "password-user", SECOND, "not-held")
        .await
        .unwrap();

    // Taking the password away ends signing in with it; there is none to take twice.
    let cleared = apply(
        vec![AccessChange::ClearPassword {
            principal_id: id("password-user"),
        }],
        "clear",
    )
    .await
    .unwrap();
    assert!(!has_password(&cleared.access, "password-user"));
    assert_eq!(
        code(
            sign_in(&client, "password-user", SECOND, "cleared")
                .await
                .unwrap_err()
        ),
        ErrorCode::Unauthenticated
    );
    assert_eq!(
        code(
            apply(
                vec![AccessChange::ClearPassword {
                    principal_id: id("password-user"),
                }],
                "clear-twice"
            )
            .await
            .unwrap_err()
        ),
        ErrorCode::InvalidArgument
    );

    // A removed principal's password goes with it: the same name added again has none.
    let removed = apply(
        vec![AccessChange::RemovePrincipal {
            principal_id: id("password-guessed"),
        }],
        "remove",
    )
    .await
    .unwrap();
    assert!(removed
        .access
        .principals
        .iter()
        .all(|principal| principal.id != id("password-guessed")));

    let _ = shutdown.send(());
    task.await.unwrap().unwrap();
}
