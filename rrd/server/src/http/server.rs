use super::*;
use rrd_engine::{InProcessRouter, LocalProjectHandle, ProjectBackend, StoreAddress};

pub struct RrdHttpServer {
    listener: TcpListener,
    app: Router,
    projects: Arc<ServedProjects>,
    tls: Option<TlsAcceptor>,
    composition: Composition,
    /// Projects attached or stopped while serving arrive here, to start or
    /// end their upkeep.
    changes: tokio::sync::mpsc::UnboundedReceiver<UpkeepChange>,
    change: tokio::sync::mpsc::UnboundedSender<UpkeepChange>,
}

/// One project joined or left a server that is serving.
enum UpkeepChange {
    Start(Arc<AppState>),
    End(Arc<AppState>),
}

/// What every project of one server shares: how it is presented and secured.
#[derive(Clone)]
struct Composition {
    endpoint_presentation: EndpointPresentation,
    tls_enabled: bool,
    jwt_verification_key: Option<RrdJwtVerificationKey>,
}

/// Attaches a project to a server that is serving, or stops one of its
/// projects. Take it from the server before `serve_until` consumes it.
#[derive(Clone)]
pub struct ProjectAttacher {
    projects: Arc<ServedProjects>,
    composition: Composition,
    change: tokio::sync::mpsc::UnboundedSender<UpkeepChange>,
}

/// A project checked and ready to be served, not yet reachable.
pub struct PreparedProject {
    project: StoreAddress,
    storage_directory: Option<std::path::PathBuf>,
    state: Arc<AppState>,
}

impl ProjectAttacher {
    /// Does everything that can fail before the project is reachable: the
    /// server must serve its projects under names, the name and the storage
    /// directory must be free, and the engine must suit this server.
    pub fn prepare(&self, project: StoreAddress, engine: RrdEngine) -> Result<PreparedProject> {
        if !self.projects.named() {
            return Err(HttpError::Contract(
                "this server serves one project without a name; a server attaches projects only when it serves each under a name".into(),
            ));
        }
        let storage_directory = engine.storage_directory().map(std::path::Path::to_path_buf);
        if let Some(conflict) = self
            .projects
            .conflict(&project, storage_directory.as_deref())
        {
            return Err(HttpError::Contract(conflict));
        }
        let security_enforced = engine
            .security_enforced()
            .map_err(|error| HttpError::Contract(error.to_string()))?;
        let state = project_state(
            &project,
            engine,
            self.composition.endpoint_presentation,
            security_enforced,
            self.composition.tls_enabled,
            self.composition.jwt_verification_key.clone(),
        )?;
        Ok(PreparedProject {
            project,
            storage_directory,
            state: Arc::new(state),
        })
    }

    /// Makes the prepared project reachable and starts its upkeep. It fails
    /// only if another project took the name or the directory since
    /// `prepare`, or the server has stopped.
    pub fn commit(&self, prepared: PreparedProject) -> Result<()> {
        let state = Arc::clone(&prepared.state);
        self.projects
            .attach(prepared.project, prepared.storage_directory, prepared.state)?;
        self.change
            .send(UpkeepChange::Start(state))
            .map_err(|_| HttpError::Contract("the server has stopped".into()))
    }

    /// Stops serving one project and closes its engine; the others go on.
    /// New requests for it are refused at once, its live sockets are closed
    /// at their next look, and this returns once every request it had
    /// admitted has ended and the engine has let go of its storage.
    pub async fn stop(&self, project: &StoreAddress) -> Result<()> {
        let Some(mut state) = self.projects.withdraw(project) else {
            return Err(HttpError::Contract(format!(
                "project {project} is not served"
            )));
        };
        state.stopping.store(true, Ordering::Release);
        // A server that has stopped has ended every upkeep already.
        let _ = self.change.send(UpkeepChange::End(Arc::clone(&state)));
        let state = loop {
            match Arc::try_unwrap(state) {
                Ok(state) => break state,
                Err(held) => state = held,
            }
            tokio::time::sleep(STOP_LOOK_INTERVAL).await;
        };
        tokio::task::spawn_blocking(move || drop(state))
            .await
            .map_err(|error| HttpError::Contract(format!("the engine did not close: {error}")))
    }
}

