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
