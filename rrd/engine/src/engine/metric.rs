//! What this engine process has measured of its own work, and the read of it.
//!
//! The registry holds counters and histograms for the instruments the signal
//! catalogue names and a boundary already owns: an operation's count, duration
//! and requests in flight, recorded by the server around each request; and the
//! wait for the one writer slot, recorded at transaction admission. Process
//! memory and CPU time are asked of the platform when the values are read.
//! Nothing here is written to the project: the values start at zero with the
//! process and are gone with it.

use super::*;
use rrd_contract::{
    DurationHistogram, MetricSnapshot, OperationMetric, ProcessMetric, ReadMetrics, RequestContext,
    WriterHoldMetric, WriterSlotMetric, MAX_METRIC_WRITER_WORK, METRIC_DURATION_BOUNDS_MICROS,
    METRIC_SNAPSHOT_FORMAT_VERSION,
};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const BUCKETS: usize = METRIC_DURATION_BOUNDS_MICROS.len() + 1;

#[derive(Debug, Clone, Copy, Default)]
struct Durations {
    counts: [u64; BUCKETS],
    sum_micros: u64,
    max_micros: u64,
}

impl Durations {
    fn record(&mut self, elapsed: Duration) {
        let micros = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
        let bucket = METRIC_DURATION_BOUNDS_MICROS
            .iter()
            .position(|bound| micros <= *bound)
            .unwrap_or(BUCKETS - 1);
        self.counts[bucket] = self.counts[bucket].saturating_add(1);
        self.sum_micros = self.sum_micros.saturating_add(micros);
        self.max_micros = self.max_micros.max(micros);
    }

    fn add(&mut self, other: &Self) {
        for (count, more) in self.counts.iter_mut().zip(other.counts) {
            *count = count.saturating_add(more);
        }
        self.sum_micros = self.sum_micros.saturating_add(other.sum_micros);
        self.max_micros = self.max_micros.max(other.max_micros);
    }

    fn public(&self) -> DurationHistogram {
        DurationHistogram {
            bounds_micros: METRIC_DURATION_BOUNDS_MICROS.to_vec(),
            counts: self.counts.to_vec(),
            sum_micros: self.sum_micros,
            max_micros: self.max_micros,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct OperationCounters {
    succeeded: u64,
    refused: u64,
    in_flight: u64,
    duration: Durations,
}

#[derive(Debug, Default)]
struct WriterSlotCounters {
    admitted: Durations,
    refused: Durations,
    /// By the full type name of the request each writer carried.
    held: BTreeMap<&'static str, Durations>,
}

/// The process's measurements. One lock for each instrument family: a request
/// takes the operations lock twice and holds it for a map lookup.
#[derive(Debug)]
pub(in crate::engine) struct MetricRegistry {
    since_unix_ms: u64,
    operations: Mutex<BTreeMap<&'static str, OperationCounters>>,
    writer_slot: Mutex<WriterSlotCounters>,
}

impl Default for MetricRegistry {
    fn default() -> Self {
        Self {
            since_unix_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |since| {
                    u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
                }),
            operations: Mutex::default(),
            writer_slot: Mutex::default(),
        }
    }
}

impl MetricRegistry {
    // A measurement never fails the work it measures: a lock poisoned by a
    // panic elsewhere still holds counters that are each whole.
    fn operations(&self) -> std::sync::MutexGuard<'_, BTreeMap<&'static str, OperationCounters>> {
        self.operations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// One writer's wait for the slot, admitted or refused.
    pub(in crate::engine) fn writer_waited(&self, waited: Duration, admitted: bool) {
        let mut slot = self
            .writer_slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if admitted {
            slot.admitted.record(waited);
        } else {
            slot.refused.record(waited);
        }
    }
}

impl MetricRegistry {
    /// One writer gave the slot back after holding it this long.
    pub(in crate::engine) fn writer_held(&self, work: &'static str, held: Duration) {
        self.writer_slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .held
            .entry(work)
            .or_default()
            .record(held);
    }
}

/// A type's name without the modules it lives in: `SaveMemory` for
/// `rrd_contract::memory::SaveMemory`, and the same inside a tuple or a
/// generic. Kept within the contract's name length.
fn work_name(type_name: &str) -> String {
    let mut name = String::new();
    let mut word = String::new();
    for character in type_name.chars() {
        if character.is_alphanumeric() || character == '_' || character == ':' {
            word.push(character);
        } else {
            name.push_str(word.rsplit("::").next().unwrap_or(&word));
            word.clear();
            name.push(character);
        }
    }
    name.push_str(word.rsplit("::").next().unwrap_or(&word));
    // A borrowed request's elided lifetime is not part of what the work is.
    let mut name = name.replace("<'_>", "");
    let mut end = name.len().min(rrd_contract::MAX_ID_BYTES);
    while !name.is_char_boundary(end) {
        end -= 1;
    }
    name.truncate(end);
    name
}

/// One request being measured. Answering it records its duration; dropping it
/// unanswered (the handler was lost) records it as refused, so a request in
/// flight is never left counted for ever.
#[derive(Debug)]
pub struct OperationMeasure<'a> {
    registry: &'a MetricRegistry,
    operation: &'static str,
    started: Instant,
    answered: bool,
}

impl OperationMeasure<'_> {
    /// The request was answered, with a success status or any other.
    pub fn answered(mut self, succeeded: bool) {
        self.finish(succeeded);
    }

    fn finish(&mut self, succeeded: bool) {
        if std::mem::replace(&mut self.answered, true) {
            return;
        }
        let mut operations = self.registry.operations();
        let counters = operations.entry(self.operation).or_default();
        counters.in_flight = counters.in_flight.saturating_sub(1);
        if succeeded {
            counters.succeeded = counters.succeeded.saturating_add(1);
        } else {
            counters.refused = counters.refused.saturating_add(1);
        }
        counters.duration.record(self.started.elapsed());
    }
}

impl Drop for OperationMeasure<'_> {
    fn drop(&mut self) {
        self.finish(false);
    }
}

