//! The operator's namespaces, and which project is kept in each.
//!
//! A namespace groups projects. It exists because the operator created it,
//! with or without projects in it, and a project is served as
//! `namespace::project` only in a namespace that exists. The record is one
//! private file in the instance registry's directory, under the registry's
//! lock, so whoever may write that directory administers the namespaces: the
//! local operator, with no credential and nothing over the network.
//!
//! Unlike the registry's entries this file is authority, so it is never
//! skipped when it cannot be read: every operation on it fails instead.
//! Dropping a namespace or releasing a project changes this record only; no
//! project file is touched.

use super::*;
use rrflow_kv::StoreAddress;

const NAMESPACES_FILE: &str = ".namespaces.json";
const NAMESPACES_FORMAT: u16 = 1;
const MAX_NAMESPACES_BYTES: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NamespaceRecord {
    format_version: u16,
    namespaces: Vec<NamespaceEntry>,
    projects: Vec<PlacedProject>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct NamespaceEntry {
    name: String,
    created_at: u64,
}

/// One project and the name it is kept under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedProject {
    pub address: StoreAddress,
    /// The canonical project root when it was placed.
    pub project_root: String,
    pub instance_id: CanonicalId,
}

/// One namespace with the projects kept in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NamespaceListing {
    pub name: String,
    pub created_at: u64,
    pub projects: Vec<PlacedProjectStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlacedProjectStatus {
    /// `namespace::project`.
    pub served_as: String,
    pub project_root: String,
    pub instance_id: CanonicalId,
    /// False when the project folder no longer exists.
    pub project_present: bool,
    /// What the project's serving record says: a candidate until
    /// `rrflow ready` proves it.
    pub endpoint: Option<String>,
    pub process_id: Option<u32>,
}

fn refused<T>(reason: String) -> Result<T> {
    Err(ServiceError::Contract(reason))
}

/// Checks a namespace name by the rule the engine serves names under.
fn check_namespace(name: &str) -> Result<()> {
    StoreAddress::new(name, "project")
        .map(|_| ())
        .map_err(|error| ServiceError::Contract(error.to_string()))
}

impl NamespaceRecord {
    fn require(&self, namespace: &str) -> Result<()> {
        if self.namespaces.iter().any(|entry| entry.name == namespace) {
            return Ok(());
        }
        refused(format!(
            "namespace {namespace} does not exist; create it with `rrflow namespace create {namespace}`"
        ))
    }
}

impl InstanceRegistry {
    /// Creates an empty namespace. One that exists is refused.
    pub fn create_namespace(&self, name: &str, created_at: u64) -> Result<()> {
        check_namespace(name)?;
        self.change_namespaces(|record| {
            if record.namespaces.iter().any(|entry| entry.name == name) {
                return refused(format!("namespace {name} already exists"));
            }
            record.namespaces.push(NamespaceEntry {
                name: name.to_owned(),
                created_at,
            });
            record
                .namespaces
                .sort_by(|left, right| left.name.cmp(&right.name));
            Ok(())
        })
    }

    /// Drops an empty namespace. One that holds a project is refused.
    pub fn drop_namespace(&self, name: &str) -> Result<()> {
        self.change_namespaces(|record| {
            record.require(name)?;
            let held: Vec<String> = record
                .projects
                .iter()
                .filter(|project| project.address.namespace() == name)
                .map(|project| format!("{} at {}", project.address, project.project_root))
                .collect();
            if !held.is_empty() {
                return refused(format!(
                    "namespace {name} holds {}; move or release each project first",
                    held.join(", ")
                ));
            }
            record.namespaces.retain(|entry| entry.name != name);
            Ok(())
        })
    }

    /// Keeps an installed project under `address`, in place of any name it
    /// had. Refused when the namespace does not exist, when another project
    /// has the name, or while the project is served under a different one.
    pub fn place_project(&self, project: &Path, address: &StoreAddress) -> Result<PlacedProject> {
        let locator = RrdEngine::read_project_locator(project)?;
        let placed = PlacedProject {
            address: address.clone(),
            project_root: canonical_root(project)?,
            instance_id: locator.identity.instance_id,
        };
        let served_as =
            RrdEngine::read_serving_record(project)?.and_then(|record| record.served_as);
        self.change_namespaces(|record| {
            record.require(address.namespace())?;
            if let Some(other) = record.projects.iter().find(|other| {
                other.address == *address && other.project_root != placed.project_root
            }) {
                return refused(format!(
                    "{address} is already the project at {}",
                    other.project_root
                ));
            }
            let kept = record
                .projects
                .iter()
                .position(|other| other.project_root == placed.project_root);
            let moves = kept.is_none_or(|at| record.projects[at].address != *address);
            // A killed server leaves its record, so this can refuse a project
            // nobody serves; `rrflow stop` or the next serve clears it.
            if let Some(name) = served_as.filter(|name| moves && *name != address.to_string()) {
                return refused(format!(
                    "this project is being served as {name}; stop it before it is moved"
                ));
            }
            if let Some(at) = kept {
                record.projects.remove(at);
            }
            record.projects.push(placed.clone());
            record
                .projects
                .sort_by(|left, right| left.address.cmp(&right.address));
            Ok(placed)
        })
    }

