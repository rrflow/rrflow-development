use super::*;

/// A fixed measurement, so two samples with the same arguments compare equal.
pub(crate) fn measurement(name: &str, p95_us: u64) -> Measurement {
    Measurement {
        name: name.into(),
        count: 10,
        items: 10,
        mean_us: p95_us / 2,
        min_us: 1,
        p50_us: p95_us / 2,
        p95_us,
        p99_us: p95_us,
        max_us: p95_us,
        ops_per_s: 100.0,
        items_per_s: 100.0,
    }
}

pub(crate) fn sample(id: &str, started: u64) -> Run {
    Run {
        run_format: RUN_FORMAT,
        id: id.into(),
        label: "test".into(),
        started_at_unix_ms: started,
        finished_at_unix_ms: started + 1,
        engine: EngineIdentity {
            endpoint: "127.0.0.1:9477".into(),
            instance: "instance-x".into(),
            implementation: "rrflow 1.0.0".into(),
            revision: "abc".into(),
        },
        configuration: None,
        workload: Workload::smoke(),
        measurements: vec![measurement("write.single", 100)],
        memory_before: None,
        memory_after: None,
        storage_bytes: Some(10),
        machine: Machine::this(),
        notes: vec![],
    }
}

#[test]
fn runs_come_back_oldest_first_and_are_never_overwritten() {
    let directory = tempfile::tempdir().unwrap();
    save(directory.path(), &sample("b", 20)).unwrap();
    save(directory.path(), &sample("a", 10)).unwrap();
    assert!(save(directory.path(), &sample("a", 10)).is_err());
    let (runs, skipped) = list(directory.path()).unwrap();
    assert!(skipped.is_empty());
    assert_eq!(
        runs.iter().map(|run| run.id.as_str()).collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(runs[0], sample("a", 10));
}

#[test]
fn a_file_in_another_format_is_named_not_read() {
    let directory = tempfile::tempdir().unwrap();
    let mut old = sample("old", 1);
    old.run_format = 0;
    std::fs::write(
        directory.path().join("old.json"),
        serde_json::to_string(&old).unwrap(),
    )
    .unwrap();
    let (runs, skipped) = list(directory.path()).unwrap();
    assert!(runs.is_empty());
    assert_eq!(skipped.len(), 1);
}
