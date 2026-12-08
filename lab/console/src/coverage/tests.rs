use super::*;

fn repository_record() -> CoverageRecord {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    read(&root.join(crate::config::COVERAGE_FILE)).unwrap()
}

#[test]
fn the_summary_counts_every_row_of_the_repository_record_once() {
    let record = repository_record();
    let summaries = summarize(&record);
    assert_eq!(summaries.len(), record.sections.len());
    for (summary, section) in summaries.iter().zip(&record.sections) {
        assert_eq!(summary.total, section.capabilities.len());
        let by_status: usize = summary.by_status.values().sum();
        assert_eq!(by_status, summary.total, "{}", summary.id);
        let by_group: usize = summary.by_group.values().flat_map(|row| row.values()).sum();
        assert_eq!(by_group, summary.total, "{}", summary.id);
    }
}

#[test]
fn rejected_rows_do_not_lower_the_built_share() {
    let summary = SectionSummary {
        id: "x".into(),
        component: "x".into(),
        measured_against: None,
        total: 4,
        by_status: [("built", 1), ("rejected", 2), ("missing", 1)]
            .into_iter()
            .map(|(status, count)| (status.to_string(), count))
            .collect(),
        by_group: BTreeMap::new(),
    };
    assert_eq!(summary.built_share(), Some(0.5));
}

#[test]
fn an_unknown_status_is_refused_rather_than_counted() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("coverage.json");
    std::fs::write(
        &path,
        r#"{"contract_version":1,"measured_at":{"revision":"r","date":"d"},
            "sections":[{"id":"s","component":"c","reference":null,
            "capabilities":[{"id":"a","group":"g","capability":"c","reference_term":"t","status":"maybe"}]}]}"#,
    )
    .unwrap();
    assert!(read(&path).is_err());
}
