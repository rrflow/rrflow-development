//! Thin installed-product adapter over the engine, server, and generated SDK.
//!
//! This module owns no lifecycle state. Plans, installed records, credentials,
//! storage, and verification remain engine-owned; the CLI only translates
//! explicit operator arguments and renders typed results.

use crate::command::{
    AttachAction, Command, Execution, InstallAction, InstallMode, RepairAction, RestoreAction,
    VerifyLevel,
};
use rrd_client::{ClientConfig, RequestOptions, RrdClient};
use rrd_contract::{
    CanonicalId, CloseSession, CreateSession, InstallationTargetKind, RestorePublicationPlan,
    SessionLimits, PROTOCOL, PROTOCOL_VERSION,
};
use rrd_engine::{
    digest, InstallationPreview, InstallationVerificationStatus, InstanceRegistration,
    InstanceRegistry, InstanceRegistryListing, RrdEngine, ServiceError, ServingStopState,
};
use rrd_server::RrdHttpServer;
use serde::Serialize;
use std::error::Error;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_INSTALLATION_PLAN_BYTES: u64 = 8 * 1024 * 1024;

type BoxError = Box<dyn Error>;
mod attaching;
mod configuration;
mod deleting;
mod endpoint_credentials;
mod host_event;
mod instances;
mod namespaces;
mod serving;
mod upgrading;
mod working;

use instances::{instances, resolve_registry, stop, update_registry, RegistryUpdate};
use serving::serve;

#[derive(Debug, Serialize)]
struct VersionReport {
    product: &'static str,
    product_version: &'static str,
    protocol: &'static str,
    protocol_version: u16,
    installation_plan_contract_version: u16,
    release_stage: &'static str,
    build: crate::build_identity::BuildReport,
}

/// Where this user's instance registry is and how long to wait for its lock,
/// as the command line named them. What is not named comes from the
/// environment or the engine's defaults.
#[derive(Debug, Clone, Copy)]
pub struct RegistryOptions<'a> {
    pub root: Option<&'a Path>,
    pub lock_wait_ms: Option<u64>,
}

/// The `install apply` answer: the engine's installation result, whose own
/// members `result_sha256` binds, and beside them what this adapter did with
/// the instance registry.
#[derive(Debug, Serialize)]
struct InstallApplyReport<'a> {
    #[serde(flatten)]
    installation: &'a rrd_contract::InstallationResult,
    instance_registry: &'a RegistryUpdate,
}

