//! The projects one listener serves, and which of them a request is for.
//!
//! A request names its project in the `x-rrd-project` header, as
//! `namespace::project`. A listener that serves exactly one project also
//! answers a request that names none, which is every client written before a
//! daemon could serve more than one. Every other request that names none, a
//! name that is not well formed, or a project that is not served here is
//! refused before any project's engine sees it.

use super::*;
use rrd_engine::{InProcessRouter, ProjectRouter, StoreAddress};

/// The header that names the project a request is for: `namespace::project`.
/// The contract owns its name, so a client sends what this reads.
pub use rrd_contract::RRD_PROJECT_HEADER;

pub(super) struct ServedProjects {
    /// Read by every request and written only when a project is attached or
    /// stopped.
    router: std::sync::RwLock<InProcessRouter<Arc<AppState>>>,
    /// True when every project is served under a name its operator gave.
    /// Only such a server takes another project: one that serves a single
    /// project without a name answers requests that name none.
    named: bool,
}

impl ServedProjects {
    pub(super) fn new(router: InProcessRouter<Arc<AppState>>, named: bool) -> Self {
        Self {
            router: std::sync::RwLock::new(router),
            named,
        }
    }

    fn read(&self) -> std::sync::RwLockReadGuard<'_, InProcessRouter<Arc<AppState>>> {
        // A panic while the lock is held leaves the list as it was: an insert
        // either happened or did not.
        self.router
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Every project's state, in name order.
    pub(super) fn states(&self) -> Vec<Arc<AppState>> {
        self.read()
            .local_handles()
            .map(|(_, handle)| Arc::clone(handle.service()))
            .collect()
    }

    pub(super) fn named(&self) -> bool {
        self.named
    }

    /// Why `project`, kept in `storage_directory`, cannot join the projects
    /// served now, if it cannot.
    pub(super) fn conflict(
        &self,
        project: &StoreAddress,
        storage_directory: Option<&std::path::Path>,
    ) -> Option<String> {
        let router = self.read();
        if router.projects().contains(project) {
            return Some(format!("project {project} is already served"));
        }
        let directory = storage_directory?;
        let conflict = router.local_handles().find_map(|(other, handle)| {
            let held = handle.storage_directory()?;
            (directory.starts_with(held) || held.starts_with(directory))
                .then(|| format!("project {project} would share a storage directory with {other}"))
        });
        conflict
    }

    /// Serves one more project from now on.
    pub(super) fn attach(
        &self,
        project: StoreAddress,
        storage_directory: Option<std::path::PathBuf>,
        state: Arc<AppState>,
    ) -> Result<()> {
        self.router
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .serve(
                project,
                rrd_engine::ProjectBackend::InProcess(rrd_engine::LocalProjectHandle::new(
                    storage_directory,
                    state,
                )),
            )
            .map_err(|refusal| HttpError::Contract(refusal.to_string()))
    }

    /// Takes a project out of service: from now on a request that names it is
    /// refused. Requests it already admitted hold its state until they end.
    pub(super) fn withdraw(&self, project: &StoreAddress) -> Option<Arc<AppState>> {
        let backend = self
            .router
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .withdraw(project)?;
        match backend {
            rrd_engine::ProjectBackend::InProcess(handle) => Some(Arc::clone(handle.service())),
            rrd_engine::ProjectBackend::DedicatedProcess(_) => None,
        }
    }

    /// The state of the project a request is for, or the refusal to send.
    pub(super) fn select(
        &self,
        headers: &HeaderMap,
    ) -> std::result::Result<Arc<AppState>, Box<HttpResponse>> {
        let mut named = headers.get_all(RRD_PROJECT_HEADER).iter();
        let router = self.read();
        let project = match (named.next(), named.next()) {
            (None, _) => router.sole().cloned().ok_or_else(|| {
                refusal(
                    StatusCode::BAD_REQUEST,
                    "project_required",
                    "this server serves more than one project; name one in the x-rrd-project header",
                )
            })?,
            (Some(value), None) => parse_project(value).ok_or_else(|| {
                refusal(
                    StatusCode::BAD_REQUEST,
                    "project_malformed",
                    "the x-rrd-project header is namespace::project, each 1 to 64 bytes of lowercase letters, digits, '-' and '_'",
                )
            })?,
            (Some(_), Some(_)) => {
                return Err(refusal(
                    StatusCode::BAD_REQUEST,
                    "project_malformed",
                    "the x-rrd-project header is given once",
                ))
            }
        };
        router
            .enter(&project)
            .map(|handle| Arc::clone(handle.service()))
            .map_err(|_| {
                refusal(
                    StatusCode::MISDIRECTED_REQUEST,
                    "project_not_served",
                    "the named project is not served here",
                )
            })
    }
}

fn parse_project(value: &HeaderValue) -> Option<StoreAddress> {
    let (namespace, project) = value.to_str().ok()?.split_once("::")?;
    StoreAddress::new(namespace, project).ok()
}

/// A refusal sent before any project is chosen. It names no project and no
/// instance, because the caller has not shown it may know either.
fn refusal(status: StatusCode, code: &'static str, message: &'static str) -> Box<HttpResponse> {
    let body = serde_json::json!({ "error": code, "message": message }).to_string();
    let mut response = Response::new(Body::from(body));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    Box::new(response)
}

