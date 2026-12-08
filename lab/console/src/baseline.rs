//! Baseline configurations: each one is installed fresh with the shipped `rrflow` binary,
//! served, measured with the same workload and stopped. The saved runs are what the
//! suggested defaults are worked out from. The console only drives the public CLI.

use crate::config::Workload;
use crate::engine::ProjectAccess;
use crate::error::{Error, Result};
use crate::measure::{self, Target};
use crate::run::{self, Configuration, Run};
use std::collections::BTreeMap;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// The engine's bundled storage configuration, which every baseline starts from.
pub const BUNDLED_CONFIGURATION: &str =
    "rrd/engine/assets/install/default-engram-configuration-v3.toml";

/// A port apart from `rrflow serve`'s default, so a baseline never meets a person's RRD.
pub const DEFAULT_PORT: u16 = 9478;

/// How long a freshly served RRD may take to accept connections.
pub const SERVE_READY_TIMEOUT: Duration = Duration::from_secs(60);

pub struct Baseline {
    pub name: &'static str,
    pub purpose: &'static str,
    /// `[storage]` keys whose bundled value this configuration replaces.
    pub overrides: &'static [(&'static str, &'static str)],
    pub cold_history: bool,
}

pub const CONFIGURATIONS: [Baseline; 4] = [
    Baseline {
        name: "shipped",
        purpose: "The bundled default, unchanged: what every installation gets today.",
        overrides: &[],
        cold_history: true,
    },
    Baseline {
        name: "no-cold-history",
        purpose: "The bundled default without the cold columnar history tier, to price what the tier costs a hot workload.",
        overrides: &[],
        cold_history: false,
    },
    Baseline {
        name: "small-memory",
        purpose: "A laptop or small container: an 8 MiB page cache, 32 MiB of mutable memory and earlier flushes.",
        overrides: &[
            ("page_cache_bytes", "8388608"),
            ("mutable_accounted_bytes", "33554432"),
            ("memtable_flush_target_versions", "65536"),
            ("wal_flush_target_bytes", "8388608"),
        ],
        cold_history: true,
    },
    Baseline {
        name: "large-cache",
        purpose: "A server with memory to spare: a 512 MiB page cache, everything else as shipped.",
        overrides: &[("page_cache_bytes", "536870912")],
        cold_history: true,
    },
];

pub fn find(name: &str) -> Result<&'static Baseline> {
    CONFIGURATIONS
        .iter()
        .find(|baseline| baseline.name == name)
        .ok_or_else(|| {
            let names: Vec<&str> = CONFIGURATIONS
                .iter()
                .map(|baseline| baseline.name)
                .collect();
            Error::Usage(format!(
                "no baseline named `{name}`; the baselines are {}",
                names.join(", ")
            ))
        })
}

/// The bundled configuration with this baseline's values in place. Every key must already
/// be in `[storage]`, so a renamed setting fails here instead of being silently added.
pub fn configuration_text(bundled: &str, baseline: &Baseline) -> Result<String> {
    let mut remaining: BTreeMap<&str, &str> = baseline.overrides.iter().copied().collect();
    let mut section = String::new();
    let mut out = String::with_capacity(bundled.len());
    for line in bundled.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            section = trimmed.trim_matches(|c| c == '[' || c == ']').to_string();
        }
        if !baseline.cold_history && section == "storage.cold_history" {
            continue;
        }
        if section == "storage" {
            if let Some((key, _)) = trimmed.split_once('=') {
                if let Some(value) = remaining.remove(key.trim()) {
                    out.push_str(&format!("{} = {value}\n", key.trim()));
                    continue;
                }
            }
        }
        out.push_str(line);
        out.push('\n');
    }
    if let Some(key) = remaining.keys().next() {
        return Err(Error::Usage(format!(
            "`{key}` is not a [storage] setting in {BUNDLED_CONFIGURATION}"
        )));
    }
    Ok(out)
}

pub fn configuration_record(baseline: &Baseline) -> Configuration {
    Configuration {
        name: baseline.name.to_string(),
        purpose: baseline.purpose.to_string(),
        storage_overrides: baseline
            .overrides
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect(),
        cold_history: baseline.cold_history,
    }
}

pub struct Options<'a> {
    /// The `rrflow` binary under test.
    pub rrflow: &'a Path,
    /// The repository root, for the bundled configuration.
    pub repository: &'a Path,
    /// Scratch space; each configuration gets a fresh project below it.
    pub work: &'a Path,
    pub runs: &'a Path,
    pub port: u16,
    pub repeats: u32,
    pub revision: &'a str,
}

/// Installs, serves, measures and stops each configuration in turn, saving every run.
pub fn run_all(
    options: &Options<'_>,
    baselines: &[&Baseline],
    workload: &Workload,
    progress: &dyn Fn(&str),
) -> Result<Vec<PathBuf>> {
    let bundled_path = options.repository.join(BUNDLED_CONFIGURATION);
    let bundled = std::fs::read_to_string(&bundled_path)
        .map_err(|error| Error::io(bundled_path.display(), error))?;
    let mut saved = Vec::new();
    for baseline in baselines {
        for repeat in 1..=options.repeats {
            progress(&format!(
                "{} ({repeat} of {}): install",
                baseline.name, options.repeats
            ));
            let run = one(options, baseline, &bundled, repeat, workload, progress)?;
            saved.push(run::save(options.runs, &run)?);
        }
    }
    Ok(saved)
}