/// How often a project being stopped looks whether its last request ended.
const STOP_LOOK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(20);

/// In-memory verifier material for RRD-issued HS256 session credentials.
/// Only its SHA-256 is persisted in the security authority.
#[derive(Clone)]
pub struct RrdJwtVerificationKey {
    bytes: Arc<[u8]>,
}

impl RrdJwtVerificationKey {
    pub fn new(bytes: Vec<u8>) -> Result<Self> {
        if bytes.len() < 32 || bytes.len() > 64 * 1024 {
            return Err(HttpError::Contract(
                "JWT verification key must contain 32..=65536 bytes".into(),
            ));
        }
        Ok(Self {
            bytes: Arc::from(bytes),
        })
    }

    pub(super) fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }
}

/// A server identity whose verifier requires a trusted client certificate.
///
/// The inner Rustls configuration is private so a remote RRD listener cannot
/// accidentally be constructed with anonymous TLS.
#[derive(Clone)]
pub struct RrdMutualTlsServerConfig {
    inner: Arc<ServerConfig>,
}

impl RrdMutualTlsServerConfig {
    pub fn new(
        certificate_chain: Vec<CertificateDer<'static>>,
        private_key: PrivateKeyDer<'static>,
        client_roots: RootCertStore,
    ) -> Result<Self> {
        if certificate_chain.is_empty() || client_roots.is_empty() {
            return Err(HttpError::Tls(
                "RRD mTLS requires a certificate chain and client trust roots".into(),
            ));
        }
        let verifier = WebPkiClientVerifier::builder(Arc::new(client_roots))
            .build()
            .map_err(|error| HttpError::Tls(format!("RRD client verifier: {error}")))?;
        let mut inner = ServerConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
            .with_client_cert_verifier(verifier)
            .with_single_cert(certificate_chain, private_key)
            .map_err(|error| HttpError::Tls(format!("RRD server identity: {error}")))?;
        inner.alpn_protocols = vec![b"http/1.1".to_vec()];
        Ok(Self {
            inner: Arc::new(inner),
        })
    }
}

pub(super) struct AppState {
    pub(super) service: RrdEngine,
    pub(super) capabilities: ServiceCapabilities,
    pub(super) jwt_verification_key: Option<RrdJwtVerificationKey>,
    /// Set when this project alone is being stopped: its live sockets close.
    pub(super) stopping: std::sync::atomic::AtomicBool,
}

impl RrdHttpServer {
    pub fn bind(engine: RrdEngine, bind: SocketAddr) -> Result<Self> {
        if !bind.ip().is_loopback() {
            return Err(HttpError::RemoteBindDenied(bind));
        }
        Self::bind_inner(engine, bind, None, None)
    }

    pub fn bind_with_jwt(
        engine: RrdEngine,
        bind: SocketAddr,
        jwt_verification_key: RrdJwtVerificationKey,
    ) -> Result<Self> {
        if !bind.ip().is_loopback() {
            return Err(HttpError::RemoteBindDenied(bind));
        }
        Self::bind_inner(engine, bind, None, Some(jwt_verification_key))
    }

    pub fn bind_mtls(
        engine: RrdEngine,
        bind: SocketAddr,
        tls: RrdMutualTlsServerConfig,
    ) -> Result<Self> {
        Self::bind_inner(engine, bind, Some(TlsAcceptor::from(tls.inner)), None)
    }

    pub fn bind_mtls_with_jwt(
        engine: RrdEngine,
        bind: SocketAddr,
        tls: RrdMutualTlsServerConfig,
        jwt_verification_key: RrdJwtVerificationKey,
    ) -> Result<Self> {
        Self::bind_inner(
            engine,
            bind,
            Some(TlsAcceptor::from(tls.inner)),
            Some(jwt_verification_key),
        )
    }

    /// Serves several projects on one loopback listener. Each engine keeps a
    /// storage directory of its own; a request names its project in the
    /// `x-rrd-project` header.
    pub fn bind_projects(
        projects: Vec<(StoreAddress, RrdEngine)>,
        bind: SocketAddr,
    ) -> Result<Self> {
        if !bind.ip().is_loopback() {
            return Err(HttpError::RemoteBindDenied(bind));
        }
        Self::bind_served(projects, bind, None, None, true)
    }

