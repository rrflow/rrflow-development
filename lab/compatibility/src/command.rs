//! The command line: check a profile, start its reference, record, run.

use crate::profile::Profile;
use crate::target::Target;
use crate::{report, Error, Result};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "rrflow-compatibility <command> --profile <folder> [options]

  check                              read the profile and check its definitions against each other
  reference start|stop --target <file>   start or stop the locked reference server in a container
  record --target <file> [--only <case id prefix>]
                                     run the cases against the reference and write its answers
  run --target <file> --out <folder> run the cases against a server and write the support report";

struct Arguments {
    words: Vec<String>,
    options: BTreeMap<String, String>,
}

fn parse(arguments: impl Iterator<Item = String>) -> Result<Arguments> {
    let mut words = Vec::new();
    let mut options = BTreeMap::new();
    let mut arguments = arguments.peekable();
    while let Some(argument) = arguments.next() {
        match argument.strip_prefix("--") {
            Some(name) => {
                let value = arguments
                    .next()
                    .ok_or_else(|| Error::Usage(format!("--{name} needs a value")))?;
                options.insert(name.to_owned(), value);
            }
            None => words.push(argument),
        }
    }
    Ok(Arguments { words, options })
}

impl Arguments {
    fn path(&self, name: &str) -> Result<PathBuf> {
        self.options
            .get(name)
            .map(PathBuf::from)
            .ok_or_else(|| Error::Usage(format!("--{name} is required")))
    }
}

fn execute(arguments: Arguments) -> Result<ExitCode> {
    let command: Vec<&str> = arguments.words.iter().map(String::as_str).collect();
    let profile = Profile::load(&arguments.path("profile")?)?;
    match command.as_slice() {
        ["check"] => {
            let cells: usize = profile.areas.iter().map(|area| area.cells.len()).sum();
            let waiting: usize = profile
                .cases
                .values()
                .flatten()
                .filter(|case| !case.needs.is_empty())
                .count();
            println!(
                "{}: {} areas, {cells} cells, {} cases ({waiting} need something the harness lacks), {} limits with {} cases",
                profile.id,
                profile.areas.len(),
                profile.case_count(),
                profile.allowlists.limits.len(),
                profile.allowlists.limits.len() * 3
            );
            println!(
                "reference: {} ({})",
                profile.lock.reference.image, profile.lock.reference.reports
            );
            let unlocked = profile.lock.unlocked_clients();
            if !unlocked.is_empty() {
                println!(
                    "clients selected but not locked by digest: {}",
                    unlocked.join(", ")
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        ["reference", action @ ("start" | "stop")] => {
            let target = Target::load(&arguments.path("target")?)?;
            if *action == "start" {
                target.start_reference(&profile.lock.reference)?;
                println!(
                    "{} is serving on {}:{}",
                    profile.lock.reference.image, target.host, target.port
                );
            } else {
                target.stop_reference()?;
            }
            Ok(ExitCode::SUCCESS)
        }
        ["record"] => {
            let target = Target::load(&arguments.path("target")?)?;
            let recorded = report::record(
                &profile,
                &target,
                arguments.options.get("only").map(String::as_str),
            )?;
            println!(
                "recorded {recorded} cases from {}",
                profile.lock.reference.image
            );
            Ok(ExitCode::SUCCESS)
        }
        ["run"] => {
            let target = Target::load(&arguments.path("target")?)?;
            let out = arguments.path("out")?;
            let result = report::run(&profile, &target)?;
            report::write(&result, &out)?;
            for (status, count) in &result.totals {
                println!("{status}: {count}");
            }
            println!("report: {}", out.join("report.md").display());
            Ok(if result.qualifies() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
        _ => Err(Error::Usage(USAGE.to_owned())),
    }
}

pub fn main() -> ExitCode {
    match parse(std::env::args().skip(1)).and_then(execute) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}
