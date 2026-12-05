use super::cgroup::{self, WORKER_PREFIX};
use super::ManagedChild;
use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

/// The memory limit every fixture child runs under: 1 GiB, set by the owner
/// on 2026-12-05. Neither containment counts the read-only executable image,
/// so the size of this test binary no longer decides whether a child starts.
const CHILD_MEMORY_LIMIT: u64 = 1024 * 1024 * 1024;
/// What the memory fixture tries to use: twice the limit.
const CHILD_ATTEMPT: usize = 2 * CHILD_MEMORY_LIMIT as usize;

/// A child that died while starting reports an exit status here. Tests that
/// then terminate the child assert this first, so a dead child is a failure
/// and not a passing termination.
fn assert_running(child: &mut ManagedChild) {
    assert_eq!(
        child.wait(Duration::from_millis(250)).unwrap(),
        None,
        "the child exited while starting"
    );
}

#[test]
fn parent_death_marker_requires_complete_pid() {
    assert_eq!(completed_pid(""), None);
    assert_eq!(completed_pid("12"), None);
    assert_eq!(completed_pid("12x\n"), None);
    assert_eq!(completed_pid("0\n"), None);
    assert_eq!(completed_pid("123\n"), Some(123));
}

fn completed_pid(value: &str) -> Option<u32> {
    let digits = value.strip_suffix('\n')?;
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|pid| *pid != 0)
}

fn start(case: &str, memory: u64) -> std::io::Result<ManagedChild> {
    ManagedChild::spawn(
        &std::env::current_exe()?,
        &[
            OsStr::new("--ignored"),
            OsStr::new("--exact"),
            OsStr::new(case),
        ],
        memory,
    )
}

#[test]
fn cgroup_membership_and_mount_are_parsed() {
    let membership = "12:memory:/legacy\n0::/system.slice/rrflow.service\n";
    assert_eq!(
        cgroup::unified_path(membership),
        Some("/system.slice/rrflow.service")
    );
    assert_eq!(cgroup::unified_path("4:memory:/x\n"), None);
    let mounts = "29 23 0:26 / /sys/fs/cgroup/memory rw - cgroup cgroup rw,memory\n\
                  30 23 0:27 / /sys/fs/cgroup rw,nosuid - cgroup2 cgroup2 rw\n";
    assert_eq!(cgroup::unified_mount(mounts), Some(("/sys/fs/cgroup", "/")));
    assert_eq!(
        cgroup::unified_mount("30 23 0:27 / /a\\040b rw - cgroup2 cgroup2 rw\n"),
        None
    );
    assert_eq!(
        cgroup::directory("/sys/fs/cgroup", "/", "/system.slice/a.service"),
        Some("/sys/fs/cgroup/system.slice/a.service".into())
    );
    assert_eq!(
        cgroup::directory("/sys/fs/cgroup", "/", "/"),
        Some("/sys/fs/cgroup".into())
    );
    assert_eq!(
        cgroup::directory("/c", "/system.slice", "/system.slice/a.service"),
        Some("/c/a.service".into())
    );
    assert_eq!(
        cgroup::directory("/c", "/system.slice", "/system.slicex"),
        None
    );
    assert_eq!(cgroup::directory("/c", "/", "/a/../b"), None);
}

/// Runs the memory fixture and checks the containment it ran under: an
/// out-of-memory kill under a cgroup, a refused mapping under `RLIMIT_DATA`.
fn assert_memory_limit_enforced() -> Option<std::path::PathBuf> {
    let mut child = start(
        "engine::attunement::linux_supervisor::tests::child_checks_limit",
        CHILD_MEMORY_LIMIT,
    )
    .unwrap();
    let path = child.memory_cgroup().map(Path::to_path_buf);
    let status = child.wait(Duration::from_secs(60)).unwrap();
    match &path {
        Some(path) => {
            assert_eq!(status, Some(137), "the worker was not killed at its limit");
            let events = std::fs::read_to_string(path.join("memory.events")).unwrap();
            let kills = events
                .lines()
                .find_map(|line| line.strip_prefix("oom_kill "))
                .and_then(|count| count.parse::<u64>().ok());
            assert!(kills >= Some(1), "no out-of-memory kill: {events}");
        }
        None => assert_eq!(status, Some(37)),
    }
    drop(child);
    if let Some(path) = &path {
        assert!(!path.exists(), "the worker's cgroup outlived it");
    }
    path
}

