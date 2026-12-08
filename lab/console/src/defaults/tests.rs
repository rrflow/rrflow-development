use super::*;
use crate::run::tests::{measurement, sample};
use crate::run::Configuration;

fn baseline_run(id: &str, started: u64, name: &str, p95: [u64; 2], peak: u64) -> Run {
    let mut run = sample(id, started);
    run.configuration = Some(Configuration {
        name: name.into(),
        purpose: format!("{name} purpose"),
        storage_overrides: if name == BASELINE {
            BTreeMap::new()
        } else {
            [("page_cache_bytes".to_string(), "1".to_string())].into()
        },
        cold_history: true,
    });
    run.measurements = vec![
        measurement("read.point", p95[0]),
        measurement("write.single", p95[1]),
    ];
    run.memory_after = Some(crate::host::ProcessMemory {
        resident_bytes: peak,
        peak_resident_bytes: peak,
    });
    run
}

#[test]
fn the_fastest_configuration_is_picked_and_scored_against_shipped() {
    let runs = vec![
        baseline_run("1", 1, BASELINE, [100, 100], 50),
        baseline_run("2", 2, "fast", [50, 50], 80),
        baseline_run("3", 3, "slow", [200, 200], 10),
    ];
    let suggestion = suggest(&runs, 9).unwrap();
    assert_eq!(suggestion.pick, "fast");
    let score = |name: &str| {
        suggestion
            .scores
            .iter()
            .find(|s| s.configuration == name)
            .unwrap()
            .p95_ratio
    };
    assert!((score(BASELINE) - 1.0).abs() < 1e-9);
    assert!((score("fast") - 0.5).abs() < 1e-9);
    assert!((score("slow") - 2.0).abs() < 1e-9);
    assert_eq!(
        suggestion
            .storage_overrides
            .get("page_cache_bytes")
            .map(String::as_str),
        Some("1")
    );
}

#[test]
fn a_tie_without_shipped_goes_to_the_configuration_that_used_less_memory() {
    let runs = vec![
        baseline_run("1", 1, BASELINE, [100, 100], 50),
        baseline_run("2", 2, "lean", [60, 60], 20),
        baseline_run("3", 3, "fat", [59, 60], 90),
    ];
    let suggestion = suggest(&runs, 9).unwrap();
    assert_eq!(suggestion.pick, "lean");
    assert!(suggestion.pick_reason.contains("least memory"));
}

#[test]
fn a_tie_with_shipped_keeps_shipped() {
    let runs = vec![
        baseline_run("1", 1, BASELINE, [100, 100], 50),
        baseline_run("2", 2, "lean", [99, 100], 20),
    ];
    let suggestion = suggest(&runs, 9).unwrap();
    assert_eq!(suggestion.pick, BASELINE);
    assert!(suggestion.storage_overrides.is_empty());
    assert!(suggestion
        .pick_reason
        .contains("nothing measured says to change it"));
}

#[test]
fn without_a_shipped_run_there_is_nothing_to_suggest() {
    let runs = vec![baseline_run("2", 2, "fast", [50, 50], 80)];
    assert!(suggest(&runs, 9).is_err());
}

#[test]
fn ad_hoc_runs_and_other_workloads_are_left_out() {
    let mut other = baseline_run("3", 3, "big", [1, 1], 1);
    other.workload = crate::config::Workload::default();
    let runs = vec![
        sample("0", 0),
        baseline_run("1", 1, BASELINE, [100, 100], 50),
        other,
    ];
    let suggestion = suggest(&runs, 9).unwrap();
    assert_eq!(suggestion.scores.len(), 1);
    assert_eq!(suggestion.pick, BASELINE);
}