    fn bind_inner(
        engine: RrdEngine,
        bind: SocketAddr,
        tls: Option<TlsAcceptor>,
        jwt_verification_key: Option<RrdJwtVerificationKey>,
    ) -> Result<Self> {
        let sole = StoreAddress::new("default", "default")
            .map_err(|error| HttpError::Contract(error.to_string()))?;
        Self::bind_served(vec![(sole, engine)], bind, tls, jwt_verification_key, false)
    }

    fn bind_served(
        projects: Vec<(StoreAddress, RrdEngine)>,
        bind: SocketAddr,
        tls: Option<TlsAcceptor>,
        jwt_verification_key: Option<RrdJwtVerificationKey>,
        named: bool,
    ) -> Result<Self> {
        if projects.is_empty() {
            return Err(HttpError::Contract(
                "an RRD server serves at least one project".into(),
            ));
        }
        let tls_enabled = tls.is_some();
        let jwt_enabled = jwt_verification_key.is_some();
        // Every project is checked before the listener is bound, so a
        // refused composition leaves no port behind.
        let mut checked = Vec::with_capacity(projects.len());
        for (project, engine) in projects {
            let security_enforced = engine
                .security_enforced()
                .map_err(|error| HttpError::Contract(error.to_string()))?;
            if tls_enabled && !security_enforced {
                return Err(HttpError::RemoteSecurityRequired);
            }
            if jwt_enabled && !security_enforced {
                return Err(HttpError::Contract(
                    "RRD JWT verification requires an initialized security authority".into(),
                ));
            }
            checked.push((project, engine, security_enforced));
        }
        let listener =
            TcpListener::bind(bind).map_err(|error| HttpError::Bind(error.to_string()))?;
        listener.set_nonblocking(true)?;
        let endpoint_presentation = if listener
            .local_addr()
            .map_err(HttpError::Io)?
            .ip()
            .is_loopback()
        {
            EndpointPresentation::LoopbackHttpWebsocket
        } else {
            EndpointPresentation::NetworkHttpWebsocket
        };
        let mut router = InProcessRouter::default();
        for (project, engine, security_enforced) in checked {
            let storage_directory = engine.storage_directory().map(std::path::Path::to_path_buf);
            let state = project_state(
                &project,
                engine,
                endpoint_presentation,
                security_enforced,
                tls_enabled,
                jwt_verification_key.clone(),
            )?;
            router
                .serve(
                    project,
                    ProjectBackend::InProcess(LocalProjectHandle::new(
                        storage_directory,
                        Arc::new(state),
                    )),
                )
                .map_err(|refusal| HttpError::Contract(refusal.to_string()))?;
        }
        let projects = Arc::new(ServedProjects::new(router, named));
        let endpoint_catalogue = rrd_contract::endpoint_catalogue();
        let websocket_endpoint = endpoint_catalogue
            .websocket_endpoints
            .iter()
            .find(|endpoint| endpoint.operation.as_str() == "websocket-connect")
            .ok_or_else(|| {
                HttpError::Contract(
                    "endpoint catalogue omitted the websocket-connect dispatch".into(),
                )
            })?;
        let app = Router::new()
            .route(&websocket_endpoint.path, get(websocket_upgrade))
            .fallback(any(dispatch))
            .with_state(Arc::clone(&projects));
        let (change, changes) = tokio::sync::mpsc::unbounded_channel();
        Ok(Self {
            listener,
            app,
            projects,
            tls,
            composition: Composition {
                endpoint_presentation,
                tls_enabled,
                jwt_verification_key,
            },
            changes,
            change,
        })
    }

    /// The means to attach or stop one project while this server serves.
    pub fn attacher(&self) -> ProjectAttacher {
        ProjectAttacher {
            projects: Arc::clone(&self.projects),
            composition: self.composition.clone(),
            change: self.change.clone(),
        }
    }

    pub fn local_addr(&self) -> SocketAddr {
        self.listener
            .local_addr()
            .expect("bound RRD listener has a local address")
    }

