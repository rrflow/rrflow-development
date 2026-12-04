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
pub const RRD_PROJECT_HEADER: &str = "x-rrd-project";

pub(super) struct ServedProjects {
    router: InProcessRouter<Arc<AppState>>,
}

impl ServedProjects {
    pub(super) fn new(router: InProcessRouter<Arc<AppState>>) -> Self {
        Self { router }
    }

    /// Every project's state, in name order.
    pub(super) fn states(&self) -> Vec<Arc<AppState>> {
        self.router
            .local_handles()
            .map(|(_, handle)| Arc::clone(handle.service()))
            .collect()
    }

    /// The state of the project a request is for, or the refusal to send.
    pub(super) fn select(
        &self,
        headers: &HeaderMap,
    ) -> std::result::Result<Arc<AppState>, Box<HttpResponse>> {
        let mut named = headers.get_all(RRD_PROJECT_HEADER).iter();
        let project = match (named.next(), named.next()) {
            (None, _) => self.router.sole().cloned().ok_or_else(|| {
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
        self.router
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
