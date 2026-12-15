//! One router that every call into a project passes through.
//!
//! A daemon serves several projects. Each has a name, a namespace and a
//! project ([`StoreAddress`]), and a backend that answers for it:
//!
//! - [`ProjectBackend::InProcess`]: a handle in this process, with a storage
//!   directory of its own. Two projects never share a directory, so one's
//!   writes and compaction never touch another's files.
//! - [`ProjectBackend::DedicatedProcess`]: a process of its own. The router
//!   can hold one and refuses to route to it; nothing carries a call to
//!   another process yet.
//!
//! [`ProjectRouter::enter`] is a caller reaching the project it works in.
//! [`ProjectRouter::cross`] is a caller in one project reaching into another:
//! the wall decides it ([`BoundaryProfile`]), and with no rule the answer is
//! an interrupt for a person to answer. Both return the same handle type, so
//! code above the router cannot tell where a project runs.

use rrflow_kv::StoreAddress;
use rrflow_security::{
    BoundaryDecision, BoundaryInterrupt, BoundaryProfile, BoundaryRequest, BoundaryRule,
};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[cfg(test)]
mod tests;

/// A project served inside this process.
#[derive(Debug)]
pub struct LocalProjectHandle<S> {
    /// The directory the project's store lives in. `None` only for a project
    /// held in memory, which has no files to share.
    storage_directory: Option<PathBuf>,
    service: S,
}

impl<S> LocalProjectHandle<S> {
    pub fn new(storage_directory: Option<PathBuf>, service: S) -> Self {
        Self {
            storage_directory,
            service,
        }
    }

    pub fn storage_directory(&self) -> Option<&Path> {
        self.storage_directory.as_deref()
    }

    pub fn service(&self) -> &S {
        &self.service
    }
}

/// Where a project in a process of its own would be reached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IpcHandle {
    pub endpoint: String,
}

/// What answers for one project.
#[derive(Debug)]
pub enum ProjectBackend<S> {
    InProcess(LocalProjectHandle<S>),
    /// Not built: the router holds it and refuses to route to it.
    DedicatedProcess(IpcHandle),
}

/// Why the router did not hand over a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouteRefusal {
    /// No project of that name is served here.
    UnknownProject(StoreAddress),
    /// The project runs in a process of its own, which nothing reaches yet.
    DedicatedProcessNotBuilt(StoreAddress),
    /// The wall stopped a crossing. The caller pauses and a person decides.
    Interrupted(Box<BoundaryInterrupt>),
    /// The request or the rule was not well formed.
    Invalid(String),
}

impl fmt::Display for RouteRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownProject(project) => {
                write!(formatter, "project {project} is not served here")
            }
            Self::DedicatedProcessNotBuilt(project) => write!(
                formatter,
                "project {project} runs in a process of its own, which cannot be reached yet"
            ),
            Self::Interrupted(interrupt) => {
                let BoundaryInterrupt::TraversalBlocked {
                    from,
                    to,
                    attempted_op,
                    ..
                } = interrupt.as_ref();
                write!(formatter, "{attempted_op} from {from} into {to} is blocked")
            }
            Self::Invalid(reason) => write!(formatter, "invalid route: {reason}"),
        }
    }
}

impl std::error::Error for RouteRefusal {}

/// The one way into a project.
pub trait ProjectRouter {
    /// What a caller is handed for a project it may reach.
    type Service;

    /// Every project served, in name order.
    fn projects(&self) -> Vec<StoreAddress>;

    /// A caller reaching the project it works in.
    fn enter(
        &self,
        project: &StoreAddress,
    ) -> Result<&LocalProjectHandle<Self::Service>, RouteRefusal>;

    /// A caller in one project reaching into another. Blocked unless a live
    /// rule allows it.
    fn cross(
        &self,
        request: &BoundaryRequest,
    ) -> Result<&LocalProjectHandle<Self::Service>, RouteRefusal>;
}

/// The router of one daemon.
#[derive(Debug)]
pub struct InProcessRouter<S> {
    backends: BTreeMap<StoreAddress, ProjectBackend<S>>,
    profile: RwLock<BoundaryProfile>,
}

impl<S> Default for InProcessRouter<S> {
    fn default() -> Self {
        Self {
            backends: BTreeMap::new(),
            profile: RwLock::new(BoundaryProfile::default()),
        }
    }
}