fn one(
    options: &Options<'_>,
    baseline: &Baseline,
    bundled: &str,
    repeat: u32,
    workload: &Workload,
    progress: &dyn Fn(&str),
) -> Result<Run> {
    let root = options.work.join(format!(
        "{}-{repeat}-{}",
        baseline.name,
        measure::now_unix_ms()
    ));
    let project = root.join("project");
    let registry = root.join("registry");
    for directory in [&project, &registry] {
        std::fs::create_dir_all(directory)
            .map_err(|error| Error::io(directory.display(), error))?;
    }
    let cli = Cli {
        binary: options.rrflow,
        registry: &registry,
    };
    let configuration_path = root.join("engram-configuration.toml");
    std::fs::write(&configuration_path, configuration_text(bundled, baseline)?)
        .map_err(|error| Error::io(configuration_path.display(), error))?;

    let identity = cli.json(&["install", "identity"])?;
    let identity = text_field(&identity, &["installation_identity"])?;
    let project_arg = project.display().to_string();
    let configuration_arg = configuration_path.display().to_string();
    let plan = cli.json(&[
        "install",
        "plan",
        "--project",
        &project_arg,
        "--identity",
        &identity,
        "--mode",
        "fresh",
        "--configuration",
        &configuration_arg,
    ])?;
    let digest = text_field(&plan, &["installation", "plan_sha256"])?;
    let plan_path = root.join("plan.json");
    std::fs::write(&plan_path, serde_json::to_vec_pretty(&plan)?)
        .map_err(|error| Error::io(plan_path.display(), error))?;
    let plan_arg = plan_path.display().to_string();
    cli.json(&[
        "install",
        "apply",
        "--project",
        &project_arg,
        "--mode",
        "fresh",
        "--plan",
        &plan_arg,
        "--expect",
        &digest,
    ])?;

    let bind = SocketAddr::from(([127, 0, 0, 1], options.port));
    progress(&format!("{}: serve on {bind}", baseline.name));
    let log = std::fs::File::create(root.join("serve.log"))
        .map_err(|error| Error::io("serve.log", error))?;
    let mut server = cli
        .command(&[
            "serve",
            "--project",
            &project_arg,
            "--bind",
            &bind.to_string(),
        ])
        .stdout(
            log.try_clone()
                .map_err(|error| Error::io("serve.log", error))?,
        )
        .stderr(log)
        .spawn()
        .map_err(|error| Error::io(options.rrflow.display(), error))?;
    let outcome = wait_ready(&mut server, bind).and_then(|()| {
        let access = ProjectAccess::read(&project)?;
        let endpoint = bind.to_string();
        let label = baseline.name;
        measure::run(
            &Target {
                endpoint: &endpoint,
                access: &access,
                label,
                configuration: Some(configuration_record(baseline)),
                pid: Some(server.id()),
                revision: options.revision,
            },
            workload,
            progress,
        )
    });
    let stopped = cli.status(&["stop", "--project", &project_arg]);
    let _ = server.wait();
    let run = outcome?;
    stopped?;
    Ok(run)
}

fn wait_ready(server: &mut Child, bind: SocketAddr) -> Result<()> {
    let deadline = Instant::now() + SERVE_READY_TIMEOUT;
    while Instant::now() < deadline {
        if let Ok(Some(status)) = server.try_wait() {
            return Err(Error::Engine(format!(
                "rrflow serve exited before it was ready: {status}"
            )));
        }
        if TcpStream::connect_timeout(&bind, Duration::from_millis(200)).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let _ = server.kill();
    Err(Error::Engine(format!(
        "rrflow serve did not accept connections on {bind} within {SERVE_READY_TIMEOUT:?}"
    )))
}

struct Cli<'a> {
    binary: &'a Path,
    registry: &'a Path,
}

impl Cli<'_> {
    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(self.binary);
        command
            .args(args)
            .env("RRFLOW_INSTANCE_REGISTRY", self.registry)
            .stdin(Stdio::null());
        command
    }

    fn json(&self, args: &[&str]) -> Result<serde_json::Value> {
        let mut full = vec!["--json"];
        full.extend_from_slice(args);
        let output = self
            .command(&full)
            .output()
            .map_err(|error| Error::io(self.binary.display(), error))?;
        if !output.status.success() {
            return Err(Error::Engine(format!(
                "rrflow {} failed ({}): {}",
                args.join(" "),
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )));
        }
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    fn status(&self, args: &[&str]) -> Result<()> {
        let output = self
            .command(args)
            .output()
            .map_err(|error| Error::io(self.binary.display(), error))?;
        if output.status.success() {
            Ok(())
        } else {
            Err(Error::Engine(format!(
                "rrflow {} failed ({}): {}",
                args.join(" "),
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }
}

fn text_field(value: &serde_json::Value, path: &[&str]) -> Result<String> {
    let mut current = value;
    for key in path {
        current = current
            .get(key)
            .ok_or_else(|| Error::Engine(format!("rrflow output has no `{}`", path.join("."))))?;
    }
    current
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| Error::Engine(format!("rrflow output `{}` is not text", path.join("."))))
}

#[cfg(test)]
mod tests;
