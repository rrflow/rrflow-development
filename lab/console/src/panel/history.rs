//! The history panel compares saved runs, and the baselines panel shows the measured
//! configurations and the suggestion worked out from them.

use super::{bytes, escape, measurement_rows, micros};
use crate::defaults::Suggestion;
use crate::run::Run;
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// The latest run against the one before it with the same label and workload, operation by
/// operation, then each operation's p95 over every comparable run.
pub(crate) fn history_panel(page: &mut String, runs: &[Run], skipped: &[String]) {
    page.push_str("<section class=\"panel\" id=\"history\"><h2>Run history</h2>");
    let _ = write!(page, "<p class=\"muted\">{} runs saved.</p>", runs.len());
    for note in skipped {
        let _ = write!(page, "<p class=\"worse\">skipped {}</p>", escape(note));
    }
    let Some(latest) = runs.last() else {
        page.push_str("</section>");
        return;
    };
    let comparable: Vec<&Run> = runs
        .iter()
        .filter(|run| run.label == latest.label && run.workload == latest.workload)
        .collect();
    if let [.., previous, current] = comparable.as_slice() {
        let _ = write!(
            page,
            "<h3>{} against the run before it</h3><table><tr><th class=\"l\">operation</th>\
             <th>p95 before</th><th>p95 now</th><th>change</th></tr>",
            escape(&current.label)
        );
        for measurement in &current.measurements {
            let Some(before) = previous.measurement(&measurement.name) else {
                continue;
            };
            let change = if before.p95_us == 0 {
                0.0
            } else {
                (measurement.p95_us as f64 - before.p95_us as f64) / before.p95_us as f64
            };
            let class = if change < -0.05 {
                "better"
            } else if change > 0.05 {
                "worse"
            } else {
                ""
            };
            let _ = write!(
                page,
                "<tr><td>{}</td><td>{}</td><td>{}</td><td class=\"{class}\">{:+.1}%</td></tr>",
                escape(&measurement.name),
                micros(before.p95_us),
                micros(measurement.p95_us),
                change * 100.0
            );
        }
        page.push_str("</table>");
    } else {
        page.push_str("<p class=\"muted\">One run with this label and workload so far; the next one is compared against it.</p>");
    }
    let operations: BTreeSet<&str> = comparable
        .iter()
        .flat_map(|run| {
            run.measurements
                .iter()
                .map(|measurement| measurement.name.as_str())
        })
        .collect();
    page.push_str("<h3>p95 over time</h3><table><tr><th class=\"l\">operation</th><th>runs</th><th class=\"l\">trend</th><th>lowest</th><th>highest</th></tr>");
    for operation in operations {
        let series: Vec<u64> = comparable
            .iter()
            .filter_map(|run| {
                run.measurement(operation)
                    .map(|measurement| measurement.p95_us)
            })
            .collect();
        let (low, high) = (
            series.iter().copied().min().unwrap_or(0),
            series.iter().copied().max().unwrap_or(0),
        );
        let _ = write!(
            page,
            "<tr><td>{}</td><td>{}</td><td class=\"l\">{}</td><td>{}</td><td>{}</td></tr>",
            escape(operation),
            series.len(),
            sparkline(&series),
            micros(low),
            micros(high)
        );
    }
    page.push_str("</table><details><summary>every saved run</summary><table><tr><th class=\"l\">run</th>\
        <th class=\"l\">label</th><th class=\"l\">engine</th><th>operations</th><th>peak memory</th><th>on disk</th></tr>");
    for run in runs.iter().rev() {
        let _ = write!(
            page,
            "<tr><td>{}</td><td class=\"l\">{}</td><td class=\"l\">{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            escape(&run.id),
            escape(&run.label),
            escape(&run.engine.implementation),
            run.measurements.len(),
            run.memory_after.as_ref().map(|memory| bytes(memory.peak_resident_bytes)).unwrap_or_else(|| "not read".into()),
            run.storage_bytes.map(bytes).unwrap_or_else(|| "not read".into())
        );
    }
    page.push_str("</table></details></section>");
}

