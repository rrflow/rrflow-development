//! `rrflow serve`: publish each project's serving record, serve until an
//! interrupt or a stop request, and close every record on every path out.
//!
//! One process serves one project, or several that each have a name. Each
//! project keeps its own directory, engram, identity and serving record; a
//! request names the one it is for in the `x-rrd-project` header.

use super::*;
use rrd_server::ServedProjectArgument;

/// What makes a folder an installed project.
const LOCATOR: &str = ".rrflow/config.toml";

/// One project this process serves.
#[derive(Debug, Serialize)]
pub(super) struct ServedProject {
    /// `namespace::project`, when the process serves it under a name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) served_as: Option<String>,
    pub(super) project_root: String,
    pub(super) instance_id: String,
    pub(super) instance_registry: RegistryUpdate,
}

#[derive(Debug, Serialize)]
pub(super) struct ServeAnnouncement {
    pub(super) status: &'static str,
    pub(super) url: String,
    /// Every project served, in the order given. A request to a process that
    /// serves more than one names its project in the `x-rrd-project` header.
    pub(super) projects: Vec<ServedProject>,
    pub(super) product_version: String,
    pub(super) build: crate::build_identity::BuildReport,
    pub(super) readiness_path: &'static str,
    pub(super) capability_path: &'static str,
    pub(super) endpoint_catalogue_path: &'static str,
    pub(super) openapi_path: &'static str,
}

/// What is known of one project before its record is published.
struct Opened {
    path: PathBuf,
    served_as: Option<String>,
    project_root: String,
    instance_id: String,
    map: String,
}

