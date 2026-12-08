//! Suggested defaults, worked out from baseline runs and nothing else. A suggestion names
//! the runs it rests on, the machine they ran on and the rule that picked it, so it can be
//! checked and re-run. It changes no installed or bundled configuration: that stays the
//! owner's call.

use crate::error::{Error, Result};
use crate::run::{Machine, Run};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SUGGESTION_FORMAT: u32 = 1;

/// The configuration every other one is compared against: the bundled default.
pub const BASELINE: &str = "shipped";

/// Two configurations whose scores differ by less than this are a tie. A tie that includes
/// the shipped configuration keeps it, since nothing measured says to change; otherwise the
/// one that used less memory wins it.
pub const TIE_BAND: f64 = 0.05;

pub const RULE: &str = "For each configuration, take the median p95 of every operation across its \
runs, divide by the shipped configuration's median p95 for the same operation, and take the \
geometric mean of those ratios. Lowest score wins. Scores within 5% of the best are a tie: a tie \
that includes the shipped configuration keeps it, because nothing measured says to change it; \
any other tie goes to the lower peak resident memory.";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Suggestion {
    pub suggestion_format: u32,
    pub made_at_unix_ms: u64,
    pub machine: Machine,
    pub rule: String,
    pub baseline: String,
    pub scores: Vec<Score>,
    /// The configuration the rule picked.
    pub pick: String,
    pub pick_reason: String,
    /// The `[storage]` values that differ from the bundled default for the pick.
    pub storage_overrides: BTreeMap<String, String>,
    pub cold_history: bool,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Score {
    pub configuration: String,
    pub purpose: String,
    pub runs: Vec<String>,
    /// Geometric mean of p95 ratios against the baseline; 1.0 is the baseline itself.
    pub p95_ratio: f64,
    pub operations_compared: usize,
    pub peak_resident_bytes: Option<u64>,
    pub storage_bytes: Option<u64>,
    /// operation -> median p95 in microseconds
    pub p95_us: BTreeMap<String, u64>,
}

fn median(mut values: Vec<u64>) -> Option<u64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    Some(values[values.len() / 2])
}

fn summarize(name: &str, runs: &[&Run]) -> Score {
    let mut samples: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for run in runs {
        for measurement in &run.measurements {
            if measurement.count > 0 {
                samples
                    .entry(measurement.name.clone())
                    .or_default()
                    .push(measurement.p95_us);
            }
        }
    }
    Score {
        configuration: name.to_string(),
        purpose: runs
            .first()
            .and_then(|run| run.configuration.as_ref())
            .map(|configuration| configuration.purpose.clone())
            .unwrap_or_default(),
        runs: runs.iter().map(|run| run.id.clone()).collect(),
        p95_ratio: f64::NAN,
        operations_compared: 0,
        peak_resident_bytes: runs
            .iter()
            .filter_map(|run| {
                run.memory_after
                    .as_ref()
                    .map(|memory| memory.peak_resident_bytes)
            })
            .max(),
        storage_bytes: median(runs.iter().filter_map(|run| run.storage_bytes).collect()),
        p95_us: samples
            .into_iter()
            .filter_map(|(name, values)| median(values).map(|value| (name, value)))
            .collect(),
    }
}

/// Works out the suggestion from runs that carry a baseline configuration. Runs without
/// one, and runs whose workload differs from the baseline's, are left out.
pub fn suggest(runs: &[Run], made_at_unix_ms: u64) -> Result<Suggestion> {
    let baseline_runs: Vec<&Run> = runs
        .iter()
        .filter(|run| {
            run.configuration
                .as_ref()
                .is_some_and(|c| c.name == BASELINE)
        })
        .collect();
    let Some(reference) = baseline_runs.last() else {
        return Err(Error::Usage(format!(
            "no run of the `{BASELINE}` configuration to compare against"
        )));
    };
    let workload = reference.workload.clone();
    let machine = reference.machine.clone();
    let mut grouped: BTreeMap<String, Vec<&Run>> = BTreeMap::new();
    for run in runs {
        let Some(configuration) = &run.configuration else {
            continue;
        };
        if run.workload == workload && run.machine == machine {
            grouped
                .entry(configuration.name.clone())
                .or_default()
                .push(run);
        }
    }
    let base = summarize(BASELINE, &grouped[BASELINE]);
    let mut scores: Vec<Score> = grouped
        .iter()
        .map(|(name, runs)| {
            let mut score = summarize(name, runs);
            let ratios: Vec<f64> = score
                .p95_us
                .iter()
                .filter_map(|(operation, value)| {
                    let reference = *base.p95_us.get(operation)?;
                    (reference > 0 && *value > 0).then(|| *value as f64 / reference as f64)
                })
                .collect();
            score.operations_compared = ratios.len();
            if !ratios.is_empty() {
                let log_mean =
                    ratios.iter().map(|ratio| ratio.ln()).sum::<f64>() / ratios.len() as f64;
                score.p95_ratio = log_mean.exp();
            }
            score
        })
        .collect();
    scores.sort_by(|left, right| left.p95_ratio.total_cmp(&right.p95_ratio));
    let best = scores
        .iter()
        .find(|score| score.p95_ratio.is_finite())
        .map(|score| score.p95_ratio)
        .ok_or_else(|| {
            Error::Usage("no configuration has an operation in common with the baseline".into())
        })?;
    let in_band =
        |score: &&Score| score.p95_ratio.is_finite() && score.p95_ratio <= best * (1.0 + TIE_BAND);
    let shipped_ties = scores
        .iter()
        .filter(in_band)
        .any(|score| score.configuration == BASELINE);
    let pick = scores
        .iter()
        .filter(in_band)
        .min_by_key(|score| {
            (
                !(shipped_ties && score.configuration == BASELINE),
                score.peak_resident_bytes.unwrap_or(u64::MAX),
            )
        })
        .expect("the best score is within its own band");
    let pick_run = grouped[&pick.configuration]
        .last()
        .and_then(|run| run.configuration.clone())
        .expect("grouped runs carry a configuration");
    let tied = scores.iter().filter(in_band).count();
    let tie_note = match (tied > 1, pick.configuration == BASELINE) {
        (false, _) => String::new(),
        (true, true) => {
            format!("; {tied} configurations tied within 5%, so nothing measured says to change it")
        }
        (true, false) => {
            format!("; {tied} configurations tied within 5%, and it used the least memory")
        }
    };
    let pick_reason = format!(
        "p95 at {:.2}x the shipped configuration across {} operations{tie_note}",
        pick.p95_ratio, pick.operations_compared,
    );
    Ok(Suggestion {
        suggestion_format: SUGGESTION_FORMAT,
        made_at_unix_ms,
        label: format!(
            "measured on {} {} with {} cpus; suggested, not applied",
            machine.os, machine.arch, machine.cpus
        ),
        machine,
        rule: RULE.to_string(),
        baseline: BASELINE.to_string(),
        pick: pick.configuration.clone(),
        pick_reason,
        storage_overrides: pick_run.storage_overrides,
        cold_history: pick_run.cold_history,
        scores,
    })
}

#[cfg(test)]
mod tests;