impl<S> InProcessRouter<S> {
    /// Serves one more project. A name already served is refused, and so is a
    /// storage directory that is, holds or lies inside another project's.
    pub fn serve(
        &mut self,
        project: StoreAddress,
        backend: ProjectBackend<S>,
    ) -> Result<(), RouteRefusal> {
        if self.backends.contains_key(&project) {
            return Err(RouteRefusal::Invalid(format!(
                "project {project} is already served"
            )));
        }
        if let ProjectBackend::InProcess(handle) = &backend {
            if let Some(directory) = handle.storage_directory() {
                for (other, served) in &self.backends {
                    let ProjectBackend::InProcess(served) = served else {
                        continue;
                    };
                    let Some(held) = served.storage_directory() else {
                        continue;
                    };
                    if directory.starts_with(held) || held.starts_with(directory) {
                        return Err(RouteRefusal::Invalid(format!(
                            "project {project} would share a storage directory with {other}"
                        )));
                    }
                }
            }
        }
        self.backends.insert(project, backend);
        Ok(())
    }

    /// Stops serving a project and returns what served it. Its name and its
    /// storage directory are free for another from then on.
    pub fn withdraw(&mut self, project: &StoreAddress) -> Option<ProjectBackend<S>> {
        self.backends.remove(project)
    }

    /// The one project served, when there is exactly one.
    pub fn sole(&self) -> Option<&StoreAddress> {
        let mut projects = self.backends.keys();
        match (projects.next(), projects.next()) {
            (Some(project), None) => Some(project),
            _ => None,
        }
    }

    /// Every in-process handle, in name order.
    pub fn local_handles(&self) -> impl Iterator<Item = (&StoreAddress, &LocalProjectHandle<S>)> {
        self.backends
            .iter()
            .filter_map(|(project, backend)| match backend {
                ProjectBackend::InProcess(handle) => Some((project, handle)),
                ProjectBackend::DedicatedProcess(_) => None,
            })
    }

    /// The rules in force, live and revoked.
    pub fn profile(&self) -> BoundaryProfile {
        self.profile
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Records a person's decision: an allow or a block.
    pub fn decide_rule(&self, rule: BoundaryRule) -> Result<(), RouteRefusal> {
        self.profile
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .decide_rule(rule)
            .map_err(|error| RouteRefusal::Invalid(error.to_string()))
    }

    /// Takes a decision back.
    pub fn revoke_rule(&self, id: &str, at: u64) -> Result<(), RouteRefusal> {
        self.profile
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .revoke(id, at)
            .map_err(|error| RouteRefusal::Invalid(error.to_string()))
    }

    /// Ends a run: its allow-once rules stop holding.
    pub fn end_run(&self, run: &str) {
        self.profile
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .end_run(run);
    }

    fn local(&self, project: &StoreAddress) -> Result<&LocalProjectHandle<S>, RouteRefusal> {
        match self.backends.get(project) {
            Some(ProjectBackend::InProcess(handle)) => Ok(handle),
            Some(ProjectBackend::DedicatedProcess(_)) => {
                Err(RouteRefusal::DedicatedProcessNotBuilt(project.clone()))
            }
            None => Err(RouteRefusal::UnknownProject(project.clone())),
        }
    }
}

impl<S> ProjectRouter for InProcessRouter<S> {
    type Service = S;

    fn projects(&self) -> Vec<StoreAddress> {
        self.backends.keys().cloned().collect()
    }

    fn enter(&self, project: &StoreAddress) -> Result<&LocalProjectHandle<S>, RouteRefusal> {
        self.local(project)
    }

    fn cross(&self, request: &BoundaryRequest) -> Result<&LocalProjectHandle<S>, RouteRefusal> {
        // Both ends are served here before the wall is asked, so an interrupt
        // never offers a grant toward a project that does not exist.
        self.local(&request.from)?;
        let target = self.local(&request.to)?;
        let decision = self
            .profile
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .decide(request)
            .map_err(|error| RouteRefusal::Invalid(error.to_string()))?;
        match decision {
            BoundaryDecision::SameProject | BoundaryDecision::Allowed { .. } => Ok(target),
            BoundaryDecision::Interrupted(interrupt) => {
                Err(RouteRefusal::Interrupted(Box::new(interrupt)))
            }
        }
    }
}
