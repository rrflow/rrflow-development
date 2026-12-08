//! The internal build's panels, rendered as one self-contained page from the coverage record,
//! the saved runs and the suggested defaults. Each panel can be switched on and off; the
//! choice is kept in the browser. Nothing on the page is typed in by hand: every number comes
//! from a file the console read (framework rule C8: measured values, never a placeholder).

mod history;

use crate::coverage::{CoverageRecord, SectionSummary};
use crate::defaults::Suggestion;
use crate::latency::Measurement;
use crate::run::Run;
use std::fmt::Write as _;

pub struct Inputs<'a> {
    pub coverage: &'a CoverageRecord,
    pub summaries: &'a [SectionSummary],
    pub runs: &'a [Run],
    pub skipped: &'a [String],
    pub suggestion: Option<&'a Suggestion>,
    pub revision: &'a str,
    pub generated_at: &'a str,
}

pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

pub fn micros(value: u64) -> String {
    if value >= 1_000_000 {
        format!("{:.2} s", value as f64 / 1e6)
    } else if value >= 1_000 {
        format!("{:.2} ms", value as f64 / 1e3)
    } else {
        format!("{value} µs")
    }
}

pub fn bytes(value: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    if value as f64 >= MIB * 1024.0 {
        format!("{:.2} GiB", value as f64 / (MIB * 1024.0))
    } else {
        format!("{:.1} MiB", value as f64 / MIB)
    }
}