#[derive(Debug, Serialize)]
struct UiDiscoveryReport {
    status: &'static str,
    url: String,
    project_root: String,
    openapi_sha256: String,
    authentication: AuthenticatedReady,
    readiness: rrd_contract::Readiness,
    capabilities: rrd_contract::ServiceCapabilities,
    endpoint_catalogue: rrd_contract::EndpointCatalogue,
    openapi: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct AuthenticatedReady {
    principal_id: String,
    session_created: bool,
    session_closed: bool,
}

pub fn execute(
    command: &Command,
    json: bool,
    instance_registry: RegistryOptions<'_>,
) -> Result<Execution, BoxError> {
    match command {
        Command::UserConfiguration { action } => configuration::execute(action),
        Command::Version => version(json),
        Command::Install { action } => install(action, json, instance_registry),
        Command::Serve {
            project,
            bind,
            endpoint_credentials,
            stop_poll_interval_ms,
            test_distribution_executable,
        } => serve(
            project,
            *bind,
            endpoint_credentials.as_deref(),
            Duration::from_millis(*stop_poll_interval_ms),
            test_distribution_executable.as_deref(),
            json,
            instance_registry,
        ),
        Command::Stop {
            project,
            every_project,
            wait_ms,
            poll_interval_ms,
        } => stop(
            project,
            *every_project,
            Duration::from_millis(*wait_ms),
            Duration::from_millis(*poll_interval_ms),
            json,
        ),
        Command::Attach { action } => attaching::attach(action, json, instance_registry),
        Command::Namespace { action } => namespaces::namespace(action, json, instance_registry),
        Command::Instances => instances(json, instance_registry),
        Command::Ready {
            project,
            address,
            served_as,
        } => ready(project, *address, served_as.as_deref(), json),
        Command::HostEvent {
            project,
            host,
            address,
            served_as,
        } => host_event::host_event(project, host, *address, served_as.as_deref()),
        Command::Verify {
            project,
            level,
            test_distribution_executable,
        } => verify(
            project,
            *level,
            test_distribution_executable.as_deref(),
            json,
        ),
        Command::Delete { action } => deleting::delete(action, json, instance_registry),
        Command::Upgrade { action } => upgrading::upgrade(action, json),
        Command::Worker { action } => working::worker(action, json),
        Command::Restore { action } => restore(action, json),
        Command::Repair { action } => repair(action),
    }
}

fn repair(action: &RepairAction) -> Result<Execution, BoxError> {
    match action {
        RepairAction::Plan {
            project,
            test_distribution_executable,
        } => {
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let plan = RrdEngine::plan_installed_tail_repair(project, &executable)?;
            Ok(serde_json::to_string_pretty(&plan)?.into())
        }
        RepairAction::Apply {
            project,
            plan,
            expect,
            test_distribution_executable,
        } => {
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            if std::fs::symlink_metadata(plan)?.file_type().is_symlink() {
                return Err("repair plan must not be a symlink".into());
            }
            let file = std::fs::File::open(plan)?;
            let metadata = file.metadata()?;
            if !metadata.is_file() || metadata.len() > MAX_INSTALLATION_PLAN_BYTES {
                return Err("repair plan must be a bounded regular file".into());
            }
            let mut bytes = Vec::with_capacity(metadata.len() as usize);
            file.take(MAX_INSTALLATION_PLAN_BYTES + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() as u64 != metadata.len() {
                return Err("repair plan changed while reading".into());
            }
            let plan: rrd_engine::InstalledTailRepairPlan = serde_json::from_slice(&bytes)?;
            let result =
                RrdEngine::apply_installed_tail_repair(project, &executable, &plan, expect)?;
            tracing::info!(target: "rrflow::installed", operation = "repair.apply",
                plan_sha256 = %result.plan_sha256, discarded_bytes = result.storage.discarded_bytes,
                idempotent_replay = result.idempotent_replay, "installed tail repair completed");
            Ok(serde_json::to_string_pretty(&result)?.into())
        }
    }
}

fn restore(action: &RestoreAction, json: bool) -> Result<Execution, BoxError> {
    match action {
        RestoreAction::Plan {
            project,
            restore,
            backup,
            test_distribution_executable,
        } => {
            let started = Instant::now();
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let restore_id = CanonicalId::new(restore)?;
            let plan =
                RrdEngine::plan_restore_publication(project, &restore_id, backup, &executable)?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "restore.plan",
                plan_sha256 = %plan.plan_sha256,
                restore_id = %plan.restore_id,
                backup_sha256 = %plan.backup_sha256,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            // Like an installation plan, a publication plan is the exact JSON
            // document `restore apply` accepts, whatever the rendering flag.
            Ok(serde_json::to_string_pretty(&plan)?.into())
        }
        RestoreAction::Apply {
            project,
            plan,
            expect,
            test_distribution_executable,
        } => {
            let started = Instant::now();
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let plan = read_publication_plan(plan)?;
            let result = RrdEngine::apply_restore_publication(
                project,
                &plan,
                expect,
                wall_clock_millis()?,
                &executable,
            )?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "restore.apply",
                plan_sha256 = %result.plan_sha256,
                runtime_cursor = result.runtime_cursor,
                control_journal_sequence = result.control_journal_sequence,
                idempotent_replay = result.idempotent_replay,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            let text = render(
                &result,
                json,
                format!(
                    "RRFlow restore published: {}\npublished root: {}\nquarantined root: {}\nruntime cursor: {}\ncontrol journal: {}\nidempotent replay: {}",
                    result.plan_sha256,
                    result.published_root,
                    result.quarantine_root,
                    result.runtime_cursor,
                    result.control_journal_sequence,
                    result.idempotent_replay,
                ),
            )?;
            Ok(Execution {
                text,
                success: true,
            })
        }
    }
}

fn version(json: bool) -> Result<Execution, BoxError> {
    let report = VersionReport {
        product: "RRFlow",
        product_version: env!("CARGO_PKG_VERSION"),
        protocol: PROTOCOL,
        protocol_version: PROTOCOL_VERSION,
        installation_plan_contract_version: rrd_contract::INSTALLATION_PLAN_CONTRACT_VERSION,
        release_stage: "pre-release",
        build: crate::build_identity::report()?,
    };
    Ok(render(
        &report,
        json,
        format!(
            "RRFlow {} (pre-release; {} protocol v{})",
            report.product_version, report.protocol, report.protocol_version
        ),
    )?
    .into())
}

fn install(
    action: &InstallAction,
    json: bool,
    instance_registry: RegistryOptions<'_>,
) -> Result<Execution, BoxError> {
    match action {
        InstallAction::Identity => Ok(serde_json::to_string_pretty(&serde_json::json!({
            "installation_identity": RrdEngine::generate_installation_identity()?,
        }))?
        .into()),
        InstallAction::AttunementSchema => {
            Ok(serde_json::to_string_pretty(&rrd_engine::attunement_proposal_schema()?)?.into())
        }
        InstallAction::Discover { project, profile } => {
            let discovery = RrdEngine::discover_nested_repositories(project, profile)?;
            Ok(serde_json::to_string_pretty(&discovery)?.into())
        }
        InstallAction::Plan {
            project,
            mode,
            identity,
            profile,
            configuration,
            attunement_proposal,
            allow_project_source_read,
            follow_interval_ms,
            test_distribution_executable,
        } => {
            let started = Instant::now();
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let proposal = attunement_proposal
                .as_deref()
                .map(rrd_engine::load_attunement_proposal)
                .transpose()?;
            let preview = RrdEngine::plan_installation_with_options(
                project,
                target_kind(*mode),
                identity,
                profile,
                configuration.as_deref(),
                rrd_engine::InstallationPlanningOptions {
                    attunement_proposal: proposal,
                    allow_project_source_read: *allow_project_source_read,
                    attunement_follow: follow_interval_ms
                        .map(|interval_ms| rrd_contract::AttunementFollowPolicy { interval_ms }),
                },
                &executable,
            )?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "install.plan",
                plan_sha256 = %preview.installation.plan_sha256,
                profile_sha256 = %preview.installation.profile_sha256,
                action_count = preview.installation.actions.len(),
                managed_path_count = preview.installation.managed_paths.len(),
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            // A plan is an executable machine contract even when the operator
            // did not request global JSON rendering, so stdout is always the
            // exact JSON document accepted by `install apply`.
            Ok(serde_json::to_string_pretty(&preview)?.into())
        }
        InstallAction::Apply {
            project,
            mode,
            plan,
            expect,
            test_distribution_executable,
        } => {
            let started = Instant::now();
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let preview = read_installation_plan(plan)?;
            let result = RrdEngine::apply_installation(
                project,
                target_kind(*mode),
                &preview,
                expect,
                &executable,
            )?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "install.apply",
                plan_sha256 = %result.plan_sha256,
                runtime_cursor = result.runtime_cursor,
                control_journal_sequence = result.control_journal_sequence,
                idempotent_replay = result.idempotent_replay,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            let map = project_map_line(project);
            let registry = update_registry(instance_registry, "install.apply", |registry| {
                registry.record_installed(project)
            });
            let text = render(
                &InstallApplyReport {
                    installation: &result,
                    instance_registry: &registry,
                },
                json,
                format!(
                    "RRFlow installed: {}\ninstance: {}\nruntime cursor: {}\ncontrol journal: {}\nidempotent replay: {}\n{map}\n{}",
                    result.plan_sha256,
                    preview.installation.target.instance_id,
                    result.runtime_cursor,
                    result.control_journal_sequence,
                    result.idempotent_replay,
                    registry.line(),
                ),
            )?;
            Ok(Execution {
                text,
                success: true,
            })
        }
    }
}

/// Refresh the project's map and describe the outcome in one line. A map is
/// a replaceable projection, so a failure is reported and never blocks.
fn project_map_line(project: &Path) -> String {
    match RrdEngine::refresh_project_map(project) {
        Ok(map) => format!(
            "project map: {} ({} files{})",
            map.path.display(),
            map.files,
            if map.changed { ", updated" } else { "" }
        ),
        Err(error) => {
            tracing::warn!(
                target: "rrflow::installed",
                operation = "project_map.refresh",
                error = %error,
                "project map was not refreshed"
            );
            format!("project map: not refreshed ({error})")
        }
    }
}

fn ready(
    project: &Path,
    address: Option<std::net::SocketAddr>,
    served_as: Option<&str>,
    json: bool,
) -> Result<Execution, BoxError> {
    let started = Instant::now();
    let now = wall_clock_millis()?;
    let invocation = format!("{now}-{}", std::process::id());
    let locator = RrdEngine::read_project_locator(project)?;
    let record = RrdEngine::read_serving_record(project)?;
    let (address, recorded) = match address {
        Some(address) => (address, false),
        None => {
            let record = record.as_ref().ok_or(
                "no served endpoint is recorded for this project; start it with `rrflow serve`",
            )?;
            (record.address()?, true)
        }
    };
    // The name given wins. Without one, the record of the process that serves
    // this project says the name, when it is the process being proved.
    let recorded_name = record
        .as_ref()
        .filter(|record| record.address().ok() == Some(address))
        .and_then(|record| record.served_as.clone());
    let served_as = served_as.map(str::to_owned).or(recorded_name);
    let project_root = std::fs::canonicalize(project)?.display().to_string();
    let credential = RrdEngine::read_installed_api_key(project)?;
    let client = RrdClient::connect_local(
        address,
        locator.identity.instance_id,
        ClientConfig::default(),
    )?;
    let client = match &served_as {
        Some(name) => client.for_project(rrd_contract::ServedProjectName::parse(name)?),
        None => client,
    };
    let proof = runtime()?.block_on(async {
        let session = client
            .create_session(
                credential.principal_id.clone(),
                credential.credential(),
                CreateSession {
                    limits: SessionLimits {
                        idle_timeout_ms: 30_000,
                        absolute_timeout_ms: 60_000,
                        max_open_transactions: 1,
                    },
                },
                RequestOptions::mutation(
                    &format!("ready-session-request-{invocation}"),
                    &format!("ready-session-operation-{invocation}"),
                    &format!("ready-session-idempotency-{invocation}"),
                )?,
            )
            .await?;
        let discovery = async {
            Ok::<_, rrd_client::Error>((
                client.readiness().await?,
                client.capabilities().await?,
                client.endpoint_catalogue().await?,
                client.openapi_document().await?,
            ))
        }
        .await;
        let closed = client
            .close_session(
                &session,
                CloseSession {},
                RequestOptions::mutation(
                    &format!("ready-close-request-{invocation}"),
                    &format!("ready-close-operation-{invocation}"),
                    &format!("ready-close-idempotency-{invocation}"),
                )?,
            )
            .await;
        let discovery = discovery?;
        closed?;
        Ok::<_, rrd_client::Error>(discovery)
    });
    let (readiness, capabilities, endpoint_catalogue, openapi) =
        proof.map_err(|error| -> BoxError {
            if recorded {
                format!("the served endpoint recorded at http://{address} is not ready: {error}")
                    .into()
            } else {
                error.into()
            }
        })?;
    let openapi_sha256 = digest::sha256_hex(&serde_json::to_vec(&openapi)?);
    let report = UiDiscoveryReport {
        status: "ready",
        url: format!("http://{address}"),
        project_root,
        openapi_sha256,
        authentication: AuthenticatedReady {
            principal_id: credential.principal_id.to_string(),
            session_created: true,
            session_closed: true,
        },
        readiness,
        capabilities,
        endpoint_catalogue,
        openapi,
    };
    tracing::info!(
        target: "rrflow::installed",
        operation = "ready",
        instance_id = %report.capabilities.instance.id,
        runtime_cursor = report.readiness.runtime_cursor,
        endpoint_count = report.endpoint_catalogue.endpoints.len(),
        websocket_endpoint_count = report.endpoint_catalogue.websocket_endpoints.len(),
        openapi_sha256 = %report.openapi_sha256,
        elapsed_ms = started.elapsed().as_millis() as u64,
        "installed lifecycle operation completed"
    );
    let human = format!(
        "RRFlow ready at {}\ninstance: {}\nruntime cursor: {}\nHTTP operations: {}\nWebSocket operations: {}\nOpenAPI: {}",
        report.url,
        report.capabilities.instance.id,
        report.readiness.runtime_cursor,
        report.endpoint_catalogue.endpoints.len(),
        report.endpoint_catalogue.websocket_endpoints.len(),
        report.openapi_sha256,
    );
    Ok(Execution {
        text: render(&report, json, human)?,
        success: true,
    })
}

fn verify(
    project: &Path,
    level: VerifyLevel,
    distribution_executable: Option<&Path>,
    json: bool,
) -> Result<Execution, BoxError> {
    let started = Instant::now();
    let executable = distribution_executable_path(distribution_executable)?;
    let (operation, report) = match level {
        VerifyLevel::Quick => (
            "verify.quick",
            RrdEngine::inspect_installed(project, &executable)?,
        ),
        VerifyLevel::Full => (
            "verify.full",
            RrdEngine::verify_installed(project, &executable)?,
        ),
    };
    tracing::info!(
        target: "rrflow::installed",
        operation,
        instance_id = %report.instance_id,
        plan_sha256 = %report.plan_sha256,
        runtime_cursor = report.runtime_cursor,
        control_journal_sequence = report.control_journal_sequence,
        attunement_source_current = report.attunement_source_current,
        clock_status = ?report.clock.status,
        clock_observed_at_unix_ms = report
            .clock
            .observation
            .as_ref()
            .map(|observation| observation.observed_at_unix_ms),
        clock_anchor_unix_ms = report.clock.anchor.observed_at_unix_ms,
        clock_rollback_ms = report.clock.rollback_ms,
        clock_maximum_rollback_ms = report.clock.maximum_rollback_ms,
        physical_file_count = report.physical.physical.files.len(),
        physical_bytes = report.physical.physical.total_bytes,
        elapsed_ms = started.elapsed().as_millis() as u64,
        "installed lifecycle operation completed"
    );
    let passed_checks = report.checks.iter().filter(|check| check.passed).count();
    let success = report.status == InstallationVerificationStatus::Passed;
    let mut human = format!(
        "RRFlow installation verification: {:?}\ninstance: {}\nplan: {}\nattunement source current: {}\nclock: {:?}\nclock anchor: {}\nclock rollback: {:?} ms\nruntime cursor: {}\ncontrol journal: {}\nchecks: {}/{} passed",
        report.status,
        report.instance_id,
        report.plan_sha256,
        report.attunement_source_current,
        report.clock.status,
        report.clock.anchor.observed_at_unix_ms,
        report.clock.rollback_ms,
        report.runtime_cursor,
        report.control_journal_sequence,
        passed_checks,
        report.checks.len(),
    );
    if let Some(tables) = &report.tables {
        human.push_str(&format!("\ntables counted again: {}", tables.counted));
        for differing in &tables.differing {
            human.push_str(&format!(
                "\n  {}: {} rows kept, {} counted, {} copies that are not the newest version",
                differing.table,
                differing.kept_rows,
                differing.counted_rows,
                differing.differing_rows,
            ));
        }
    }
    Ok(Execution {
        text: render(&report, json, human)?,
        success,
    })
}

fn wall_clock_millis() -> Result<u64, BoxError> {
    let elapsed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| std::io::Error::other("host clock is before the Unix epoch"))?;
    let millis = u64::try_from(elapsed.as_millis())
        .map_err(|_| std::io::Error::other("host clock is outside RRFlow's range"))?;
    if millis == 0 {
        return Err(std::io::Error::other("host clock is at the Unix epoch").into());
    }
    Ok(millis)
}

fn read_installation_plan(path: &Path) -> Result<InstallationPreview, BoxError> {
    let metadata = std::fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() > MAX_INSTALLATION_PLAN_BYTES
    {
        return Err("installation plan must be a bounded regular file, not a symlink".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    std::fs::File::open(path)?
        .take(MAX_INSTALLATION_PLAN_BYTES + 1)
        .read_to_end(&mut bytes)?;
    let preview: InstallationPreview = serde_json::from_slice(&bytes)?;
    preview.validate()?;
    Ok(preview)
}

/// The bytes of a plan file a person was given.
fn read_plan_file(path: &Path) -> Result<Vec<u8>, BoxError> {
    let metadata = std::fs::symlink_metadata(path)?;
    if metadata.file_type().is_symlink()
        || !metadata.is_file()
        || metadata.len() > MAX_INSTALLATION_PLAN_BYTES
    {
        return Err("a plan must be a bounded regular file, not a symlink".into());
    }
    let mut bytes = Vec::with_capacity(metadata.len() as usize);
    std::fs::File::open(path)?
        .take(MAX_INSTALLATION_PLAN_BYTES + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn read_publication_plan(path: &Path) -> Result<RestorePublicationPlan, BoxError> {
    let plan: RestorePublicationPlan = serde_json::from_slice(&read_plan_file(path)?)?;
    plan.validate()?;
    Ok(plan)
}

fn target_kind(mode: InstallMode) -> InstallationTargetKind {
    match mode {
        InstallMode::Fresh => InstallationTargetKind::FreshProject,
        InstallMode::Existing => InstallationTargetKind::ExistingProject,
    }
}

fn distribution_executable_path(path: Option<&Path>) -> Result<PathBuf, BoxError> {
    if let Some(path) = path {
        if !cfg!(debug_assertions) {
            return Err("the test distribution surrogate is disabled in release builds".into());
        }
        return Ok(path.to_owned());
    }
    std::env::current_exe().map_err(Into::into)
}

fn runtime() -> Result<tokio::runtime::Runtime, BoxError> {
    Ok(tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?)
}

fn render<T: Serialize>(value: &T, json: bool, human: String) -> Result<String, BoxError> {
    if json {
        Ok(serde_json::to_string_pretty(value)?)
    } else {
        Ok(human)
    }
}
