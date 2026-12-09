//! The console's commands and their arguments.

use crate::config::{Workload, COVERAGE_FILE, DEFAULT_ENDPOINT};
use crate::defaults::{self, Suggestion};
use crate::engine::ProjectAccess;
use crate::error::{Error, Result};
use crate::{baseline, coverage, measure, panel, repository, run, server};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const USAGE: &str = "usage: rrflow-lab-console <command> [options]

  coverage [--repository DIR]
      Count the capability coverage record per component.
  measure --project DIR [--endpoint HOST:PORT] [--label NAME] [--runs DIR] [--smoke]
      Time writes, reads, queries, text and vector search on a running RRD and save the run.
  baseline --rrflow BIN [--configurations a,b] [--repeats N] [--work DIR] [--runs DIR]
           [--port N] [--smoke] [--repository DIR]
      Install, serve, measure and stop each baseline configuration, then suggest defaults.
  suggest [--runs DIR] [--out FILE]
      Work out suggested defaults from the baseline runs already saved.
  panels [--runs DIR] [--suggestion FILE] [--out FILE] [--repository DIR]
      Write the panels as one HTML page.
  serve [--runs DIR] [--suggestion FILE] [--port N] [--repository DIR]
      Serve the panels on 127.0.0.1, rendered again on every reload.

--repository defaults to the checkout around the current folder, else the one the console
was built from. --runs defaults to .rrflow/dev/console/runs in that checkout, or to the
committed baseline runs while that folder has none. --suggestion defaults to
<runs>/../suggested-defaults.json.";

struct Arguments {
    values: BTreeMap<String, String>,
    flags: Vec<String>,
}

impl Arguments {
    fn parse(arguments: &[String], flags: &[&str]) -> Result<Self> {
        let mut values = BTreeMap::new();
        let mut present = Vec::new();
        let mut iterator = arguments.iter();
        while let Some(argument) = iterator.next() {
            let Some(name) = argument.strip_prefix("--") else {
                return Err(Error::Usage(format!("unexpected `{argument}`\n\n{USAGE}")));
            };
            if flags.contains(&name) {
                present.push(name.to_string());
                continue;
            }
            let value = iterator
                .next()
                .ok_or_else(|| Error::Usage(format!("--{name} needs a value\n\n{USAGE}")))?;
            values.insert(name.to_string(), value.clone());
        }
        Ok(Self {
            values,
            flags: present,
        })
    }

    fn get(&self, name: &str) -> Option<&str> {
        self.values.get(name).map(String::as_str)
    }

    fn flag(&self, name: &str) -> bool {
        self.flags.iter().any(|flag| flag == name)
    }

    fn number<T: std::str::FromStr>(&self, name: &str, default: T) -> Result<T> {
        match self.get(name) {
            None => Ok(default),
            Some(text) => text
                .parse()
                .map_err(|_| Error::Usage(format!("--{name} must be a number, not `{text}`"))),
        }
    }
}

fn progress(message: &str) {
    eprintln!("· {message}");
}

/// The source revision of the checkout the console runs from.
fn revision(repository: &Path) -> String {
    std::process::Command::new("git")
        .args(["rev-parse", "--short=12", "HEAD"])
        .current_dir(repository)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".into())
}

fn workload(arguments: &Arguments) -> Workload {
    if arguments.flag("smoke") {
        Workload::smoke()
    } else {
        Workload::default()
    }
}

fn suggestion_path(arguments: &Arguments, runs: &Path) -> PathBuf {
    match arguments.get("suggestion").or_else(|| arguments.get("out")) {
        Some(path) => PathBuf::from(path),
        None => runs
            .parent()
            .unwrap_or(runs)
            .join("suggested-defaults.json"),
    }
}