const STYLE: &str = r#"
body{font:14px/1.45 system-ui,sans-serif;margin:0;background:#101418;color:#e6e9ec}
header{padding:16px 24px;border-bottom:1px solid #2a3138;display:flex;flex-wrap:wrap;gap:16px;align-items:center}
header h1{font-size:18px;margin:0 16px 0 0}
header label{cursor:pointer;user-select:none;color:#b8c0c8}
main{padding:8px 24px 48px}
section.panel{margin:20px 0;padding:16px;border:1px solid #2a3138;border-radius:8px;background:#151b21}
section.panel h2{margin:0 0 4px;font-size:16px}
.muted{color:#8a949e}
table{border-collapse:collapse;margin:8px 0;width:100%}
th,td{padding:4px 8px;border-bottom:1px solid #222a31;text-align:right;white-space:nowrap}
th:first-child,td:first-child,td.l,th.l{text-align:left}
td.wrap{white-space:normal;text-align:left}
.bar{display:flex;height:14px;border-radius:3px;overflow:hidden;margin:6px 0;max-width:640px}
.built{background:#3fa86b}.partial{background:#d1a33a}.missing{background:#c4524a}.rejected{background:#5b6570}
.chip{display:inline-block;padding:0 6px;border-radius:3px;color:#101418;font-size:12px}
.better{color:#5fc98a}.worse{color:#e0766d}
details summary{cursor:pointer;color:#9fc3e6}
svg.spark{vertical-align:middle}
"#;

const SCRIPT: &str = r#"
for (const box of document.querySelectorAll('input[data-panel]')) {
  const id = box.dataset.panel, key = 'rrflow-console-' + id;
  box.checked = localStorage.getItem(key) !== 'off';
  const apply = () => { document.getElementById(id).hidden = !box.checked;
    localStorage.setItem(key, box.checked ? 'on' : 'off'); };
  box.addEventListener('change', apply); apply();
}
"#;

const PANELS: [(&str, &str); 4] = [
    ("coverage", "Coverage"),
    ("latest", "Latest run"),
    ("history", "Run history"),
    ("baselines", "Baselines and suggested defaults"),
];

pub fn render(inputs: &Inputs<'_>) -> String {
    let mut page = String::new();
    let _ = write!(
        page,
        "<!DOCTYPE html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\
         <title>RRFlow internal build</title><style>{STYLE}</style></head><body><header>\
         <h1>RRFlow internal build</h1>"
    );
    for (id, title) in PANELS {
        let _ = write!(
            page,
            "<label><input type=\"checkbox\" data-panel=\"{id}\" checked> {title}</label>"
        );
    }
    let _ = write!(
        page,
        "<span class=\"muted\">source {} · page made {}</span></header><main>",
        escape(inputs.revision),
        escape(inputs.generated_at)
    );
    coverage_panel(&mut page, inputs);
    latest_panel(&mut page, inputs.runs.last());
    history::history_panel(&mut page, inputs.runs, inputs.skipped);
    history::baselines_panel(&mut page, inputs.runs, inputs.suggestion);
    let _ = writeln!(page, "</main><script>{SCRIPT}</script></body></html>");
    page
}

fn coverage_panel(page: &mut String, inputs: &Inputs<'_>) {
    let measured = &inputs.coverage.measured_at;
    let _ = write!(
        page,
        "<section class=\"panel\" id=\"coverage\"><h2>Coverage per component</h2>\
         <p class=\"muted\">Read from capability-coverage.json, measured at {} on {}. \
         The file is the record; this panel only counts it.</p>",
        escape(&measured.revision),
        escape(&measured.date)
    );
    for (summary, section) in inputs.summaries.iter().zip(&inputs.coverage.sections) {
        let against = summary
            .measured_against
            .as_deref()
            .unwrap_or("not yet chosen");
        let share = summary
            .built_share()
            .map(|share| format!("{:.0}% built", share * 100.0))
            .unwrap_or_else(|| "not yet measured".into());
        let _ = write!(
            page,
            "<h3>{} <span class=\"muted\">against {} · {} rows · {share}</span></h3>",
            escape(&summary.component),
            escape(against),
            summary.total
        );
        if summary.total > 0 {
            page.push_str("<div class=\"bar\">");
            for status in crate::coverage::STATUSES {
                let count = summary.count(status);
                if count > 0 {
                    let _ = write!(
                        page,
                        "<div class=\"{status}\" style=\"flex:{count}\" title=\"{status}: {count}\"></div>"
                    );
                }
            }
            page.push_str("</div>");
        }
        page.push_str("<table><tr><th class=\"l\">group</th>");
        for status in crate::coverage::STATUSES {
            let _ = write!(
                page,
                "<th><span class=\"chip {status}\">{status}</span></th>"
            );
        }
        page.push_str("</tr>");
        for (group, counts) in &summary.by_group {
            let _ = write!(page, "<tr><td>{}</td>", escape(group));
            for status in crate::coverage::STATUSES {
                let _ = write!(
                    page,
                    "<td>{}</td>",
                    counts.get(status).copied().unwrap_or(0)
                );
            }
            page.push_str("</tr>");
        }
        let _ = write!(
            page,
            "<tr><th class=\"l\">total</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr></table>",
            summary.count("built"),
            summary.count("partial"),
            summary.count("missing"),
            summary.count("rejected")
        );
        if !section.capabilities.is_empty() {
            page.push_str("<details><summary>every row</summary><table><tr><th class=\"l\">id</th>\
                <th class=\"l\">status</th><th class=\"l\">what it does</th><th class=\"l\">reference term</th>\
                <th class=\"l\">RRFlow form</th><th class=\"l\">closes in</th></tr>");
            for row in &section.capabilities {
                let _ = write!(
                    page,
                    "<tr><td>{}</td><td class=\"l\"><span class=\"chip {}\">{}</span></td><td class=\"wrap\">{}</td>\
                     <td class=\"wrap\">{}</td><td class=\"wrap\">{}</td><td class=\"l\">{}</td></tr>",
                    escape(&row.id),
                    escape(&row.status),
                    escape(&row.status),
                    escape(&row.capability),
                    escape(&row.reference_term),
                    escape(&row.rrflow_form),
                    escape(row.closes_in.as_deref().unwrap_or(""))
                );
            }
            page.push_str("</table></details>");
        }
    }
    page.push_str("</section>");
}

pub(crate) fn measurement_rows(page: &mut String, measurements: &[Measurement]) {
    page.push_str(
        "<table><tr><th class=\"l\">operation</th><th>calls</th><th>p50</th><th>p95</th><th>p99</th>\
         <th>max</th><th>calls/s</th><th>items/s</th></tr>",
    );
    for measurement in measurements {
        let _ = write!(
            page,
            "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{:.1}</td><td>{:.1}</td></tr>",
            escape(&measurement.name),
            measurement.count,
            micros(measurement.p50_us),
            micros(measurement.p95_us),
            micros(measurement.p99_us),
            micros(measurement.max_us),
            measurement.ops_per_s,
            measurement.items_per_s
        );
    }
    page.push_str("</table>");
}

fn latest_panel(page: &mut String, run: Option<&Run>) {
    page.push_str("<section class=\"panel\" id=\"latest\"><h2>Latest run</h2>");
    let Some(run) = run else {
        page.push_str("<p>No run saved yet. Start RRD and run <code>rrflow-lab-console measure</code>.</p></section>");
        return;
    };
    let _ = write!(
        page,
        "<p class=\"muted\">{} · {} · {} · {} cpus {} {} · run {}</p>",
        escape(&run.label),
        escape(&run.engine.implementation),
        escape(&run.engine.endpoint),
        run.machine.cpus,
        escape(&run.machine.os),
        escape(&run.machine.arch),
        escape(&run.id)
    );
    measurement_rows(page, &run.measurements);
    page.push_str("<table><tr><th class=\"l\">machine reading</th><th>value</th></tr>");
    if let Some(memory) = &run.memory_after {
        let _ = write!(
            page,
            "<tr><td>RRD resident memory after the run</td><td>{}</td></tr>\
             <tr><td>RRD peak resident memory</td><td>{}</td></tr>",
            bytes(memory.resident_bytes),
            bytes(memory.peak_resident_bytes)
        );
    }
    if let Some(storage) = run.storage_bytes {
        let _ = write!(
            page,
            "<tr><td>project .rrflow on disk</td><td>{}</td></tr>",
            bytes(storage)
        );
    }
    page.push_str("</table>");
    for note in &run.notes {
        let _ = write!(page, "<p class=\"muted\">{}</p>", escape(note));
    }
    page.push_str("</section>");
}

#[cfg(test)]
mod tests;
