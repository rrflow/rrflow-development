//! One listener, several projects: each engine keeps a storage directory of
//! its own and a request reaches the project its header names.

use rrd_contract::CanonicalId;
use rrd_engine::{RrdEngine, StoreAddress};
use rrd_server::{RrdHttpServer, RRD_PROJECT_HEADER};
use std::net::SocketAddr;
use std::path::Path;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn engine(root: &Path, instance: &str) -> RrdEngine {
    RrdEngine::open(root, CanonicalId::new(instance).unwrap(), [7; 32]).unwrap()
}

fn project(name: &str) -> StoreAddress {
    StoreAddress::new("team", name).unwrap()
}

/// One `GET`, with the project header given zero or more times. Returns the
/// status and the body.
async fn get(address: SocketAddr, path: &str, projects: &[&str]) -> (u16, String) {
    let mut request = format!("GET {path} HTTP/1.1\r\nhost: {address}\r\nconnection: close\r\n");
    for project in projects {
        request.push_str(&format!("{RRD_PROJECT_HEADER}: {project}\r\n"));
    }
    request.push_str("\r\n");
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut response = Vec::new();
    stream.read_to_end(&mut response).await.unwrap();
    let response = String::from_utf8(response).unwrap();
    let status = response
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("no status line in {response:?}"));
    let body = response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_owned())
        .unwrap_or_default();
    (status, body)
}

