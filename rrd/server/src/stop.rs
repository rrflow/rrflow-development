//! Ending a served engine: an interrupt or the engine's stop request. While
//! it serves, the same look that finds a stop request finds an approved
//! attachment, and the process takes one more project.
//!
//! Every process that serves an installed engram ends the same way. It serves
//! until it is interrupted or until a stop request addressed to the serving
//! record it published appears, then closes that record. A process that serves
//! several projects stops the one a request addresses and goes on with the
//! others; it ends with the last. `rrflow serve` and
//! `rrd-server` both call this one function; neither has a stop of its own.

use crate::{HttpError, ProjectAttacher, RrdHttpServer};
use rrd_engine::{
    RrdEngine, ServiceError, ServingAttachCandidate, ServingRegistration, StoreAddress,
};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Lets a serving process take approved attachments. Without it the process
/// serves the projects it started with and ignores every attachment.
#[derive(Debug, Clone)]
pub struct AttachPolicy {
    /// The installed distribution executable every project is opened with.
    pub distribution_executable: PathBuf,
}

/// One record this process has published.
enum Published {
    Serving(Arc<ServingRegistration>),
    /// This project alone was asked to stop: the task that closes its engine
    /// and then its record. The record itself is the task's, so once it ends
    /// this process holds nothing of the project, not even its folder.
    Stopping(tokio::task::JoinHandle<Result<bool, ServiceError>>),
}

/// The records this process has published, in the order it took the projects.
type Registrations = Arc<Mutex<Vec<Published>>>;

/// The records of the projects still being served.
fn held(registrations: &Registrations) -> Vec<Arc<ServingRegistration>> {
    registrations
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .iter()
        .filter_map(|published| match published {
            Published::Serving(registration) => Some(Arc::clone(registration)),
            Published::Stopping(_) => None,
        })
        .collect()
}

/// The process interrupt, listened for from the moment this is created.
///
/// A server creates one before it announces that it is listening or publishes
/// readiness. An interrupt sent the instant a supervisor reads that line is
/// then already caught, and ends the server through its one clean shutdown.
/// Waiting for the interrupt only once serving starts leaves a gap in which
/// it kills the process outright, with its serving record still published.
pub struct Interrupt {
    #[cfg(unix)]
    signal: tokio::signal::unix::Signal,
    #[cfg(windows)]
    signal: tokio::signal::windows::CtrlC,
}

impl Interrupt {
    /// Starts listening. Call it inside the Tokio runtime that will serve.
    pub fn listen() -> std::io::Result<Self> {
        #[cfg(unix)]
        let signal = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
        #[cfg(windows)]
        let signal = tokio::signal::windows::ctrl_c()?;
        Ok(Self { signal })
    }

    /// Completes when the process has been interrupted since `listen`.
    pub async fn received(&mut self) {
        let _ = self.signal.recv().await;
    }
}

/// How one published serving ended.
#[derive(Debug)]
pub struct PublishedServingEnd {
    /// True when a stop request ended serving, false for an interrupt.
    pub stop_requested: bool,
    pub served: Result<(), HttpError>,
    /// The record's close: an error if it could not be withdrawn, otherwise
    /// whether a stop request addressed to it was there to remove.
    pub closed: Result<bool, ServiceError>,
}

/// Serves until `interrupt` is received or a stop request addressed to
/// `registration` appears, then runs the one clean shutdown either way: the
/// engine closes with the server, the record is withdrawn and the request
/// addressed to it is removed.
///
/// The repository has no filesystem notification dependency, so the request
/// is found by looking every `stop_poll_interval`. Callers take the interval
/// from a flag whose default is `rrd_engine::DEFAULT_STOP_POLL_INTERVAL_MS`.
pub async fn serve_published(
    server: RrdHttpServer,
    registration: Arc<ServingRegistration>,
    stop_poll_interval: Duration,
    interrupt: Interrupt,
) -> PublishedServingEnd {
    let mut end = serve_published_projects(
        server,
        vec![registration],
        stop_poll_interval,
        interrupt,
        None,
    )
    .await;
    PublishedServingEnd {
        stop_requested: end.stop_requested,
        served: end.served,
        closed: end.closed.remove(0),
    }
}

/// How a server of several published projects ended.
#[derive(Debug)]
pub struct PublishedProjectsEnd {
    /// True when the last project's stop request ended serving, false for an
    /// interrupt.
    pub stop_requested: bool,
    pub served: Result<(), HttpError>,
    /// Each record's close: the registrations given, in their order, then one
    /// for each project attached while serving, in the order it was attached.
    pub closed: Vec<Result<bool, ServiceError>>,
}

