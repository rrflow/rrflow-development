//! The parse worker's cgroup v2 memory limit. Each worker gets its own cgroup
//! with `memory.max` set to the policy's `max_memory_bytes` and swap set to 0,
//! so the kernel charges the pages the worker actually uses and kills it when
//! it goes over. The size of the engine image the worker re-executes does not
//! count, unlike `RLIMIT_AS`.
//!
//! The engine needs a cgroup it may manage: its own, delegated to it, with the
//! memory controller available. cgroup v2 lets a cgroup hand controllers to
//! children only while it holds no processes itself, so when the engine is the
//! only process in its cgroup it moves itself into a leaf, `rrflow-engine`,
//! and enables `memory` for its children. This is the arrangement systemd
//! documents for a unit with `Delegate=yes`. When any step is refused, the
//! engine leaves its cgroup as it found it and the supervisor uses
//! `RLIMIT_DATA` instead.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// The leaf the engine moves itself into so its cgroup can delegate memory.
const ENGINE_LEAF: &str = "rrflow-engine";
/// Prefix of every worker cgroup; the engine's PID and a counter follow it.
pub(super) const WORKER_PREFIX: &str = "rrflow-parse-";
/// How long removal waits for a killed worker to leave its cgroup.
const REMOVAL_WAIT: Duration = Duration::from_secs(2);
/// Worker cgroups nest only when a worker starts workers itself; the
/// supervisor tests do. Removal descends no further than this.
const REMOVAL_DEPTH: usize = 4;

static NEXT_WORKER: AtomicU64 = AtomicU64::new(1);
static HIERARCHY: OnceLock<Option<Hierarchy>> = OnceLock::new();

/// A cgroup whose children may carry a memory limit.
pub(super) struct Hierarchy {
    base: PathBuf,
}

/// The process-wide hierarchy, adopted on first use. `None` means workers run
/// under `RLIMIT_DATA`; the reason is logged once.
pub(super) fn hierarchy() -> Option<&'static Hierarchy> {
    HIERARCHY
        .get_or_init(|| match Hierarchy::adopt() {
            Ok(hierarchy) => {
                tracing::info!(
                    target: "rrflow::attunement",
                    cgroup = %hierarchy.base.display(),
                    "parse workers run under a cgroup v2 memory limit"
                );
                Some(hierarchy)
            }
            Err(reason) => {
                tracing::warn!(
                    target: "rrflow::attunement",
                    %reason,
                    "no delegated cgroup v2 memory controller; parse workers run under RLIMIT_DATA"
                );
                None
            }
        })
        .as_ref()
}

/// Why the engine's cgroup was refused, asked again so a test can show it.
/// Adoption is repeatable: an adopted cgroup already delegates memory.
#[cfg(test)]
pub(super) fn refusal() -> Option<io::Error> {
    Hierarchy::adopt().err()
}

impl Hierarchy {
    fn adopt() -> io::Result<Self> {
        let base = own_directory()?;
        let controllers = read_control(&base.join("cgroup.controllers"))?;
        if !lists(&controllers, "memory") {
            return Err(refused(format!(
                "the memory controller is not available to {}",
                base.display()
            )));
        }
        if lists(
            &read_control(&base.join("cgroup.subtree_control"))?,
            "memory",
        ) {
            return Ok(Self { base });
        }
        let me = std::process::id();
        let members = read_control(&base.join("cgroup.procs"))?;
        if members.split_whitespace().ne([me.to_string().as_str()]) {
            return Err(refused(format!(
                "other processes share {}, so it cannot delegate memory",
                base.display()
            )));
        }
        let leaf = base.join(ENGINE_LEAF);
        match fs::create_dir(&leaf) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                return Err(refused(format!(
                    "cannot create {}: {error}",
                    leaf.display()
                )))
            }
        }
        if let Err(error) = write_control(&leaf.join("cgroup.procs"), &me.to_string()) {
            let _ = fs::remove_dir(&leaf);
            return Err(refused(format!(
                "cannot move into {}: {error}",
                leaf.display()
            )));
        }
        if let Err(error) = write_control(&base.join("cgroup.subtree_control"), "+memory") {
            // Put the engine back where it was found.
            let _ = write_control(&base.join("cgroup.procs"), &me.to_string());
            let _ = fs::remove_dir(&leaf);
            return Err(refused(format!(
                "cannot enable memory for children of {}: {error}",
                base.display()
            )));
        }
        Ok(Self { base })
    }

    /// Creates one worker's cgroup with its limit set, ready to join.
    pub(super) fn worker(&self, limit: u64) -> io::Result<WorkerCgroup> {
        let number = NEXT_WORKER.fetch_add(1, Ordering::Relaxed);
        let path = self
            .base
            .join(format!("{WORKER_PREFIX}{}-{number}", std::process::id()));
        fs::create_dir(&path)?;
        let mut cgroup = WorkerCgroup { path, procs: None };
        write_control(&cgroup.path.join("memory.max"), &limit.to_string())?;
        // The file is absent when the kernel does not account swap; then there
        // is no swap limit to set.
        match write_control(&cgroup.path.join("memory.swap.max"), "0") {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        cgroup.procs = Some(
            OpenOptions::new()
                .write(true)
                .open(cgroup.path.join("cgroup.procs"))?,
        );
        Ok(cgroup)
    }
}