impl RrdEngine {
    /// Begin measuring one request of the named catalogue operation. The
    /// caller is the boundary that receives requests and names them from the
    /// closed catalogue; a caller's text is never a name here.
    pub fn measure_operation(&self, operation: &'static str) -> OperationMeasure<'_> {
        self.metrics
            .operations()
            .entry(operation)
            .or_default()
            .in_flight += 1;
        OperationMeasure {
            registry: &self.metrics,
            operation,
            started: Instant::now(),
            answered: false,
        }
    }

    /// What this process has measured since it started. Authorization and
    /// scope are those of the other diagnostic reads.
    pub fn read_metrics(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ReadMetrics,
        context: &RequestContext,
        now: u64,
    ) -> Result<MetricSnapshot> {
        request
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        self.authorize(
            session_id,
            token,
            SecurityAction::DiagnosticsRead,
            now,
            context.request_id.as_str(),
            context.operation_id.as_str(),
        )?;
        self.query_scope(&request.scope)?;
        let snapshot = self.metric_snapshot(now)?;
        snapshot
            .validate()
            .map_err(|error| ServiceError::Contract(error.to_string()))?;
        Ok(snapshot)
    }

    fn metric_snapshot(&self, now: u64) -> Result<MetricSnapshot> {
        let operations = self
            .metrics
            .operations()
            .iter()
            .map(|(operation, counters)| OperationMetric {
                operation: (*operation).to_owned(),
                succeeded: counters.succeeded,
                refused: counters.refused,
                in_flight: counters.in_flight,
                duration: counters.duration.public(),
            })
            .collect();
        let admission = self.transaction_admission_snapshot()?;
        let slot = self
            .metrics
            .writer_slot
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let writer_slot = WriterSlotMetric {
            waiting: admission.queued_requests as u64,
            held: admission.active,
            admitted: slot.admitted.counts.iter().sum(),
            refused: slot.refused.counts.iter().sum(),
            wait: slot.admitted.public(),
            refused_wait: slot.refused.public(),
            holders: {
                // Two types of one name in different modules are one kind of work here.
                let mut by_name = BTreeMap::<String, Durations>::new();
                for (type_name, held) in &slot.held {
                    by_name.entry(work_name(type_name)).or_default().add(held);
                }
                by_name
                    .into_iter()
                    .take(MAX_METRIC_WRITER_WORK)
                    .map(|(work, held)| WriterHoldMetric {
                        work,
                        held: held.public(),
                    })
                    .collect()
            },
        };
        drop(slot);
        Ok(MetricSnapshot {
            format_version: METRIC_SNAPSHOT_FORMAT_VERSION,
            instance_id: self.instance_id().clone(),
            // A clock set back after the process started must not make the
            // snapshot claim it was observed before measuring began.
            observed_at_unix_ms: now.max(self.metrics.since_unix_ms),
            measured_since_unix_ms: self.metrics.since_unix_ms,
            operations,
            writer_slot,
            process: process_metric(),
        })
    }
}

#[cfg(windows)]
fn process_metric() -> ProcessMetric {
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
fn process_metric() -> ProcessMetric {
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
fn process_metric() -> ProcessMetric {
    ProcessMetric {
        resident_bytes: None,
        cpu_time_ms: None,
    }
}

/// The second field of `/proc/self/statm`: resident pages.
#[cfg(any(target_os = "linux", test))]
fn linux_resident_pages(statm: &str) -> Option<u64> {
    statm.split_ascii_whitespace().nth(1)?.parse().ok()
}

/// User plus system clock ticks from `/proc/self/stat`. The process name is in
/// parentheses and may hold spaces, so fields are counted after its last `)`.
#[cfg(any(target_os = "linux", test))]
fn linux_cpu_ticks(stat: &str) -> Option<u64> {
    let mut fields = stat.rsplit_once(')')?.1.split_ascii_whitespace();
    // After the name: state is field 3 of the line, utime 14 and stime 15.
    let user: u64 = fields.nth(11)?.parse().ok()?;
    let system: u64 = fields.next()?.parse().ok()?;
    user.checked_add(system)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_duration_lands_in_the_first_bucket_whose_bound_holds_it() {
        let mut durations = Durations::default();
        durations.record(Duration::from_micros(100));
        durations.record(Duration::from_micros(101));
        durations.record(Duration::from_secs(600));
        assert_eq!(durations.counts[0], 1);
        assert_eq!(durations.counts[1], 1);
        assert_eq!(durations.counts[BUCKETS - 1], 1);
        assert_eq!(durations.max_micros, 600_000_000);
        assert_eq!(durations.sum_micros, 600_000_201);
    }

    #[test]
    fn a_request_is_in_flight_until_answered_and_a_lost_one_counts_as_refused() {
        let registry = MetricRegistry::default();
        let measure = |operation| {
            registry
                .operations()
                .entry(operation)
                .or_default()
                .in_flight += 1;
            OperationMeasure {
                registry: &registry,
                operation,
                started: Instant::now(),
                answered: false,
            }
        };
        let first = measure("memory-save");
        let lost = measure("memory-save");
        assert_eq!(registry.operations()["memory-save"].in_flight, 2);
        first.answered(true);
        drop(lost);
        let counters = registry.operations()["memory-save"];
        assert_eq!(
            (counters.in_flight, counters.succeeded, counters.refused),
            (0, 1, 1)
        );
        assert_eq!(counters.duration.counts.iter().sum::<u64>(), 2);
    }

    #[test]
    fn writer_waits_are_kept_apart_by_whether_the_writer_was_admitted() {
        let registry = MetricRegistry::default();
        registry.writer_waited(Duration::from_millis(2), true);
        registry.writer_waited(Duration::from_secs(4), false);
        let slot = registry.writer_slot.lock().unwrap();
        assert_eq!(slot.admitted.counts.iter().sum::<u64>(), 1);
        assert_eq!(slot.refused.max_micros, 4_000_000);
    }

    #[test]
    fn a_kind_of_work_is_named_without_its_modules() {
        assert_eq!(work_name("rrd_contract::memory::SaveMemory"), "SaveMemory");
        assert_eq!(
            work_name(
                "(&rrflow_kv::RuntimeCommit, &alloc::vec::Vec<rrflow_kv::ControlTransition>)"
            ),
            "(&RuntimeCommit, &Vec<ControlTransition>)"
        );
        assert_eq!(work_name("str"), "str");
        assert_eq!(
            work_name("rrd_engine::engine::attunement::inventory::ParseCommit<'_>"),
            "ParseCommit"
        );
        assert!(work_name(&"a::".repeat(4_000)).len() <= rrd_contract::MAX_ID_BYTES);
    }

    #[test]
    fn linux_process_files_are_read_by_field_even_with_spaces_in_the_name() {
        assert_eq!(
            linux_resident_pages("5000 1234 300 1 0 900 0\n"),
            Some(1234)
        );
        let stat = "42 (a b) c) S 1 42 42 0 -1 4194304 100 0 0 0 250 50 0 0 20 0 9 0 1 1 1\n";
        assert_eq!(linux_cpu_ticks(stat), Some(300));
        assert_eq!(linux_cpu_ticks("no parenthesis"), None);
    }

    #[test]
    fn this_process_reports_memory_and_cpu_where_the_platform_gives_them() {
        let process = process_metric();
        if cfg!(any(windows, target_os = "linux")) {
            assert!(process.resident_bytes.is_some_and(|bytes| bytes > 0));
            assert!(process.cpu_time_ms.is_some());
        } else {
            assert_eq!(process.resident_bytes, None);
        }
    }
}