#[test]
fn native_linux_supervisor_enforces_memory_limit() {
    assert_memory_limit_enforced();
}

/// The CI qualification runs this alone in a systemd scope with
/// `Delegate=yes`, so the cgroup path is required rather than chosen.
#[test]
#[ignore = "needs a delegated cgroup v2; run by scripts/ci/run_parser_cgroup.py"]
fn delegated_cgroup_limits_parse_worker_memory() {
    let path = assert_memory_limit_enforced()
        .unwrap_or_else(|| panic!("the delegated cgroup was not used: {:?}", cgroup::refusal()));
    let own = cgroup::own_directory().unwrap();
    assert!(
        own.ends_with("rrflow-engine"),
        "the engine stayed in {own:?}"
    );
    assert_eq!(path.parent(), own.parent());
}

#[test]
fn native_linux_supervisor_kills_child_when_supervisor_process_dies() {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    use std::time::Instant;

    let mut supervisor = start(
        "engine::attunement::linux_supervisor::tests::child_supervises_a_child",
        CHILD_MEMORY_LIMIT,
    )
    .unwrap();
    let parent_pid = supervisor.id();
    let marker = marker_for(parent_pid);
    let started = Instant::now();
    let child_pid = loop {
        if let Ok(contents) = std::fs::read_to_string(&marker) {
            if let Some(pid) = completed_pid(&contents) {
                break pid;
            }
        }
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "child supervisor did not report its worker"
        );
        std::thread::sleep(Duration::from_millis(10));
    };
    // The fixture creates this file exclusively. Verify its PID belongs to the
    // spawned supervisor before opening a process handle or deleting the file.
    let status = std::fs::read_to_string(format!("/proc/{child_pid}/status")).unwrap();
    let parent_line = status
        .lines()
        .find(|line| line.starts_with("PPid:"))
        .unwrap();
    assert_eq!(parent_line[5..].trim().parse::<u32>().unwrap(), parent_pid);
    // SAFETY: pidfd_open creates a handle to the verified child; ownership is
    // transferred to OwnedFd only when the syscall succeeds.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, child_pid, 0) } as i32;
    assert!(
        fd >= 0,
        "pidfd_open is required for this test: {}",
        std::io::Error::last_os_error()
    );
    let observed = unsafe { OwnedFd::from_raw_fd(fd) };
    supervisor.terminate().unwrap();
    assert!(supervisor.wait(Duration::from_secs(15)).unwrap().is_some());
    let mut wait = libc::pollfd {
        fd: observed.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: wait points to one initialized pollfd with a live pidfd.
    assert_eq!(unsafe { libc::poll(&mut wait, 1, 15_000) }, 1);
    assert_ne!(
        wait.revents & (libc::POLLIN | libc::POLLHUP),
        0,
        "worker survived supervisor process death"
    );
    std::fs::remove_file(marker).unwrap();
}

fn marker_for(pid: u32) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("rrflow-linux-supervisor-{pid}.pid"))
}

#[test]
#[ignore = "subprocess fixture; run by native_linux_supervisor_kills_child_when_supervisor_process_dies"]
fn child_supervises_a_child() {
    use std::io::Write;
    let mut worker = start(
        "engine::attunement::linux_supervisor::tests::child_waits",
        CHILD_MEMORY_LIMIT,
    )
    .unwrap();
    // Without a marker the parent test fails: a worker that died at start
    // must not count as a worker killed by its supervisor's death.
    assert_running(&mut worker);
    let mut marker = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(marker_for(std::process::id()))
        .unwrap();
    writeln!(marker, "{}", worker.id()).unwrap();
    marker.flush().unwrap();
    std::thread::sleep(Duration::from_secs(30));
    drop(worker);
}

#[test]
fn native_linux_supervisor_terminates_and_reaps_child() {
    let mut child = start(
        "engine::attunement::linux_supervisor::tests::child_waits",
        CHILD_MEMORY_LIMIT,
    )
    .unwrap();
    assert_eq!(child.wait(Duration::from_millis(50)).unwrap(), None);
    child.terminate().unwrap();
    assert!(child.wait(Duration::from_secs(15)).unwrap().is_some());
}