/// One project a serving process was asked to serve: where the installed
/// project is, and the name it is served under when the process serves more
/// than one. `rrd-server` and `rrflow serve` both read their `--project`
/// values with this.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServedProjectArgument {
    pub served_as: Option<StoreAddress>,
    pub path: std::path::PathBuf,
}

impl ServedProjectArgument {
    /// Reads one `--project` value: `PATH`, or `NAMESPACE::PROJECT=PATH` when
    /// the part before the first `=` is a well-formed project name. Anything
    /// else is a path, so a path that holds an `=` still works.
    pub fn parse(value: &str) -> Self {
        if let Some((name, path)) = value.split_once('=') {
            if let Some((namespace, project)) = name.split_once("::") {
                if let Ok(served_as) = StoreAddress::new(namespace, project) {
                    return Self {
                        served_as: Some(served_as),
                        path: std::path::PathBuf::from(path),
                    };
                }
            }
        }
        Self {
            served_as: None,
            path: std::path::PathBuf::from(value),
        }
    }

    /// What one process may serve together: one project, named or not, or
    /// several that each have a name of their own.
    pub fn check(projects: &[Self]) -> std::result::Result<(), ServedProjectsRefused> {
        if projects.is_empty() {
            return Err(ServedProjectsRefused::None);
        }
        if projects.len() > 1 {
            let mut names = std::collections::BTreeSet::new();
            for project in projects {
                let Some(name) = &project.served_as else {
                    return Err(ServedProjectsRefused::Unnamed);
                };
                if !names.insert(name) {
                    return Err(ServedProjectsRefused::Twice(name.clone()));
                }
            }
        }
        Ok(())
    }
}

/// Why a set of `--project` values cannot be served by one process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServedProjectsRefused {
    /// No project was given.
    None,
    /// More than one project was given and one of them has no name.
    Unnamed,
    /// Two projects were given the same name.
    Twice(StoreAddress),
}

impl std::fmt::Display for ServedProjectsRefused {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => formatter.write_str("--project is required"),
            Self::Unnamed => formatter
                .write_str("more than one --project: each is given as NAMESPACE::PROJECT=PATH"),
            Self::Twice(name) => write!(formatter, "--project {name} is given twice"),
        }
    }
}

impl std::error::Error for ServedProjectsRefused {}

#[cfg(test)]
mod name_rule_tests {
    use super::*;
    use rrd_contract::ServedProjectName;

    /// The client checks a name before it sends it and the server before it
    /// routes it. They are two functions, so this holds them to one rule.
    #[test]
    fn the_client_and_the_server_accept_the_same_project_names() {
        let long = "a".repeat(64);
        let too_long = "a".repeat(65);
        let cases = [
            "lab::alpha",
            "0::9",
            "a-b::c_d",
            "::alpha",
            "lab::",
            "lab",
            "lab:alpha",
            "Lab::alpha",
            "lab::Alpha",
            "-lab::alpha",
            "lab::_alpha",
            "lab::al pha",
            "lab::alpha::beta",
            "lab::al/pha",
            "läb::alpha",
        ];
        let lengths = [
            format!("{long}::{long}"),
            format!("{too_long}::alpha"),
            format!("lab::{too_long}"),
        ];
        for name in cases.iter().map(|name| name.to_string()).chain(lengths) {
            let client = ServedProjectName::parse(&name).ok();
            let server = HeaderValue::from_str(&name)
                .ok()
                .and_then(|value| parse_project(&value));
            assert_eq!(
                client.is_some(),
                server.is_some(),
                "the client and the server disagree about {name:?}"
            );
            if let (Some(client), Some(server)) = (client, server) {
                assert_eq!(client.to_string(), server.to_string());
                assert_eq!(client.namespace(), server.namespace());
                assert_eq!(client.project(), server.project());
            }
        }
    }

    #[test]
    fn a_serving_process_takes_one_project_or_several_named_ones() {
        let one = |value: &str| ServedProjectArgument::parse(value);
        assert_eq!(one("some/path").served_as, None);
        assert_eq!(one("a=b/path").path, std::path::PathBuf::from("a=b/path"));
        let named = one("lab::alpha=some/path");
        assert_eq!(named.served_as.unwrap().to_string(), "lab::alpha");
        assert_eq!(named.path, std::path::PathBuf::from("some/path"));
        assert_eq!(
            ServedProjectArgument::check(&[]),
            Err(ServedProjectsRefused::None)
        );
        assert!(ServedProjectArgument::check(&[one("p")]).is_ok());
        assert!(ServedProjectArgument::check(&[one("lab::a=p")]).is_ok());
        assert_eq!(
            ServedProjectArgument::check(&[one("lab::a=p"), one("q")]),
            Err(ServedProjectsRefused::Unnamed)
        );
        let twice = ServedProjectArgument::check(&[one("lab::a=p"), one("lab::a=q")]).unwrap_err();
        assert_eq!(twice.to_string(), "--project lab::a is given twice");
        assert!(ServedProjectArgument::check(&[one("lab::a=p"), one("lab::b=q")]).is_ok());
    }
}