/// Serves several projects, each with a serving record of its own, until
/// `interrupt` is received or the last of them has been asked to stop. A stop
/// request addressed to one of several stops that project alone: its engine
/// closes, its record is withdrawn, and the others go on being served. An
/// interrupt ends them all.
///
/// With an `attach` policy the process also takes a project whose attachment
/// the operator approved: the same look that finds a stop request finds the
/// pointer in a served project's folder.
pub async fn serve_published_projects(
    server: RrdHttpServer,
    registrations: Vec<Arc<ServingRegistration>>,
    stop_poll_interval: Duration,
    interrupt: Interrupt,
    attach: Option<AttachPolicy>,
) -> PublishedProjectsEnd {
    let stop_requested = Arc::new(AtomicBool::new(false));
    let registrations: Registrations = Arc::new(Mutex::new(
        registrations.into_iter().map(Published::Serving).collect(),
    ));
    let attacher = server.attacher();
    let attaching = attach.map(|policy| Attaching {
        policy,
        attacher: attacher.clone(),
        address: server.local_addr(),
    });
    let served = server
        .serve_until(interrupt_or_stop_request(
            Arc::clone(&registrations),
            stop_poll_interval,
            Arc::clone(&stop_requested),
            interrupt,
            attacher,
            attaching,
        ))
        .await;
    let published = std::mem::take(
        &mut *registrations
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
    );
    let mut closed = Vec::with_capacity(published.len());
    for project in published {
        closed.push(match project {
            // A project stopped on its own closes its record itself.
            Published::Stopping(stopping) => stopping.await.unwrap_or_else(|error| {
                Err(ServiceError::Storage(format!(
                    "stopping the project did not finish: {error}"
                )))
            }),
            Published::Serving(registration) => registration.close(),
        });
    }
    PublishedProjectsEnd {
        stop_requested: stop_requested.load(Ordering::Relaxed),
        served,
        closed,
    }
}

/// Stops one of several served projects, beside the others' work.
fn stop_one(
    attacher: &ProjectAttacher,
    registration: &Arc<ServingRegistration>,
    project: StoreAddress,
    registrations: &Registrations,
) {
    let started = Instant::now();
    let attacher = attacher.clone();
    let closing = Arc::clone(registration);
    let task = tokio::spawn(async move {
        attacher
            .stop(&project)
            .await
            .map_err(|error| ServiceError::Storage(error.to_string()))?;
        // As at the end of the process: the record goes once the engine has.
        let closed = closing.close();
        tracing::info!(
            target: "rrd_server::stop",
            operation = "serve.project_stopped",
            instance_id = %closing.record().instance_id,
            served_as = %project,
            serving_record_withdrawn = closed.is_ok(),
            total_ms = started.elapsed().as_millis() as u64,
            "one project of this serving process stopped"
        );
        closed
    });
    let mut registrations = registrations
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(published) = registrations.iter_mut().find(|published| {
        matches!(published, Published::Serving(serving) if Arc::ptr_eq(serving, registration))
    }) {
        *published = Published::Stopping(task);
    }
}

/// The name a published record serves its project under.
fn served_name(registration: &ServingRegistration) -> Option<StoreAddress> {
    let (namespace, project) = registration
        .record()
        .served_as
        .as_deref()?
        .split_once("::")?;
    StoreAddress::new(namespace, project).ok()
}

/// What a serving process needs to take one more project.
struct Attaching {
    policy: AttachPolicy,
    attacher: ProjectAttacher,
    address: SocketAddr,
}

/// How long each part of one attachment took, for the trace.
#[derive(Debug, Default, Clone, Copy)]
struct AttachTimings {
    approval_ms: u64,
    open_ms: u64,
    prepare_ms: u64,
    publish_ms: u64,
}