pub fn main(arguments: &[String]) -> Result<()> {
    let Some((command, rest)) = arguments.split_first() else {
        return Err(Error::Usage(USAGE.into()));
    };
    let arguments = Arguments::parse(rest, &["smoke"])?;
    let repository = match arguments.get("repository") {
        Some(path) => PathBuf::from(path),
        None => repository::root(&std::env::current_dir()?)?,
    };
    let runs = repository::runs_to_save(&repository, arguments.get("runs"));
    match command.as_str() {
        "coverage" => {
            let record = coverage::read(&repository.join(COVERAGE_FILE))?;
            for summary in coverage::summarize(&record) {
                println!("{}", serde_json::to_string(&summary)?);
            }
            Ok(())
        }
        "measure" => {
            let project = arguments
                .get("project")
                .ok_or_else(|| Error::Usage("measure needs --project".into()))?;
            let access = ProjectAccess::read(Path::new(project))?;
            let endpoint = arguments.get("endpoint").unwrap_or(DEFAULT_ENDPOINT);
            let revision = revision(&repository);
            let target = measure::Target {
                endpoint,
                access: &access,
                label: arguments.get("label").unwrap_or("ad-hoc"),
                configuration: None,
                pid: None,
                revision: &revision,
            };
            let result = measure::run(&target, &workload(&arguments), &progress)?;
            println!("{}", run::save(&runs, &result)?.display());
            Ok(())
        }
        "baseline" => {
            let rrflow = arguments.get("rrflow").ok_or_else(|| {
                Error::Usage("baseline needs --rrflow, the binary under test".into())
            })?;
            let names = arguments
                .get("configurations")
                .map(|list| list.split(',').collect::<Vec<_>>());
            let selected = match names {
                None => baseline::CONFIGURATIONS.iter().collect(),
                Some(names) => names
                    .into_iter()
                    .map(baseline::find)
                    .collect::<Result<Vec<_>>>()?,
            };
            let revision = revision(&repository);
            let work = arguments.get("work").map_or_else(
                || repository.join(".rrflow/dev/console/work"),
                PathBuf::from,
            );
            let options = baseline::Options {
                rrflow: Path::new(rrflow),
                repository: &repository,
                work: &work,
                runs: &runs,
                port: arguments.number("port", baseline::DEFAULT_PORT)?,
                repeats: arguments.number("repeats", 1)?,
                revision: &revision,
            };
            for path in baseline::run_all(&options, &selected, &workload(&arguments), &progress)? {
                println!("{}", path.display());
            }
            write_suggestion(&runs, &suggestion_path(&arguments, &runs))
        }
        "suggest" => write_suggestion(&runs, &suggestion_path(&arguments, &runs)),
        "panels" => {
            let runs = repository::runs_to_show(&repository, arguments.get("runs"))?;
            let page = render(&repository, &runs, &suggestion_path(&arguments, &runs))?;
            match arguments.get("out") {
                Some(out) => std::fs::write(out, page).map_err(|error| Error::io(out, error)),
                None => {
                    print!("{page}");
                    Ok(())
                }
            }
        }
        "serve" => {
            let runs = repository::runs_to_show(&repository, arguments.get("runs"))?;
            let suggestion = suggestion_path(&arguments, &runs);
            progress(&format!("checkout {}", repository.display()));
            progress(&format!("runs {}", runs.display()));
            let port = arguments.number("port", 9479)?;
            server::serve(port, &|| render(&repository, &runs, &suggestion), &progress)
        }
        "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(Error::Usage(format!("no command `{other}`\n\n{USAGE}"))),
    }
}

fn write_suggestion(runs: &Path, out: &Path) -> Result<()> {
    let (saved, _) = run::list(runs)?;
    let suggestion = defaults::suggest(&saved, measure::now_unix_ms())?;
    if let Some(parent) = out.parent() {
        std::fs::create_dir_all(parent).map_err(|error| Error::io(parent.display(), error))?;
    }
    std::fs::write(out, serde_json::to_string_pretty(&suggestion)? + "\n")
        .map_err(|error| Error::io(out.display(), error))?;
    println!(
        "{}: {} ({})",
        out.display(),
        suggestion.pick,
        suggestion.pick_reason
    );
    Ok(())
}

fn render(repository: &Path, runs: &Path, suggestion: &Path) -> Result<String> {
    let record = coverage::read(&repository.join(COVERAGE_FILE))?;
    let summaries = coverage::summarize(&record);
    let (saved, skipped) = run::list(runs)?;
    let suggestion: Option<Suggestion> = match std::fs::read_to_string(suggestion) {
        Ok(text) => Some(serde_json::from_str(&text)?),
        Err(_) => None,
    };
    let generated_at = format!("unix ms {}", measure::now_unix_ms());
    Ok(panel::render(&panel::Inputs {
        coverage: &record,
        summaries: &summaries,
        runs: &saved,
        skipped: &skipped,
        suggestion: suggestion.as_ref(),
        revision: &revision(repository),
        generated_at: &generated_at,
    }))
}
