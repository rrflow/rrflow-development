//! The public function operations: a real function published, read and run over HTTP.
//! Uses only this test's temporary installed engram; nothing outside it is called.

use rrd_client::operations::{
    FunctionCatalogueRead, FunctionCatalogueReplace, FunctionExecute, FunctionLineageRead,
    FunctionRuntimeRead,
};
use rrd_client::{ClientConfig, Error, RequestOptions, RrdClient, Session};
use rrd_contract::{
    CanonicalId, CreateSession, ErrorCode, ExecuteFunction, FunctionCatalogue,
    InstallationManagedPathKind, InstallationTargetKind, ListFunctionCatalogue,
    ListFunctionRuntimes, QueryValue, ReadFunctionLineage, ReplaceFunctionCatalogue, ResourceId,
    ResourceKind, ResourcePath, SessionLimits,
};
use rrd_engine::RrdEngine;
use rrd_server::RrdHttpServer;
use rrflow_core::digest;
use rrflow_kv::RrflowKvStore;
use rrflow_security::{Action, Principal, PrincipalKind, ResourceGrant, SecurityRepository};
use serde::Deserialize;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The engine's own conformance fixture: one JavaScript function, an input and
/// the output it must give.
#[derive(Debug, Clone, Deserialize)]
struct Fixture {
    catalogue: FunctionCatalogue,
    execute: ExecuteFunction,
    expected_output: QueryValue,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!(
        "../../../fixtures/rrd-function-conformance-v1.json"
    ))
    .unwrap()
}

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

