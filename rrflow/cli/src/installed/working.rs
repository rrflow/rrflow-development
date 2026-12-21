//! `rrflow worker`: a store of its own for one worker of a project, served
//! by a process of its own, and folded into the project afterwards.
//!
//! Every writer of one store waits for the one before it. A worker with a
//! store of its own waits for nobody. The project is stopped while a worker's
//! store is made and while one is folded.

use super::*;
use crate::command::{WorkerAction, WorkerFoldAction};
use rrd_engine::WorkerFoldPlan;

#[derive(Debug, Serialize)]
struct WorkerServing {
    status: &'static str,
    url: String,
    worker: String,
    instance_id: String,
    readiness_path: &'static str,
}

pub(super) fn worker(action: &WorkerAction, json: bool) -> Result<Execution, BoxError> {
    match action {
        WorkerAction::Create {
            project,
            name,
            test_distribution_executable,
        } => {
            let started = Instant::now();
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let receipt =
                RrdEngine::create_worker_store(project, &executable, name, wall_clock_millis()?)
                    .map_err(|error| serving::engram_open_elsewhere(project, error))?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "worker.create",
                instance_id = %receipt.target.instance_id,
                worker = %receipt.worker,
                fork_cursor = receipt.fork_cursor,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            let human = format!(
                "worker {} has a store of its own, starting from the project's commit {}\nserve it with: rrflow worker serve --project {} --name {} --bind 127.0.0.1:<port>",
                receipt.worker,
                receipt.fork_cursor,
                project.display(),
                receipt.worker
            );
            Ok(render(&receipt, json, human)?.into())
        }
        WorkerAction::List { project } => {
            let stores = RrdEngine::worker_stores(project)?;
            let mut human = if stores.is_empty() {
                "this project has no workers".to_owned()
            } else {
                String::new()
            };
            for store in &stores {
                if !human.is_empty() {
                    human.push('\n');
                }
                let number = |value: Option<u64>| {
                    value.map_or_else(|| "unknown".to_owned(), |value| value.to_string())
                };
                human.push_str(&format!(
                    "{}: {}; forked at {}, now at {}, folded through {}",
                    store.worker,
                    if store.running { "running" } else { "stopped" },
                    number(store.fork_cursor),
                    number(store.cursor),
                    number(store.folded_through)
                ));
            }
            Ok(render(&stores, json, human)?.into())
        }
        WorkerAction::Serve {
            project,
            name,
            bind,
            test_distribution_executable,
        } => serve(
            project,
            name,
            *bind,
            test_distribution_executable.as_deref(),
            json,
        ),
        WorkerAction::Remove {
            project,
            name,
            discard,
        } => {
            let removed = RrdEngine::remove_worker_store(project, name, *discard)?;
            let human = format!("worker {} and its store are removed", removed.worker);
            Ok(render(&removed, json, human)?.into())
        }
        WorkerAction::Stop {
            project,
            name,
            wait_ms,
        } => {
            let started = Instant::now();
            if !RrdEngine::request_worker_stop(project, name)? {
                return Ok(format!("worker {name} is not running").into());
            }
            while RrdEngine::worker_is_running(project, name)? {
                if started.elapsed() > Duration::from_millis(*wait_ms) {
                    return Err(format!(
                        "worker {name} has not stopped after {wait_ms} ms; its stop request stays"
                    )
                    .into());
                }
                std::thread::sleep(Duration::from_millis(
                    rrd_engine::DEFAULT_STOP_POLL_INTERVAL_MS,
                ));
            }
            Ok(format!(
                "worker {name} stopped\nwaited: {} ms",
                started.elapsed().as_millis()
            )
            .into())
        }
        WorkerAction::Fold { action } => fold(action, json),
    }
}