async fn serving(
    server: RrdHttpServer,
) -> (
    SocketAddr,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<()>,
) {
    let address = server.local_addr();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let task = tokio::spawn(async move {
        server
            .serve_until(async move {
                let _ = stopped.await;
            })
            .await
            .unwrap();
    });
    (address, stop, task)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn each_request_reaches_the_project_its_header_names() {
    let app_root = tempfile::tempdir().unwrap();
    let site_root = tempfile::tempdir().unwrap();
    let server = RrdHttpServer::bind_projects(
        vec![
            (project("app"), engine(app_root.path(), "instance-app")),
            (project("site"), engine(site_root.path(), "instance-site")),
        ],
        "127.0.0.1:0".parse().unwrap(),
    )
    .unwrap();
    let (address, stop, task) = serving(server).await;

    // The same path answers for whichever project the header names.
    let (status, app) = get(address, "/v1/capabilities", &["team::app"]).await;
    assert_eq!(status, 200, "{app}");
    assert!(app.contains("instance-app"), "{app}");
    assert!(!app.contains("instance-site"), "{app}");
    let (status, site) = get(address, "/v1/capabilities", &["team::site"]).await;
    assert_eq!(status, 200, "{site}");
    assert!(site.contains("instance-site"), "{site}");
    assert!(!site.contains("instance-app"), "{site}");
    let (status, _) = get(address, "/v1/health/ready", &["team::site"]).await;
    assert_eq!(status, 200);

    // With more than one project a request names one, once, well formed.
    let (status, body) = get(address, "/v1/capabilities", &[]).await;
    assert_eq!(status, 400, "{body}");
    assert!(body.contains("project_required"), "{body}");
    for malformed in [
        "team",
        "Team::app",
        "team::",
        "team::app::extra",
        "team:: app",
    ] {
        let (status, body) = get(address, "/v1/capabilities", &[malformed]).await;
        assert_eq!(status, 400, "{malformed}: {body}");
        assert!(body.contains("project_malformed"), "{malformed}: {body}");
    }
    let (status, body) = get(address, "/v1/capabilities", &["team::app", "team::site"]).await;
    assert_eq!(status, 400, "{body}");

    // A project that is not served is refused, and the refusal names none.
    let (status, body) = get(address, "/v1/capabilities", &["team::docs"]).await;
    assert_eq!(status, 421, "{body}");
    assert!(body.contains("project_not_served"), "{body}");
    assert!(!body.contains("instance-"), "{body}");
    assert!(!body.contains("team::"), "{body}");

    stop.send(()).unwrap();
    task.await.unwrap();

    // Each project wrote only inside its own directory.
    assert!(std::fs::read_dir(app_root.path()).unwrap().next().is_some());
    assert!(std::fs::read_dir(site_root.path())
        .unwrap()
        .next()
        .is_some());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_with_one_project_answers_a_request_that_names_none() {
    let root = tempfile::tempdir().unwrap();
    let server = RrdHttpServer::bind(
        engine(root.path(), "instance-only"),
        "127.0.0.1:0".parse().unwrap(),
    )
    .unwrap();
    let (address, stop, task) = serving(server).await;

    let (status, body) = get(address, "/v1/capabilities", &[]).await;
    assert_eq!(status, 200, "{body}");
    assert!(body.contains("instance-only"), "{body}");
    // Naming another project is still refused: a header is never ignored.
    let (status, _) = get(address, "/v1/capabilities", &["team::app"]).await;
    assert_eq!(status, 421);

    stop.send(()).unwrap();
    task.await.unwrap();
}

#[test]
fn two_projects_cannot_be_served_from_one_directory_or_under_one_name() {
    let root = tempfile::tempdir().unwrap();
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let third = tempfile::tempdir().unwrap();
    let bind: SocketAddr = "127.0.0.1:0".parse().unwrap();

    // The second project's directory is made inside the first's store.
    let outer = engine(root.path(), "instance-app");
    let nested = root.path().join("nested");
    std::fs::create_dir(&nested).unwrap();
    let shared = RrdHttpServer::bind_projects(
        vec![
            (project("app"), outer),
            (project("site"), engine(&nested, "instance-site")),
        ],
        bind,
    );
    assert!(
        shared.is_err(),
        "a directory inside another project's was accepted"
    );

    let named_twice = RrdHttpServer::bind_projects(
        vec![
            (project("app"), engine(first.path(), "instance-a")),
            (project("app"), engine(second.path(), "instance-b")),
        ],
        bind,
    );
    assert!(named_twice.is_err(), "one name was served twice");

    assert!(RrdHttpServer::bind_projects(Vec::new(), bind).is_err());
    assert!(RrdHttpServer::bind_projects(
        vec![(project("app"), engine(third.path(), "instance-c"))],
        "0.0.0.0:0".parse().unwrap(),
    )
    .is_err());
}

fn install(project: &Path, executable: &Path) {
    std::fs::create_dir(project).unwrap();
    let installation = RrdEngine::plan_installation(
        project,
        rrd_contract::InstallationTargetKind::ExistingProject,
        &RrdEngine::generate_installation_identity().unwrap(),
        "default",
        None,
        executable,
    )
    .unwrap();
    RrdEngine::apply_installation(
        project,
        rrd_contract::InstallationTargetKind::ExistingProject,
        &installation,
        &installation.installation.plan_sha256,
        executable,
    )
    .unwrap();
}

fn blocking_get(address: &str, project: &str) -> (u16, String) {
    use std::io::{Read, Write};
    let mut stream = std::net::TcpStream::connect(address).unwrap();
    stream
        .write_all(
            format!(
                "GET /v1/capabilities HTTP/1.1\r\nhost: {address}\r\nconnection: close\r\n{RRD_PROJECT_HEADER}: {project}\r\n\r\n"
            )
            .as_bytes(),
        )
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).unwrap();
    let status = response
        .split_whitespace()
        .nth(1)
        .and_then(|status| status.parse().ok())
        .unwrap_or_else(|| panic!("no status line in {response:?}"));
    (status, response)
}

/// The real executable, two installed projects, one port: each project
/// answers under its own name, asking one to stop stops that one alone, and
/// the process ends with the last.
#[test]
fn the_daemon_serves_two_installed_projects_and_stops_each_on_its_own_request() {
    let temporary = tempfile::tempdir().unwrap();
    let app = temporary.path().join("app");
    let site = temporary.path().join("site");
    let ready = temporary.path().join("ready.json");
    let executable = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    install(&app, &executable);
    install(&site, &executable);

    let mut daemon = std::process::Command::new(env!("CARGO_BIN_EXE_rrd-server"))
        .args([
            "--project",
            &format!("team::app={}", app.display()),
            "--project",
            &format!("team::site={}", site.display()),
            "--distribution-executable",
            executable.to_str().unwrap(),
            "--bind",
            "127.0.0.1:0",
            "--ready-file",
            ready.to_str().unwrap(),
            "--stop-poll-interval-ms",
            "50",
            "--instance-registry",
            temporary.path().join("registry").to_str().unwrap(),
        ])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    let url = loop {
        if let Ok(bytes) = std::fs::read(&ready) {
            let marker: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            break marker["url"].as_str().unwrap().to_owned();
        }
        if let Some(status) = daemon.try_wait().unwrap() {
            let mut stderr = String::new();
            std::io::Read::read_to_string(daemon.stderr.as_mut().unwrap(), &mut stderr).unwrap();
            panic!("the daemon ended before it was ready ({status}): {stderr}");
        }
        assert!(
            started.elapsed() < std::time::Duration::from_secs(60),
            "the daemon never became ready"
        );
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    let address = url.strip_prefix("http://").unwrap();

    let (status, app_answer) = blocking_get(address, "team::app");
    assert_eq!(status, 200, "{app_answer}");
    let (status, site_answer) = blocking_get(address, "team::site");
    assert_eq!(status, 200, "{site_answer}");
    // Each answer carries its own installed project and not the other's.
    let installed = |answer: &str| {
        let body = answer.split_once("\r\n\r\n").unwrap().1;
        let start = body.find('{').unwrap();
        let end = body.rfind('}').unwrap();
        let value: serde_json::Value = serde_json::from_str(&body[start..=end]).unwrap();
        value.to_string()
    };
    assert_ne!(installed(&app_answer), installed(&site_answer));
    assert_eq!(blocking_get(address, "team::docs").0, 421);

    // A stop request addressed to one project stops that project alone.
    let asked = RrdEngine::request_serving_stop(&site).unwrap().unwrap();
    assert_eq!(
        asked
            .wait(
                std::time::Duration::from_secs(30),
                std::time::Duration::from_millis(25)
            )
            .unwrap(),
        rrd_engine::ServingStopState::Stopped
    );
    assert_eq!(blocking_get(address, "team::site").0, 421);
    let (status, still) = blocking_get(address, "team::app");
    assert_eq!(status, 200, "{still}");
    assert!(daemon.try_wait().unwrap().is_none(), "app is still served");
    // Its record went only after its engine let go of its storage, so it
    // opens here while the process that served it runs on.
    drop(RrdEngine::open_installed(&site, &executable).unwrap());

    // The process ends with its last project.
    assert!(RrdEngine::request_serving_stop(&app).unwrap().is_some());
    let stopping = std::time::Instant::now();
    let status = loop {
        if let Some(status) = daemon.try_wait().unwrap() {
            break status;
        }
        if stopping.elapsed() > std::time::Duration::from_secs(30) {
            let _ = daemon.kill();
            panic!("the daemon did not end with its last project");
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    };
    assert!(status.success(), "the daemon ended with {status}");
    // Neither project is served any longer: there is no record to address.
    assert!(RrdEngine::request_serving_stop(&app).unwrap().is_none());
    assert!(RrdEngine::request_serving_stop(&site).unwrap().is_none());
    // Each project kept its store in its own directory.
    assert!(app.join(".rrflow").is_dir());
    assert!(site.join(".rrflow").is_dir());
}