/// One worker's cgroup. Dropping it removes the cgroup once the worker is gone.
pub(super) struct WorkerCgroup {
    path: PathBuf,
    procs: Option<File>,
}

impl WorkerCgroup {
    /// The open `cgroup.procs` of this cgroup. Writing `0` to it moves the
    /// writing process, which is how the child joins between fork and exec.
    pub(super) fn entry(&self) -> RawFd {
        self.procs
            .as_ref()
            .expect("procs is open until drop")
            .as_raw_fd()
    }

    #[cfg(test)]
    pub(super) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for WorkerCgroup {
    fn drop(&mut self) {
        self.procs.take();
        let started = Instant::now();
        while remove_tree(&self.path, REMOVAL_DEPTH).is_err() && started.elapsed() < REMOVAL_WAIT {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// Removes a cgroup and the empty cgroups below it. cgroupfs keeps a cgroup's
/// interface files itself; only its child directories need removing first.
fn remove_tree(path: &Path, depth: usize) -> io::Result<()> {
    if depth > 0 {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                remove_tree(&entry.path(), depth - 1)?;
            }
        }
    }
    match fs::remove_dir(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        other => other,
    }
}

/// The directory of this process's cgroup v2 membership.
pub(super) fn own_directory() -> io::Result<PathBuf> {
    let membership = fs::read_to_string("/proc/self/cgroup")
        .map_err(|error| refused(format!("cannot read /proc/self/cgroup: {error}")))?;
    let path = unified_path(&membership)
        .ok_or_else(|| refused("the process has no cgroup v2 membership".into()))?;
    let mounts = fs::read_to_string("/proc/self/mountinfo")
        .map_err(|error| refused(format!("cannot read /proc/self/mountinfo: {error}")))?;
    let (mount_point, mount_root) =
        unified_mount(&mounts).ok_or_else(|| refused("no cgroup2 filesystem is mounted".into()))?;
    directory(mount_point, mount_root, path)
        .ok_or_else(|| refused(format!("cgroup {path} is outside the mounted cgroup2 tree")))
}

/// The cgroup v2 path in `/proc/self/cgroup` content: the `0::` line.
pub(super) fn unified_path(membership: &str) -> Option<&str> {
    membership
        .lines()
        .find_map(|line| line.strip_prefix("0::"))
        .filter(|path| path.starts_with('/'))
}

/// The mount point and mounted root of the first cgroup2 mount in
/// `/proc/self/mountinfo` content. Escaped paths are refused.
pub(super) fn unified_mount(mountinfo: &str) -> Option<(&str, &str)> {
    mountinfo.lines().find_map(|line| {
        let (fields, filesystem) = line.split_once(" - ")?;
        if filesystem.split(' ').next()? != "cgroup2" {
            return None;
        }
        let mut fields = fields.split(' ');
        let root = fields.nth(3)?;
        let point = fields.next()?;
        (!root.contains('\\') && !point.contains('\\')).then_some((point, root))
    })
}

/// Joins a membership path, relative to the mounted root, onto the mount point.
pub(super) fn directory(mount_point: &str, mount_root: &str, path: &str) -> Option<PathBuf> {
    let relative = if mount_root == "/" {
        path
    } else {
        let rest = path.strip_prefix(mount_root)?;
        if !rest.is_empty() && !rest.starts_with('/') {
            return None;
        }
        rest
    };
    let relative = relative.trim_start_matches('/');
    if relative.split('/').any(|part| part == "..") {
        return None;
    }
    Some(Path::new(mount_point).join(relative))
}

fn lists(control: &str, controller: &str) -> bool {
    control.split_whitespace().any(|name| name == controller)
}

fn read_control(path: &Path) -> io::Result<String> {
    fs::read_to_string(path)
        .map_err(|error| refused(format!("cannot read {}: {error}", path.display())))
}

fn write_control(path: &Path, value: &str) -> io::Result<()> {
    OpenOptions::new()
        .write(true)
        .open(path)?
        .write_all(value.as_bytes())
}

/// Why the engine's cgroup cannot hold worker cgroups.
fn refused(reason: String) -> io::Error {
    io::Error::other(reason)
}