fn fold(action: &WorkerFoldAction, json: bool) -> Result<Execution, BoxError> {
    match action {
        WorkerFoldAction::Plan {
            project,
            name,
            test_distribution_executable,
        } => {
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let plan = RrdEngine::plan_worker_fold(project, &executable, name)
                .map_err(|error| serving::engram_open_elsewhere(project, error))?;
            // Like every plan, the exact document `worker fold apply` accepts.
            Ok(serde_json::to_string_pretty(&plan)?.into())
        }
        WorkerFoldAction::Apply {
            project,
            name,
            plan,
            expect,
            test_distribution_executable,
        } => {
            let started = Instant::now();
            let executable = distribution_executable_path(test_distribution_executable.as_deref())?;
            let plan: WorkerFoldPlan = serde_json::from_slice(&read_plan_file(plan)?)?;
            let receipt = RrdEngine::apply_worker_fold(
                project,
                &executable,
                name,
                &plan,
                expect,
                wall_clock_millis()?,
            )
            .map_err(|error| serving::engram_open_elsewhere(project, error))?;
            tracing::info!(
                target: "rrflow::installed",
                operation = "worker.fold",
                plan_sha256 = %receipt.plan_sha256,
                instance_id = %receipt.target.instance_id,
                worker = %receipt.fold.worker,
                commits = receipt.fold.commits,
                mutations = receipt.fold.mutations,
                cursor_after = receipt.fold.cursor_after,
                elapsed_ms = started.elapsed().as_millis() as u64,
                "installed lifecycle operation completed"
            );
            let human = format!(
                "worker {} folded into the project: {} commits, {} writes; the project is at commit {}",
                receipt.fold.worker,
                receipt.fold.commits,
                receipt.fold.mutations,
                receipt.fold.cursor_after
            );
            Ok(render(&receipt, json, human)?.into())
        }
    }
}

/// Serves one worker's store until the process is interrupted. It publishes
/// no serving record and is not in the instance registry: the project's own
/// record stays the project's, and a client is given this address directly.
fn serve(
    project: &Path,
    name: &str,
    bind: std::net::SocketAddr,
    test_distribution_executable: Option<&Path>,
    json: bool,
) -> Result<Execution, BoxError> {
    let executable = distribution_executable_path(test_distribution_executable)?;
    let runtime = runtime()?;
    let engine = RrdEngine::open_installed_worker(project, &executable, name).map_err(|error| {
        if matches!(error, ServiceError::EngramInUse(_)) {
            format!("worker {name}'s store is already open in another process").into()
        } else {
            BoxError::from(error)
        }
    })?;
    let instance_id = engine.instance_id().to_string();
    let server = RrdHttpServer::bind(engine, bind)?;
    let url = format!("http://{}", server.local_addr());
    // A request left for a process that is gone is not this one's.
    let stop_request = RrdEngine::worker_stop_request_path(project, name)?;
    let _ = std::fs::remove_file(&stop_request);
    let mut interrupt = {
        let _runtime = runtime.enter();
        rrd_server::Interrupt::listen()?
    };
    let text = if json {
        // One line, as `rrflow serve` writes: a supervisor reads readiness
        // without guessing where a document ends.
        serde_json::to_string(&WorkerServing {
            status: "listening",
            url,
            worker: name.to_owned(),
            instance_id,
            readiness_path: "/v1/health/ready",
        })?
    } else {
        format!("RRFlow worker {name} listening at {url}\ninstance: {instance_id}")
    };
    let mut stdout = std::io::stdout();
    writeln!(stdout, "{text}")?;
    stdout.flush()?;
    tracing::info!(
        target: "rrflow::installed",
        operation = "worker.serve.listening",
        worker = %name,
        address = %bind,
        "installed lifecycle operation completed"
    );
    // Ends on an interrupt or on a stop request, whichever is first.
    let interrupted = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = Arc::clone(&interrupted);
    runtime.spawn(async move {
        interrupt.received().await;
        seen.store(true, std::sync::atomic::Ordering::SeqCst);
    });
    let request = stop_request.clone();
    let poll = Duration::from_millis(rrd_engine::DEFAULT_STOP_POLL_INTERVAL_MS);
    runtime.block_on(server.serve_until(async move {
        while !interrupted.load(std::sync::atomic::Ordering::SeqCst) && !request.exists() {
            tokio::time::sleep(poll).await;
        }
    }))?;
    // The server and its engine have gone with the block above.
    let _ = std::fs::remove_file(&stop_request);
    Ok(Execution {
        text: String::new(),
        success: true,
    })
}