    pub fn is_tls(&self) -> bool {
        self.tls.is_some()
    }

    pub async fn serve(self) -> Result<()> {
        self.serve_until(std::future::pending()).await
    }

    pub async fn serve_until<F>(self, shutdown: F) -> Result<()>
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let listener = tokio::net::TcpListener::from_std(self.listener)?;
        // Each project keeps its own maintenance, cold-history sweep and
        // attunement follower: one project's work never waits on another's.
        let mut upkeep = Vec::new();
        for state in self.projects.states() {
            let served = Arc::as_ptr(&state) as usize;
            let project: std::pin::Pin<Box<dyn Future<Output = Result<()>> + Send>> =
                Box::pin(ProjectUpkeep::start(state)?.run());
            upkeep.push((served, project));
        }
        let mut changes = self.changes;
        let upkeep_failed = std::future::poll_fn(move |context| {
            // A project attached while serving starts its upkeep here, beside
            // the others. The sender lives in every attacher, and one is held
            // by this server's own state, so the channel never closes first.
            while let std::task::Poll::Ready(Some(change)) = changes.poll_recv(context) {
                match change {
                    UpkeepChange::Start(state) => {
                        let served = Arc::as_ptr(&state) as usize;
                        match ProjectUpkeep::start(state) {
                            Ok(started) => upkeep.push((served, Box::pin(started.run()))),
                            Err(error) => return std::task::Poll::Ready(Err(error)),
                        }
                    }
                    UpkeepChange::End(state) => {
                        let ending = Arc::as_ptr(&state) as usize;
                        if let Some(at) = upkeep.iter().position(|(served, _)| *served == ending) {
                            // Ending joins the project's worker threads, so it
                            // is done where it holds up no other project.
                            let (_, ended) = upkeep.swap_remove(at);
                            tokio::task::spawn_blocking(move || drop(ended));
                        }
                    }
                }
            }
            for (_, project) in &mut upkeep {
                if let std::task::Poll::Ready(result) = project.as_mut().poll(context) {
                    return std::task::Poll::Ready(result);
                }
            }
            std::task::Poll::Pending
        });
        let serve = async move {
            if let Some(acceptor) = self.tls {
                return serve_mtls(listener, self.app, acceptor, shutdown).await;
            }
            axum::serve(listener, self.app)
                .with_graceful_shutdown(shutdown)
                .await
                .map_err(HttpError::Io)
        };
        tokio::select! {
            result = serve => result,
            result = upkeep_failed => result,
        }
    }
}

/// What one served project keeps running beside its requests.
struct ProjectUpkeep {
    state: Arc<AppState>,
    maintenance: super::maintenance::MaintenanceWorker,
    cold_sweep: Option<tokio::time::Interval>,
    _follower: FollowGuard,
}

