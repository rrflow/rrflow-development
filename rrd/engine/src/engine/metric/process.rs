//! This process's resident memory and CPU time, asked of the platform.

use rrd_contract::ProcessMetric;

#[cfg(windows)]
pub(super) fn process_metric() -> ProcessMetric {
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::ProcessStatus::{
        GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};

    // SAFETY: the pseudo-handle of this process is always valid; each call
    // writes only into the zeroed, correctly sized structures passed to it.
    unsafe {
        let process = GetCurrentProcess();
        let mut memory: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
        memory.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        let resident_bytes = (GetProcessMemoryInfo(process, &mut memory, memory.cb) != 0)
            .then_some(memory.WorkingSetSize as u64);
        let mut times: [FILETIME; 4] = std::mem::zeroed();
        let [created, exited, kernel, user] = &mut times;
        let cpu_time_ms =
            (GetProcessTimes(process, created, exited, kernel, user) != 0).then(|| {
                let ticks = |time: &FILETIME| {
                    (u64::from(time.dwHighDateTime) << 32) | u64::from(time.dwLowDateTime)
                };
                // A FILETIME tick is 100 nanoseconds.
                (ticks(kernel) + ticks(user)) / 10_000
            });
        ProcessMetric {
            resident_bytes,
            cpu_time_ms,
        }
    }
}

#[cfg(target_os = "linux")]
pub(super) fn process_metric() -> ProcessMetric {
    // SAFETY: sysconf reads a constant of the running system.
    let (page_bytes, ticks_per_second) = unsafe {
        (
            libc::sysconf(libc::_SC_PAGESIZE),
            libc::sysconf(libc::_SC_CLK_TCK),
        )
    };
    let resident_bytes = std::fs::read_to_string("/proc/self/statm")
        .ok()
        .and_then(|text| linux_resident_pages(&text))
        .zip(u64::try_from(page_bytes).ok())
        .map(|(pages, bytes)| pages.saturating_mul(bytes));
    let cpu_time_ms = std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|text| linux_cpu_ticks(&text))
        .zip(
            u64::try_from(ticks_per_second)
                .ok()
                .filter(|ticks| *ticks > 0),
        )
        .map(|(ticks, per_second)| ticks.saturating_mul(1_000) / per_second);
    ProcessMetric {
        resident_bytes,
        cpu_time_ms,
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
pub(super) fn process_metric() -> ProcessMetric {
    ProcessMetric {
        resident_bytes: None,
        cpu_time_ms: None,
    }
}

/// The second field of `/proc/self/statm`: resident pages.
#[cfg(any(target_os = "linux", test))]
pub(super) fn linux_resident_pages(statm: &str) -> Option<u64> {
    statm.split_ascii_whitespace().nth(1)?.parse().ok()
}

/// User plus system clock ticks from `/proc/self/stat`. The process name is in
/// parentheses and may hold spaces, so fields are counted after its last `)`.
#[cfg(any(target_os = "linux", test))]
pub(super) fn linux_cpu_ticks(stat: &str) -> Option<u64> {
    let mut fields = stat.rsplit_once(')')?.1.split_ascii_whitespace();
    // After the name: state is field 3 of the line, utime 14 and stime 15.
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    user.checked_add(system)
}