async fn session(client: &RrdClient, principal: &str, key: &str) -> Session {
    client
        .create_session(
            CanonicalId::new(principal).unwrap(),
            key,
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

fn principal(id: &str, credential: &[u8], instance: &CanonicalId, actions: &[Action]) -> Principal {
    Principal {
        id: CanonicalId::new(id).unwrap(),
        kind: PrincipalKind::Service,
        credential_sha256: digest::sha256_hex(credential),
        credential_revision: 1,
        not_before_unix_ms: 1,
        expires_at_unix_ms: u64::MAX,
        disabled: false,
        role_ids: Default::default(),
        grants: actions
            .iter()
            .map(|action| ResourceGrant {
                action: *action,
                resource_prefix: ResourcePath {
                    segments: vec![
                        ResourceId::new(ResourceKind::Instance, instance.as_str()).unwrap()
                    ],
                },
                data_policy: None,
            })
            .collect(),
    }
}

fn assert_code(error: Error, expected: ErrorCode) {
    match error {
        Error::Api { error, .. } => assert_eq!(error.code, expected),
        other => panic!("expected public {expected:?}, got {other:?}"),
    }
}

#[tokio::test]
async fn a_function_is_published_read_and_run_through_the_public_operations() {
    let fixture = fixture();
    let temporary = tempfile::tempdir().unwrap();
    let project = temporary.path().join("disposable-function-project");
    std::fs::create_dir_all(&project).unwrap();
    let executable = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let preview = RrdEngine::plan_installation(
        &project,
        InstallationTargetKind::ExistingProject,
        &digest::sha256_hex(b"function-operations-installed-test"),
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
    let storage_root = project.join(
        &preview
            .installation
            .managed_path(InstallationManagedPathKind::StorageRoot)
            .relative_path,
    );
    let storage = RrflowKvStore::open(&storage_root).unwrap();
    let repository = SecurityRepository::new(&storage, identity.instance_id.clone());
    let mut security = repository.load().unwrap().unwrap();
    let revision = security.revision;
    security.revision += 1;
    for principal in [
        principal(
            "function-owner",
            b"test-owner-key",
            &identity.instance_id,
            &[
                Action::SessionCreate,
                Action::FunctionCatalogueRead,
                Action::FunctionCatalogueWrite,
                Action::FunctionExecute,
            ],
        ),
        principal(
            "function-reader",
            b"test-reader-key",
            &identity.instance_id,
            &[Action::SessionCreate, Action::FunctionCatalogueRead],
        ),
        principal(
            "function-denied",
            b"test-denied-key",
            &identity.instance_id,
            &[Action::SessionCreate],
        ),
    ] {
        security.principals.insert(principal.id.clone(), principal);
    }
    repository
        .replace(
            revision,
            security,
            2,
            "function-public-test",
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
        identity.instance_id.clone(),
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

    // The catalogue lists the operations, so a client can find them.
    let catalogue = client.endpoint_catalogue().await.unwrap();
    for (operation, path) in [
        ("function-catalogue-read", "/v1/functions/catalogue/read"),
        (
            "function-catalogue-replace",
            "/v1/functions/catalogue/replace",
        ),
        ("function-execute", "/v1/functions/execute"),
        ("function-lineage-read", "/v1/functions/lineage/read"),
        ("function-runtime-read", "/v1/functions/runtimes/read"),
    ] {
        let endpoint = catalogue
            .endpoints
            .iter()
            .find(|endpoint| endpoint.operation.as_str() == operation)
            .unwrap_or_else(|| panic!("{operation} is in the catalogue"));
        assert_eq!(endpoint.path, path);
    }

    let owner = session(&client, "function-owner", "test-owner-key").await;
    let reader = session(&client, "function-reader", "test-reader-key").await;
    let denied = session(&client, "function-denied", "test-denied-key").await;

    // The engine says which runtimes a function may name. What it lists is
    // exactly what the fixture's function carries, so a client that reads
    // this can write a function the engine accepts.
    let runtimes = client
        .call_operation::<FunctionRuntimeRead>(
            &reader,
            ListFunctionRuntimes {},
            read_options("runtimes"),
        )
        .await
        .unwrap();
    assert_eq!(runtimes.runtimes.len(), 2);
    assert_eq!(
        runtimes.max_input_bytes as usize,
        rrd_contract::MAX_FUNCTION_INPUT_BYTES
    );
    let written = &fixture.catalogue.functions[&fixture.execute.function_id].runtime;
    let listed = runtimes
        .runtimes
        .iter()
        .find(|runtime| runtime.runtime == written.kind())
        .expect("the engine lists the fixture function's runtime");
    assert_eq!(&listed.runtime_profile, written.runtime_profile());
    assert_eq!(listed.runtime_build_sha256, written.runtime_build_sha256());
    let artifact = &fixture.catalogue.artifacts[written.artifact_sha256()];
    assert_eq!(listed.artifact_media_type, artifact.media_type);
    assert!(artifact.byte_length <= listed.max_artifact_bytes);
    assert_code(
        client
            .call_operation::<FunctionRuntimeRead>(
                &denied,
                ListFunctionRuntimes {},
                read_options("denied-runtimes"),
            )
            .await
            .unwrap_err(),
        ErrorCode::PermissionDenied,
    );

    // A project with no functions has an empty catalogue at revision 0.
    let empty = client
        .call_operation::<FunctionCatalogueRead>(
            &owner,
            ListFunctionCatalogue {},
            read_options("initial"),
        )
        .await
        .unwrap();
    assert_eq!(empty.revision, 0);
    assert!(empty.functions.is_empty());

    // Each operation has its own permission.
    assert_code(
        client
            .call_operation::<FunctionCatalogueRead>(
                &denied,
                ListFunctionCatalogue {},
                read_options("denied-read"),
            )
            .await
            .unwrap_err(),
        ErrorCode::PermissionDenied,
    );
    let replace = ReplaceFunctionCatalogue {
        expected_revision: 0,
        catalogue: fixture.catalogue.clone(),
    };
    assert_code(
        client
            .call_operation::<FunctionCatalogueReplace>(
                &reader,
                replace.clone(),
                write_options("reader-replace", "reader-replace"),
            )
            .await
            .unwrap_err(),
        ErrorCode::PermissionDenied,
    );

    // The owner publishes the function; the engine answers with what it stored.
    let stored = client
        .call_operation::<FunctionCatalogueReplace>(
            &owner,
            replace.clone(),
            write_options("publish", "publish"),
        )
        .await
        .unwrap();
    assert_eq!(stored, fixture.catalogue);
    let read = client
        .call_operation::<FunctionCatalogueRead>(
            &reader,
            ListFunctionCatalogue {},
            read_options("read-back"),
        )
        .await
        .unwrap();
    assert_eq!(read, fixture.catalogue);
    assert!(read.functions.contains_key(&fixture.execute.function_id));

    // Publishing the same catalogue again changes nothing and answers the same.
    let repeated = client
        .call_operation::<FunctionCatalogueReplace>(
            &owner,
            replace,
            write_options("publish-again", "publish-again"),
        )
        .await
        .unwrap();
    assert_eq!(repeated, fixture.catalogue);

    // A replacement that expects a revision that is not the current one is refused.
    let mut ahead = fixture.catalogue.clone();
    ahead.revision = 6;
    assert_code(
        client
            .call_operation::<FunctionCatalogueReplace>(
                &owner,
                ReplaceFunctionCatalogue {
                    expected_revision: 5,
                    catalogue: ahead,
                },
                write_options("stale-publish", "stale-publish"),
            )
            .await
            .unwrap_err(),
        ErrorCode::Conflict,
    );

    // Where the next revision of a name begins is read with the catalogue's
    // own permission.
    let lineage = ReadFunctionLineage {
        functions: [
            fixture.execute.function_id.clone(),
            CanonicalId::new("no-such-function").unwrap(),
        ]
        .into(),
        transaction_bindings: Default::default(),
    };
    let heads = client
        .call_operation::<FunctionLineageRead>(&reader, lineage.clone(), read_options("lineage"))
        .await
        .unwrap();
    let stored = &fixture.catalogue.functions[&fixture.execute.function_id];
    assert_eq!(heads.catalogue_revision, fixture.catalogue.revision);
    assert_eq!(
        heads.functions.len(),
        1,
        "a name that never was is left out"
    );
    let head = &heads.functions[&fixture.execute.function_id];
    assert_eq!(
        (head.revision, &head.sha256),
        (stored.revision, &stored.sha256())
    );
    assert_code(
        client
            .call_operation::<FunctionLineageRead>(&denied, lineage, read_options("no-lineage"))
            .await
            .unwrap_err(),
        ErrorCode::PermissionDenied,
    );

    // A reader may not run it; the owner runs it and gets the fixture's output.
    assert_code(
        client
            .call_operation::<FunctionExecute>(
                &reader,
                fixture.execute.clone(),
                write_options("reader-run", "reader-run"),
            )
            .await
            .unwrap_err(),
        ErrorCode::PermissionDenied,
    );
    let run = client
        .call_operation::<FunctionExecute>(
            &owner,
            fixture.execute.clone(),
            write_options("run", "run"),
        )
        .await
        .unwrap();
    assert_eq!(run.receipt.output, fixture.expected_output);
    assert_eq!(run.receipt.function_id, fixture.execute.function_id);
    assert_eq!(run.receipt.catalogue_revision, fixture.catalogue.revision);
    assert_eq!(run.receipt.catalogue_sha256, fixture.catalogue.sha256());
    assert_eq!(run.receipt.attempts, 1);

    // The same request again returns the stored receipt and runs nothing.
    let again = client
        .call_operation::<FunctionExecute>(
            &owner,
            fixture.execute.clone(),
            write_options("run", "run"),
        )
        .await
        .unwrap();
    assert_eq!(again, run);

    // A function the catalogue does not hold is not found.
    let missing = client
        .call_operation::<FunctionExecute>(
            &owner,
            ExecuteFunction {
                function_id: CanonicalId::new("no-such-function").unwrap(),
                input: fixture.execute.input.clone(),
            },
            write_options("missing", "missing"),
        )
        .await
        .unwrap_err();
    assert_code(missing, ErrorCode::NotFound);

    shutdown.send(()).unwrap();
    task.await.unwrap().unwrap();

    // The published function survives a restart.
    let reopened = RrdEngine::open_installed(&project, &executable).unwrap();
    let server = RrdHttpServer::bind(reopened, "127.0.0.1:0".parse().unwrap()).unwrap();
    let client = RrdClient::connect_local(
        server.local_addr(),
        identity.instance_id.clone(),
        ClientConfig::default(),
    )
    .unwrap();
    let (shutdown, receiver) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(server.serve_until(async move {
        let _ = receiver.await;
    }));
    let reader = session(&client, "function-reader", "test-reader-key").await;
    let after = client
        .call_operation::<FunctionCatalogueRead>(
            &reader,
            ListFunctionCatalogue {},
            read_options("after-restart"),
        )
        .await
        .unwrap();
    assert_eq!(after, fixture.catalogue);
    shutdown.send(()).unwrap();
    task.await.unwrap().unwrap();
}