pub(super) fn serve(
    projects: &[String],
    bind: std::net::SocketAddr,
    endpoint_credentials: Option<&Path>,
    stop_poll_interval: Duration,
    test_distribution_executable: Option<&Path>,
    json: bool,
    instance_registry: RegistryOptions<'_>,
) -> Result<Execution, BoxError> {
    let started = Instant::now();
    let arguments: Vec<ServedProjectArgument> = if projects.is_empty() {
        vec![ServedProjectArgument::parse(".")]
    } else {
        projects
            .iter()
            .map(|value| ServedProjectArgument::parse(value))
            .collect()
    };
    ServedProjectArgument::check(&arguments)?;
    // A named project is served only in a namespace that exists, and is kept
    // there from now on.
    if arguments
        .iter()
        .any(|argument| argument.served_as.is_some())
    {
        let namespaces = resolve_registry(instance_registry)?;
        for argument in &arguments {
            if let Some(name) = &argument.served_as {
                namespaces.place_project(&argument.path, name)?;
            }
        }
    }
    let executable = distribution_executable_path(test_distribution_executable)?;
    // Everything that can fail without an engine is done before a serving
    // record exists, so that failure leaves none behind.
    let build = crate::build_identity::report()?;
    let runtime = runtime()?;
    let mut product_version = String::new();
    let mut opened = Vec::with_capacity(arguments.len());
    let mut engines = Vec::with_capacity(arguments.len());
    let mut publishers = Vec::with_capacity(arguments.len());
    for argument in &arguments {
        let project = argument.path.as_path();
        let locator = RrdEngine::read_project_locator(project)?;
        let project_root = std::fs::canonicalize(project)?.display().to_string();
        #[cfg(feature = "crash-test")]
        if arguments.len() == 1 {
            rrd_engine::crash_test::configure_from_stdin(&project.join(&locator.storage_root))?;
        }
        let mut engine = RrdEngine::open_installed(project, &executable)
            .map_err(|error| engram_open_elsewhere(project, error))?;
        if let Some(path) = endpoint_credentials {
            engine.install_endpoint_credentials(endpoint_credentials::load(path)?)?;
        }
        // Refreshed while this engine holds the writer lock; the map is a
        // replaceable view, so its outcome is reported and never stops serving.
        let map = project_map_line(project);
        // Issued while this engine holds the engram's writer lock, so a record
        // found at publication belongs to a process that no longer runs.
        publishers.push(engine.serving_publisher()?);
        engines.push((argument.served_as.clone(), engine));
        product_version = locator.product_version;
        opened.push(Opened {
            path: argument.path.clone(),
            served_as: argument.served_as.as_ref().map(ToString::to_string),
            project_root,
            instance_id: locator.identity.instance_id.to_string(),
            map,
        });
    }
    let server = if engines.len() == 1 && engines[0].0.is_none() {
        RrdHttpServer::bind(engines.remove(0).1, bind)?
    } else {
        // `check` gave every project a name when there is more than one, and
        // a single named project is served under its name too.
        let named = engines
            .into_iter()
            .map(|(served_as, engine)| {
                served_as
                    .map(|served_as| (served_as, engine))
                    .ok_or("a served project has no name")
            })
            .collect::<Result<Vec<_>, _>>()?;
        RrdHttpServer::bind_projects(named, bind)?
    };
    let address = server.local_addr();
    // Dropping a registration withdraws its record, so a later project that
    // cannot publish leaves no earlier record behind.
    let mut registrations = Vec::with_capacity(publishers.len());
    for (publisher, argument) in publishers.into_iter().zip(&arguments) {
        registrations.push(Arc::new(
            publisher.publish_as(address, argument.served_as.as_ref())?,
        ));
    }
    // The records are published. Every path from here reaches the one
    // shutdown below, which closes them; nothing returns in between.
    let mut registry_recorded = Vec::with_capacity(opened.len());
    let mut registry_lines = Vec::with_capacity(opened.len());
    let served_projects: Vec<ServedProject> = opened
        .iter()
        .map(|project| {
            let update = update_registry(instance_registry, "serve.listening", |registry| {
                registry.record_serving(&project.path, true)
            });
            registry_recorded.push(update.recorded());
            registry_lines.push(update.line());
            ServedProject {
                served_as: project.served_as.clone(),
                project_root: project.project_root.clone(),
                instance_id: project.instance_id.clone(),
                instance_registry: update,
            }
        })
        .collect();
    let mut end = None;
    let served = (|| -> Result<(), BoxError> {
        // Listened for before the announcement is written, so an interrupt
        // sent the moment a supervisor reads it is already caught and ends
        // this server through the one shutdown below.
        let interrupt = {
            let _runtime = runtime.enter();
            rrd_server::Interrupt::listen()?
        };
        let url = format!("http://{address}");
        let text = if json {
            // One line is a deliberate process-supervision contract: callers
            // can parse readiness without guessing where a pretty document
            // ends.
            serde_json::to_string(&ServeAnnouncement {
                status: "listening",
                url,
                projects: served_projects,
                product_version,
                build,
                readiness_path: "/v1/health/ready",
                capability_path: "/v1/capabilities",
                endpoint_catalogue_path: "/v1/schema/endpoints",
                openapi_path: "/v1/schema/openapi",
            })?
        } else {
            let mut text =
                format!("RRFlow listening at {url}\nUI discovery: {url}/v1/schema/openapi");
            for (project, registry_line) in opened.iter().zip(&registry_lines) {
                match &project.served_as {
                    Some(name) => text.push_str(&format!(
                        "\nproject {name}: instance {} at {}",
                        project.instance_id, project.project_root
                    )),
                    None => text.push_str(&format!("\ninstance: {}", project.instance_id)),
                }
                text.push_str(&format!("\n{}\n{registry_line}", project.map));
            }
            text
        };
        let mut stdout = std::io::stdout();
        writeln!(stdout, "{text}")?;
        stdout.flush()?;
        for (project, registration) in opened.iter().zip(&registrations) {
            tracing::info!(
                target: "rrflow::installed",
                operation = "serve.listening",
                instance_id = %project.instance_id,
                served_as = project.served_as.as_deref().unwrap_or(""),
                address = %address,
                serving_record = %registration.record().url,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
        }
        // Ends on an interrupt or on a stop request addressed to any one of
        // the records, and closes every record either way.
        // They are the server's from here: one it stops alone is let go, with
        // the project's folder, while the others are still served.
        let served = runtime.block_on(rrd_server::serve_published_projects(
            server,
            std::mem::take(&mut registrations),
            stop_poll_interval,
            interrupt,
            Some(rrd_server::AttachPolicy {
                distribution_executable: executable.clone(),
            }),
        ));
        let result = served.served;
        end = Some((served.stop_requested, served.closed));
        result.map_err(Into::into)
    })();
    // One shutdown for an interrupt, a stop request and a failed announcement.
    // The server and its engines have gone with the block above; a path that
    // never served closes the records here.
    let (stop_requested, closed) = end.unwrap_or_else(|| {
        (
            false,
            registrations
                .iter()
                .map(|registration| registration.close())
                .collect(),
        )
    });
    // The registry is brought in line with what each project now holds only
    // after the records are closed, so a registry that is slow or locked never
    // delays what a stop request is waiting for. The closing server has no
    // answer on stdout, so a registry it could not update is a warning line.
    for ((project, recorded), closed) in opened.iter().zip(&registry_recorded).zip(&closed) {
        // One that was stopped alone may have been deleted since.
        let installed = project.path.join(LOCATOR).exists();
        if *recorded && installed {
            let closing = update_registry(instance_registry, "serve.closed", |registry| {
                registry.record_installed(&project.path)
            });
            if !closing.recorded() {
                eprintln!("warning: {}", closing.line());
            }
        }
        tracing::info!(
            target: "rrflow::installed",
            operation = "serve.closed",
            instance_id = %project.instance_id,
            served_as = project.served_as.as_deref().unwrap_or(""),
            address = %address,
            stop_requested,
            serving_record_withdrawn = closed.is_ok(),
            stop_request_removed = closed.as_ref().is_ok_and(|removed| *removed),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "installed lifecycle operation completed"
        );
    }
    served?;
    for closed in closed {
        closed?;
    }
    Ok(Execution {
        text: String::new(),
        success: true,
    })
}

/// Another process holds the engram, so this one fails before binding. Name
/// the endpoint it recorded, if any; only `rrflow ready` can prove it.
pub(super) fn engram_open_elsewhere(project: &Path, error: ServiceError) -> BoxError {
    if !matches!(error, ServiceError::EngramInUse(_)) {
        return error.into();
    }
    match RrdEngine::read_serving_record(project) {
        Ok(Some(record)) => format!(
            "this project's RRFlow engram is already open in another process; its served endpoint is recorded at {}. Run `rrflow ready --project` to prove it.",
            record.url
        )
        .into(),
        _ => "this project's RRFlow engram is already open in another process".into(),
    }
}
