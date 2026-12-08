use super::*;
use crate::coverage;
use crate::run::tests::sample;

fn repository_coverage() -> CoverageRecord {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../")
        .join(crate::config::COVERAGE_FILE);
    coverage::read(&path).unwrap()
}

#[test]
fn the_page_counts_the_coverage_record_and_has_every_toggle() {
    let record = repository_coverage();
    let summaries = coverage::summarize(&record);
    let runs = vec![sample("a", 1), sample("b", 2)];
    let page = render(&Inputs {
        coverage: &record,
        summaries: &summaries,
        runs: &runs,
        skipped: &[],
        suggestion: None,
        revision: "abc",
        generated_at: "now",
    });
    for (id, _) in PANELS {
        assert!(page.contains(&format!("data-panel=\"{id}\"")));
        assert!(page.contains(&format!("id=\"{id}\"")));
    }
    for summary in &summaries {
        assert!(
            page.contains(&format!("{} rows", summary.total)),
            "{}",
            summary.component
        );
    }
    for row in record
        .sections
        .iter()
        .flat_map(|section| &section.capabilities)
    {
        assert!(page.contains(&escape(&row.id)), "row {}", row.id);
    }
    assert!(page.contains("against the run before it"));
}

#[test]
fn text_from_files_is_escaped() {
    assert_eq!(
        escape("<a href=\"x\">&'"),
        "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
    );
}

#[test]
fn an_empty_history_says_how_to_make_a_run() {
    let record = repository_coverage();
    let summaries = coverage::summarize(&record);
    let page = render(&Inputs {
        coverage: &record,
        summaries: &summaries,
        runs: &[],
        skipped: &[],
        suggestion: None,
        revision: "abc",
        generated_at: "now",
    });
    assert!(page.contains("No run saved yet"));
    assert!(page.contains("No baseline run saved"));
}

#[test]
fn units_read_as_people_write_them() {
    assert_eq!(micros(950), "950 µs");
    assert_eq!(micros(1_500), "1.50 ms");
    assert_eq!(micros(2_000_000), "2.00 s");
    assert_eq!(bytes(1024 * 1024), "1.0 MiB");
}