#[test]
fn native_linux_supervisor_drop_terminates_owned_child() {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    let mut child = start(
        "engine::attunement::linux_supervisor::tests::child_waits",
        CHILD_MEMORY_LIMIT,
    )
    .unwrap();
    assert_running(&mut child);
    // SAFETY: pidfd_open creates a descriptor for this live owned child.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, child.id(), 0) } as i32;
    assert!(
        fd >= 0,
        "pidfd_open failed: {}",
        std::io::Error::last_os_error()
    );
    // SAFETY: the successful syscall returned an owned descriptor.
    let observed = unsafe { OwnedFd::from_raw_fd(fd) };
    drop(child);
    let mut wait = libc::pollfd {
        fd: observed.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: wait describes a live pidfd and a finite timeout.
    assert_eq!(unsafe { libc::poll(&mut wait, 1, 15_000) }, 1);
    assert_ne!(wait.revents & (libc::POLLIN | libc::POLLHUP), 0);
}

#[test]
fn native_linux_supervisor_denies_zero_budget() {
    assert!(start(
        "engine::attunement::linux_supervisor::tests::child_waits",
        0
    )
    .is_err());
}

#[test]
fn native_linux_worker_survives_requesting_thread_exit() {
    let mut child = std::thread::spawn(|| {
        start(
            "engine::attunement::linux_supervisor::tests::child_waits",
            CHILD_MEMORY_LIMIT,
        )
        .unwrap()
    })
    .join()
    .unwrap();
    assert_eq!(child.wait(Duration::from_millis(250)).unwrap(), None);
    child.terminate().unwrap();
    assert_eq!(child.wait(Duration::from_secs(15)).unwrap(), Some(137));
}

#[test]
#[ignore = "subprocess fixture; run by native_linux_supervisor_enforces_memory_limit"]
fn child_checks_limit() {
    let own = cgroup::own_directory().ok().filter(|path| {
        path.file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with(WORKER_PREFIX))
    });
    match own {
        Some(path) => child_exceeds_cgroup(&path),
        None => child_exceeds_data_limit(),
    }
}

/// Under a cgroup the limit and swap are checked, then pages are touched past
/// the limit. The kernel kills the child before it can exit with 46.
fn child_exceeds_cgroup(path: &Path) -> ! {
    let read = |name: &str| std::fs::read_to_string(path.join(name)).unwrap_or_default();
    if read("memory.max").trim() != CHILD_MEMORY_LIMIT.to_string() {
        std::process::exit(43);
    }
    if path.join("memory.swap.max").exists() && read("memory.swap.max").trim() != "0" {
        std::process::exit(44);
    }
    let chunk = 64 * 1024 * 1024;
    let mut held = Vec::new();
    while held.len() * chunk < CHILD_ATTEMPT {
        held.push(vec![1_u8; chunk]);
    }
    std::hint::black_box(&held);
    std::process::exit(46);
}

/// Under `RLIMIT_DATA` the limit is checked and a writable mapping past it
/// must be refused.
fn child_exceeds_data_limit() -> ! {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: limit points to writable storage for getrlimit.
    if unsafe { libc::getrlimit(libc::RLIMIT_DATA, &mut limit) } != 0 {
        std::process::exit(41);
    }
    if limit.rlim_cur != CHILD_MEMORY_LIMIT || limit.rlim_max != CHILD_MEMORY_LIMIT {
        std::process::exit(42);
    }
    // SAFETY: an anonymous mapping is requested and its failure is checked.
    let allocation = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            CHILD_ATTEMPT,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
            -1,
            0,
        )
    };
    if allocation != libc::MAP_FAILED {
        // SAFETY: this is the successful mapping returned immediately above.
        unsafe { libc::munmap(allocation, CHILD_ATTEMPT) };
        std::process::exit(45);
    }
    std::process::exit(37);
}

#[test]
#[ignore = "subprocess fixture; run by native_linux_supervisor_terminates_and_reaps_child"]
fn child_waits() {
    std::thread::sleep(Duration::from_secs(30));
}