/// A small line of the values, scaled between their own lowest and highest.
pub(crate) fn sparkline(series: &[u64]) -> String {
    const WIDTH: f64 = 160.0;
    const HEIGHT: f64 = 24.0;
    if series.len() < 2 {
        return String::new();
    }
    let low = *series.iter().min().unwrap_or(&0) as f64;
    let high = *series.iter().max().unwrap_or(&0) as f64;
    let span = (high - low).max(1.0);
    let step = WIDTH / (series.len() - 1) as f64;
    let points: Vec<String> = series
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let y = HEIGHT - 2.0 - (*value as f64 - low) / span * (HEIGHT - 4.0);
            format!("{:.1},{:.1}", index as f64 * step, y)
        })
        .collect();
    format!(
        "<svg class=\"spark\" width=\"{WIDTH}\" height=\"{HEIGHT}\" viewBox=\"0 0 {WIDTH} {HEIGHT}\">\
         <polyline fill=\"none\" stroke=\"#9fc3e6\" stroke-width=\"1.5\" points=\"{}\"/></svg>",
        points.join(" ")
    )
}

pub(crate) fn baselines_panel(page: &mut String, runs: &[Run], suggestion: Option<&Suggestion>) {
    page.push_str(
        "<section class=\"panel\" id=\"baselines\"><h2>Baselines and suggested defaults</h2>",
    );
    let baseline_runs: Vec<&Run> = runs
        .iter()
        .filter(|run| run.configuration.is_some())
        .collect();
    if baseline_runs.is_empty() {
        page.push_str(
            "<p>No baseline run saved. Run <code>rrflow-lab-console baseline</code>.</p></section>",
        );
        return;
    }
    if let Some(suggestion) = suggestion {
        let _ = write!(
            page,
            "<h3>Suggested: {} <span class=\"muted\">{}</span></h3><p>{}</p><p class=\"muted\">{}</p>",
            escape(&suggestion.pick),
            escape(&suggestion.label),
            escape(&suggestion.pick_reason),
            escape(&suggestion.rule)
        );
        page.push_str("<table><tr><th class=\"l\">storage setting</th><th class=\"l\">suggested value</th></tr>");
        if suggestion.storage_overrides.is_empty() {
            page.push_str("<tr><td colspan=\"2\">the bundled default, unchanged</td></tr>");
        }
        for (key, value) in &suggestion.storage_overrides {
            let _ = write!(
                page,
                "<tr><td>{}</td><td class=\"l\">{}</td></tr>",
                escape(key),
                escape(value)
            );
        }
        let _ = write!(
            page,
            "<tr><td>cold history</td><td class=\"l\">{}</td></tr></table>",
            if suggestion.cold_history { "on" } else { "off" }
        );
        page.push_str("<table><tr><th class=\"l\">configuration</th><th>p95 vs shipped</th><th>operations</th>\
            <th>peak memory</th><th>on disk</th><th>runs</th><th class=\"l\">purpose</th></tr>");
        for score in &suggestion.scores {
            let _ = write!(
                page,
                "<tr><td>{}</td><td>{:.2}x</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td class=\"wrap\">{}</td></tr>",
                escape(&score.configuration),
                score.p95_ratio,
                score.operations_compared,
                score.peak_resident_bytes.map(bytes).unwrap_or_else(|| "not read".into()),
                score.storage_bytes.map(bytes).unwrap_or_else(|| "not read".into()),
                score.runs.len(),
                escape(&score.purpose)
            );
        }
        page.push_str("</table>");
    }
    for run in baseline_runs.iter().rev() {
        let configuration = run.configuration.as_ref().expect("filtered above");
        let _ = write!(
            page,
            "<details><summary>{} · run {}</summary><p class=\"muted\">{}</p>",
            escape(&configuration.name),
            escape(&run.id),
            escape(&configuration.purpose)
        );
        measurement_rows(page, &run.measurements);
        page.push_str("</details>");
    }
    page.push_str("</section>");
}