    /// Takes a project out of its namespace and returns the name it had. The
    /// project folder may be gone; nothing in it is read or changed beyond
    /// its serving record.
    pub fn release_project(&self, project: &Path) -> Result<Option<StoreAddress>> {
        let root = canonical_root(project).or_else(|_| {
            std::path::absolute(project)
                .map(|path| path.display().to_string())
                .map_err(storage)
        })?;
        if project.is_dir() && RrdEngine::read_serving_record(project)?.is_some() {
            return refused("this project is being served; stop it before it is released".into());
        }
        // A folder that is gone has no canonical form, only the one typed.
        let plain = |path: &str| path.trim_start_matches(r"\\?\").to_owned();
        self.change_namespaces(|record| {
            let kept = record
                .projects
                .iter()
                .position(|placed| plain(&placed.project_root) == plain(&root));
            Ok(kept.map(|at| record.projects.remove(at).address))
        })
    }

    /// The name a project is kept under, or its folder's when it is in no
    /// namespace: what a person types to delete it.
    pub fn project_name(&self, project: &Path) -> Result<String> {
        let root = canonical_root(project)?;
        let kept = match self.open(false)? {
            None => NamespaceRecord::default(),
            Some(directory) => read_record(&directory)?,
        };
        if let Some(placed) = kept
            .projects
            .iter()
            .find(|entry| entry.project_root == root)
        {
            return Ok(placed.address.to_string());
        }
        Path::new(&root)
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .ok_or_else(|| ServiceError::Contract("the project folder has no name".into()))
    }

    /// Forgets a deleted project: its place in a namespace and its entry. One
    /// that was forgotten already is no error.
    pub fn forget_project(&self, project_root: &str, instance_id: &CanonicalId) -> Result<()> {
        if self.open(false)?.is_none() {
            return Ok(());
        }
        self.change_namespaces(|record| {
            record.projects.retain(|placed| {
                placed.project_root != project_root || placed.instance_id != *instance_id
            });
            Ok(())
        })?;
        self.remove_entry(project_root, instance_id)
    }

    /// Every namespace, empty ones included, with its projects and what each
    /// project records now.
    pub fn namespaces(&self) -> Result<Vec<NamespaceListing>> {
        let record = match self.open(false)? {
            None => NamespaceRecord::default(),
            // The file is moved into place whole, so a read needs no lock.
            Some(directory) => read_record(&directory)?,
        };
        Ok(record
            .namespaces
            .iter()
            .map(|namespace| NamespaceListing {
                name: namespace.name.clone(),
                created_at: namespace.created_at,
                projects: record
                    .projects
                    .iter()
                    .filter(|placed| placed.address.namespace() == namespace.name)
                    .map(status)
                    .collect(),
            })
            .collect())
    }

    /// Runs one change under the registry's lock and writes the result whole.
    /// A refused change writes nothing.
    fn change_namespaces<T>(
        &self,
        change: impl FnOnce(&mut NamespaceRecord) -> Result<T>,
    ) -> Result<T> {
        let directory = self.open(true)?.ok_or_else(|| {
            ServiceError::Storage("the instance registry directory is absent".into())
        })?;
        let Some(_lock) = RegistryLock::acquire(
            open_lock_file(&directory, true)?,
            LockMode::Exclusive,
            self.lock_wait,
        )?
        else {
            return Err(self.busy());
        };
        let mut record = read_record(&directory)?;
        let changed = change(&mut record)?;
        record.format_version = NAMESPACES_FORMAT;
        let bytes = serde_json::to_vec(&record)
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        if bytes.len() as u64 > MAX_NAMESPACES_BYTES {
            return refused("the namespace record exceeds its byte bound".into());
        }
        write_whole(&directory, NAMESPACES_FILE, &bytes)?;
        Ok(changed)
    }
}

fn read_record(directory: &AnchoredPath) -> Result<NamespaceRecord> {
    let path = directory.join(NAMESPACES_FILE);
    let bytes = match read_private_anchored(&path, MAX_NAMESPACES_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(NamespaceRecord::default());
        }
        Err(error) => {
            return Err(ServiceError::Storage(format!(
                "the namespace record cannot be read: {error}"
            )));
        }
    };
    let record: NamespaceRecord = serde_json::from_slice(&bytes).map_err(|error| {
        ServiceError::Storage(format!("the namespace record is malformed: {error}"))
    })?;
    if record.format_version != NAMESPACES_FORMAT {
        return Err(ServiceError::Storage(
            "the namespace record has an unsupported format version".into(),
        ));
    }
    Ok(record)
}

fn canonical_root(project: &Path) -> Result<String> {
    std::fs::canonicalize(project)
        .map_err(storage)?
        .into_os_string()
        .into_string()
        .map_err(|_| ServiceError::Contract("the project root is not valid Unicode".into()))
}

fn status(placed: &PlacedProject) -> PlacedProjectStatus {
    let project = Path::new(&placed.project_root);
    let project_present = project.is_dir();
    let serving = project_present
        .then(|| RrdEngine::read_serving_record(project).ok().flatten())
        .flatten();
    PlacedProjectStatus {
        served_as: placed.address.to_string(),
        project_root: placed.project_root.clone(),
        instance_id: placed.instance_id.clone(),
        project_present,
        process_id: serving.as_ref().map(|record| record.process_id),
        endpoint: serving.map(|record| record.url),
    }
}
