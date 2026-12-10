//! RRD process and HTTP transport hosting the shared RRFlow engine.

mod http;
mod stop;

pub use http::{
    HttpError, PreparedProject, ProjectAttacher, RrdHttpServer, RrdJwtVerificationKey,
    RrdMutualTlsServerConfig, ServedProjectArgument, ServedProjectsRefused, RRD_MAX_BODY_BYTES,
    RRD_PROJECT_HEADER,
};
pub use stop::{
    serve_published, serve_published_projects, AttachPolicy, Interrupt, PublishedProjectsEnd,
    PublishedServingEnd,
};