impl ProjectUpkeep {
    fn start(state: Arc<AppState>) -> Result<Self> {
        let cold_sweep = cold_maintenance_interval(
            state
                .service
                .engram_configuration()
                .storage
                .cold_history
                .as_ref(),
        )?;
        let maintenance_state = Arc::clone(&state);
        let maintenance = super::maintenance::MaintenanceWorker::start(move |work| {
            let outcome = match work {
                super::maintenance::MaintenanceWork::Native => {
                    maintenance_state.service.maintain_native_storage()
                }
                super::maintenance::MaintenanceWork::ColdHistory => {
                    maintenance_state.service.maintain_cold_history()
                }
            };
            if outcome.is_err() {
                // Cold failures are recorded in engine status when possible;
                // native maintenance has separate counters. Never log source
                // payloads or turn a failed quantum into a success receipt.
                tracing::warn!(target: "rrd_server::maintenance", "bounded storage maintenance quantum failed");
            }
        })?;
        // Under a sealed follow policy the served engine keeps its project
        // attuned on a thread of its own, so a long Parse never delays the
        // storage maintenance above. Dropping the sender stops it.
        let (follow_stop, follow_stopped) = std::sync::mpsc::channel::<()>();
        let follower = state
            .service
            .engram_configuration()
            .attunement_follow
            .map(|policy| {
                let follow_state = Arc::clone(&state);
                std::thread::Builder::new()
                    .name("rrflow-attunement-follow".into())
                    .spawn(move || {
                        let interval = std::time::Duration::from_millis(policy.interval_ms);
                        let mut fingerprint: Option<String> = None;
                        loop {
                            match follow_state
                                .service
                                .follow_attunement(fingerprint.as_deref())
                            {
                                Ok(tick) => {
                                    if let rrd_engine::FollowOutcome::Waiting { job_id, state } =
                                        &tick.outcome
                                    {
                                        tracing::warn!(
                                            target: "rrd_server::attunement_follow",
                                            %job_id,
                                            ?state,
                                            "the project's files are not being learned: the job waits"
                                        );
                                    } else if !matches!(
                                        tick.outcome,
                                        rrd_engine::FollowOutcome::Unchanged
                                    ) {
                                        tracing::info!(
                                            target: "rrd_server::attunement_follow",
                                            outcome = ?tick.outcome,
                                            "followed the project's attunement"
                                        );
                                    }
                                    fingerprint = tick.fingerprint;
                                }
                                Err(error) => {
                                    // The next interval observes again from scratch.
                                    fingerprint = None;
                                    tracing::warn!(
                                        target: "rrd_server::attunement_follow",
                                        error = %error,
                                        "attunement follow pass failed"
                                    );
                                }
                            }
                            match follow_stopped.recv_timeout(interval) {
                                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                                _ => return,
                            }
                        }
                    })
            })
            .transpose()?;
        Ok(Self {
            state,
            maintenance,
            cold_sweep,
            _follower: FollowGuard {
                stop: Some(follow_stop),
                thread: follower,
            },
        })
    }

    /// Runs until it fails, or is dropped when its project or the server stops.
    async fn run(mut self) -> Result<()> {
        let mut sweep = tokio::time::interval(std::time::Duration::from_secs(1));
        sweep.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {
                _ = sweep.tick() => {
                    self.state.service.reap_storage_cursors()
                        .map_err(|error| HttpError::Contract(error.to_string()))?;
                    self.maintenance.offer(super::maintenance::MaintenanceWork::Native)?;
                }
                _ = async {
                    match self.cold_sweep.as_mut() {
                        Some(interval) => { interval.tick().await; }
                        None => std::future::pending::<()>().await,
                    }
                } => {
                    self.maintenance.offer(super::maintenance::MaintenanceWork::ColdHistory)?;
                }
            }
        }
    }
}

/// One project's state on a bound listener: its engine and the capabilities
/// this server reports for it.
fn project_state(
    project: &StoreAddress,
    engine: RrdEngine,
    endpoint_presentation: EndpointPresentation,
    security_enforced: bool,
    tls_enabled: bool,
    jwt_verification_key: Option<RrdJwtVerificationKey>,
) -> Result<AppState> {
    let instance = engine.instance_id().clone();
    let jwt_enabled = jwt_verification_key.is_some();
    let deployment = match engine.installed_deployment_profile() {
        Some(installed)
            if installed.deployment_form == DeploymentForm::SingleNodeServer
                && installed.storage_profile == engine.storage_profile_kind()
                && installed.endpoint_presentation == endpoint_presentation =>
        {
            installed.clone()
        }
        Some(_) => {
            return Err(HttpError::Contract(
                "installed deployment profile does not match server composition".into(),
            ));
        }
        None => DeploymentProfile {
            contract_version: rrd_contract::DEPLOYMENT_PROFILE_CONTRACT_VERSION,
            deployment_form: DeploymentForm::SingleNodeServer,
            storage_profile: engine.storage_profile_kind(),
            endpoint_presentation,
        },
    };
    let capabilities = capabilities(
        &engine,
        &instance,
        deployment,
        security_enforced,
        tls_enabled,
        jwt_enabled,
    );
    capabilities
        .validate()
        .map_err(|error| HttpError::Contract(error.to_string()))?;
    tracing::debug!(
        target: "rrflow::deployment",
        project = %project,
        instance_id = %instance,
        deployment_form = ?capabilities.deployment.deployment_form,
        storage_profile = ?capabilities.deployment.storage_profile,
        endpoint_presentation = ?capabilities.deployment.endpoint_presentation,
        configuration_revision = capabilities.configuration.revision,
        configuration_sha256 = %capabilities.configuration.configuration_sha256,
        security_enforced,
        tls_enabled,
        jwt_enabled,
        "RRD server composition bound"
    );
    Ok(AppState {
        service: engine,
        capabilities,
        jwt_verification_key,
        stopping: std::sync::atomic::AtomicBool::new(false),
    })
}