impl Attaching {
    /// Opens the approved project, publishes its record and makes it
    /// reachable. The record is published before the project is reachable,
    /// and withdrawn again if it cannot be made so; nothing that can fail
    /// for a reason of the project's own is left after the record.
    fn attach(
        &self,
        candidate: &ServingAttachCandidate,
    ) -> Result<(ServingRegistration, AttachTimings), AttachRefused> {
        let mut timings = AttachTimings::default();
        let mut started = Instant::now();
        let mut lap = |slot: &mut u64| {
            *slot = started.elapsed().as_millis() as u64;
            started = Instant::now();
        };
        let name = candidate.approved().map_err(AttachRefused::from)?;
        lap(&mut timings.approval_ms);
        let engine = RrdEngine::open_installed(
            candidate.project_root(),
            &self.policy.distribution_executable,
        )
        .map_err(AttachRefused::from)?;
        let publisher = engine.serving_publisher().map_err(AttachRefused::from)?;
        lap(&mut timings.open_ms);
        let prepared = self
            .attacher
            .prepare(name.clone(), engine)
            .map_err(AttachRefused::from)?;
        lap(&mut timings.prepare_ms);
        let registration = publisher
            .publish_as(self.address, Some(&name))
            .map_err(AttachRefused::from)?;
        // Dropping the registration withdraws the record, so a project that
        // cannot be made reachable leaves none behind.
        self.attacher
            .commit(prepared)
            .map_err(AttachRefused::from)?;
        lap(&mut timings.publish_ms);
        Ok((registration, timings))
    }
}

/// Why an approved attachment was not carried out, in words for the operator.
#[derive(Debug)]
struct AttachRefused(String);

impl From<ServiceError> for AttachRefused {
    fn from(error: ServiceError) -> Self {
        Self(error.to_string())
    }
}

impl From<HttpError> for AttachRefused {
    fn from(error: HttpError) -> Self {
        Self(error.to_string())
    }
}

/// Carries out the approved attachment a served project's folder points to,
/// if there is one, and answers it either way.
async fn take_attachment(
    attaching: &Arc<Attaching>,
    registration: &Arc<ServingRegistration>,
    registrations: &Registrations,
) {
    let candidate = match registration.attach_requested() {
        Ok(Some(candidate)) => candidate,
        Ok(None) | Err(_) => return,
    };
    let started = Instant::now();
    let work = Arc::clone(attaching);
    let outcome = tokio::task::spawn_blocking(move || {
        let outcome = work.attach(&candidate);
        (candidate, outcome)
    })
    .await;
    let Ok((candidate, outcome)) = outcome else {
        tracing::error!(target: "rrd_server::attach", "the attachment task did not finish");
        return;
    };
    let project = candidate.project_root().display().to_string();
    match outcome {
        Ok((attached, timings)) => {
            let record = attached.record().clone();
            registrations
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(Published::Serving(Arc::new(attached)));
            let acknowledged = candidate.accept().is_ok();
            tracing::info!(
                target: "rrd_server::attach",
                operation = "serve.attached",
                project = %project,
                instance_id = %record.instance_id,
                served_as = record.served_as.as_deref().unwrap_or(""),
                approval_ms = timings.approval_ms,
                open_ms = timings.open_ms,
                prepare_ms = timings.prepare_ms,
                publish_ms = timings.publish_ms,
                total_ms = started.elapsed().as_millis() as u64,
                request_removed = acknowledged,
                "a project was attached to this serving process"
            );
        }
        Err(AttachRefused(reason)) => {
            let answered = candidate.refuse(&reason).is_ok();
            tracing::warn!(
                target: "rrd_server::attach",
                operation = "serve.attach_refused",
                project = %project,
                reason = %reason,
                total_ms = started.elapsed().as_millis() as u64,
                refusal_written = answered,
                "an approved attachment was refused"
            );
        }
    }
}

async fn interrupt_or_stop_request(
    registrations: Registrations,
    poll_interval: Duration,
    stop_requested: Arc<AtomicBool>,
    mut interrupt: Interrupt,
    attacher: ProjectAttacher,
    attaching: Option<Attaching>,
) {
    let attaching = attaching.map(Arc::new);
    let stop_request = async {
        let mut reported = false;
        loop {
            for registration in &held(&registrations) {
                if let Some(attaching) = &attaching {
                    take_attachment(attaching, registration, &registrations).await;
                }
                match registration.stop_requested() {
                    Ok(true) => {
                        // The process ends with its last project, or when
                        // the request asks for all of them.
                        let last = held(&registrations).len() <= 1
                            || registration.process_stop_requested().unwrap_or(false);
                        match served_name(registration) {
                            Some(project) if !last => {
                                stop_one(&attacher, registration, project, &registrations);
                            }
                            _ => return,
                        }
                    }
                    Ok(false) => {}
                    Err(error) if !reported => {
                        reported = true;
                        tracing::warn!(
                            target: "rrd_server::stop",
                            error = %error,
                            "the stop request could not be read; an interrupt still stops this server"
                        );
                    }
                    Err(_) => {}
                }
            }
            tokio::time::sleep(poll_interval).await;
        }
    };
    tokio::select! {
        _ = interrupt.received() => {}
        _ = stop_request => stop_requested.store(true, Ordering::Relaxed),
    }
}
