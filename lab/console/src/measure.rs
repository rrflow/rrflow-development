//! One measurement run against a running RRD: writes, point reads, queries, BM25 text
//! search and vector search, each timed at the caller, plus the process's memory and the
//! project's bytes on disk. Every operation goes through the public contract.

mod records;
mod vectors;

use crate::config::Workload;
use crate::engine::{Engine, ProjectAccess};
use crate::error::Result;
use crate::host;
use crate::latency::Measurement;
use crate::run::{Configuration, EngineIdentity, Machine, Run, RUN_FORMAT};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// What a run is pointed at and what to call it.
pub struct Target<'a> {
    pub endpoint: &'a str,
    pub access: &'a ProjectAccess,
    pub label: &'a str,
    pub configuration: Option<Configuration>,
    /// The RRD process, for memory; found from the endpoint's port when absent.
    pub pid: Option<u32>,
    pub revision: &'a str,
}

pub fn now_unix_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_millis() as u64)
        .unwrap_or(0)
}

/// A name no earlier run in the same engine used, so runs never read each other's rows.
fn table_name(started: u64) -> String {
    format!("console_{started}")
}

pub fn run(target: &Target<'_>, workload: &Workload, progress: &dyn Fn(&str)) -> Result<Run> {
    let started = now_unix_ms();
    let timeout = Duration::from_secs(workload.request_timeout_s);
    let engine = Engine::connect(target.endpoint, target.access, timeout)?;
    let implementation = engine.implementation()?;
    let pid = target.pid.or_else(|| {
        let port = target.endpoint.rsplit(':').next()?.parse().ok()?;
        host::listening_pid(port)
    });
    let memory_before = pid.and_then(host::process_memory);
    let table = table_name(started);
    let mut measurements: Vec<Measurement> = Vec::new();
    let mut notes = Vec::new();

    progress("records: schema, writes, reads, queries, text search");
    records::measure(&engine, &table, workload, &mut measurements, progress)?;
    progress("vectors: ingest and exact search");
    let (vector_measurements, access_paths) =
        vectors::measure(target, &table, workload, timeout, progress)?;
    measurements.extend(vector_measurements);
    if !access_paths.is_empty() {
        notes.push(format!(
            "vector search access path reported by the engine: {access_paths}"
        ));
    }
    if pid.is_none() {
        notes.push("memory not read: the RRD process was not found on this machine".into());
    }
    Ok(Run {
        run_format: RUN_FORMAT,
        id: format!("{started}-{}", slug(target.label)),
        label: target.label.to_string(),
        started_at_unix_ms: started,
        finished_at_unix_ms: now_unix_ms(),
        engine: EngineIdentity {
            endpoint: target.endpoint.to_string(),
            instance: target.access.instance.clone(),
            implementation,
            revision: target.revision.to_string(),
        },
        configuration: target.configuration.clone(),
        workload: workload.clone(),
        measurements,
        memory_before,
        memory_after: pid.and_then(host::process_memory),
        storage_bytes: Some(host::directory_bytes(
            &target.access.project.join(".rrflow"),
        )),
        machine: Machine::this(),
        notes,
    })
}

/// A label as a file-name part: lower case letters, digits and hyphens.
pub fn slug(label: &str) -> String {
    let slug: String = label
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() {
                character.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        "run".into()
    } else {
        slug
    }
}