/// Stops the attunement follower when serving ends, after its current pass.
struct FollowGuard {
    stop: Option<std::sync::mpsc::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for FollowGuard {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn cold_maintenance_interval(
    policy: Option<&rrd_contract::ColdHistoryPolicy>,
) -> Result<Option<tokio::time::Interval>> {
    let Some(policy) = policy else {
        return Ok(None);
    };
    policy
        .validate()
        .map_err(|error| HttpError::Contract(error.to_string()))?;
    let mut interval = tokio::time::interval(std::time::Duration::from_millis(policy.interval_ms));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    Ok(Some(interval))
}

async fn serve_mtls<F>(
    listener: tokio::net::TcpListener,
    app: Router,
    acceptor: TlsAcceptor,
    shutdown: F,
) -> Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let mut connections = JoinSet::new();
    tokio::pin!(shutdown);
    loop {
        tokio::select! {
            _ = &mut shutdown => break,
            accepted = listener.accept() => {
                let (stream, _) = accepted?;
                let acceptor = acceptor.clone();
                let app = app.clone();
                connections.spawn(async move {
                    let stream = acceptor.accept(stream).await.map_err(io::Error::other)?;
                    let service = TowerToHyperService::new(app);
                    let builder = http1::Builder::new();
                    builder
                        .serve_connection(TokioIo::new(stream), service)
                        .with_upgrades()
                        .await
                        .map_err(io::Error::other)
                });
            }
            completed = connections.join_next(), if !connections.is_empty() => {
                match completed {
                    Some(Ok(Err(error))) => {
                        tracing::debug!(error = %error, "RRD TLS connection closed");
                    }
                    Some(Err(error)) => {
                        tracing::warn!(error = %error, "RRD TLS connection task failed");
                    }
                    Some(Ok(Ok(()))) | None => {}
                }
            }
        }
    }
    if tokio::time::timeout(std::time::Duration::from_secs(5), async {
        while connections.join_next().await.is_some() {}
    })
    .await
    .is_err()
    {
        connections.abort_all();
    }
    Ok(())
}

#[cfg(test)]
mod cold_schedule_tests {
    use super::*;
    use std::time::Duration;

    fn policy() -> rrd_contract::ColdHistoryPolicy {
        rrd_contract::ColdHistoryPolicy {
            interval_ms: 25,
            max_changes: 8,
            max_input_bytes: 1024,
            max_output_bytes: 1024,
            max_memory_bytes: 1_048_576,
            max_elapsed_ms: 1000,
            row_group_rows: 4,
            encoding: rrd_contract::ColdHistoryEncoding::Parquet {
                compression: rrd_contract::ColdHistoryCompression::Uncompressed,
                dictionary: false,
                statistics: false,
            },
        }
    }

    #[tokio::test(start_paused = true)]
    async fn configured_interval_skips_missed_ticks_and_disabled_policy_has_none() {
        assert!(cold_maintenance_interval(None).unwrap().is_none());
        let mut invalid = policy();
        invalid.interval_ms = 0;
        assert!(cold_maintenance_interval(Some(&invalid)).is_err());
        let mut interval = cold_maintenance_interval(Some(&policy())).unwrap().unwrap();
        interval.tick().await;
        let start = tokio::time::Instant::now();
        interval.tick().await;
        let elapsed = tokio::time::Instant::now() - start;
        assert!(elapsed >= Duration::from_millis(25));
        assert!(elapsed <= Duration::from_millis(30));
        tokio::time::sleep(Duration::from_millis(100)).await;
        interval.tick().await;
        let after_missed = tokio::time::Instant::now();
        interval.tick().await;
        let resumed = tokio::time::Instant::now() - after_missed;
        assert!(resumed > Duration::ZERO);
        assert!(resumed <= Duration::from_millis(30));
    }
}
