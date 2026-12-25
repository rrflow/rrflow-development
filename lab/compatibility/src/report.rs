//! Judging what a server answered against the oracle, and the support report.

use crate::observation::Observation;
use crate::profile::{Case, CellKind, Profile};
use crate::session::{run_case, CaseRun};
use crate::target::Target;
use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Pass,
    Fail,
    /// The target has no listener that speaks the protocol.
    Unimplemented,
    /// The harness or the reference lacks what the case needs.
    NotRun,
    /// The reference's answer has not been recorded.
    NotRecorded,
}

impl Status {
    pub const ALL: [Self; 5] = [
        Self::Pass,
        Self::Fail,
        Self::Unimplemented,
        Self::NotRun,
        Self::NotRecorded,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Fail => "fail",
            Self::Unimplemented => "unimplemented",
            Self::NotRun => "not run",
            Self::NotRecorded => "not recorded",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CaseResult {
    pub id: String,
    pub area: String,
    pub cell: String,
    pub kind: CellKind,
    pub status: Status,
    pub detail: String,
}

/// The reference's recorded answers for one area.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Expected {
    /// The image whose server gave these answers.
    pub reference: String,
    pub reports: String,
    pub cases: BTreeMap<String, Vec<Observation>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub profile: String,
    pub target: String,
    pub reference: String,
    pub totals: BTreeMap<String, usize>,
    pub cases: Vec<CaseResult>,
}

impl Report {
    /// A profile is supported only when every case passed.
    pub fn qualifies(&self) -> bool {
        !self.cases.is_empty() && self.cases.iter().all(|case| case.status == Status::Pass)
    }

    pub fn markdown(&self) -> String {
        let mut text = format!(
            "# Support report: {}\n\nTarget: `{}`. Reference: `{}`.\n\n| Status | Cases |\n|---|---|\n",
            self.profile, self.target, self.reference
        );
        for status in Status::ALL {
            let count = self.totals.get(status.label()).copied().unwrap_or(0);
            text.push_str(&format!("| {} | {count} |\n", status.label()));
        }
        text.push_str(&format!("| all | {} |\n\n", self.cases.len()));
        text.push_str(if self.qualifies() {
            "Every case passed.\n"
        } else {
            "The target does not qualify: a case that did not pass blocks it.\n"
        });
        text.push_str(
            "\n| Case | Area | Cell | Kind | Status | Detail |\n|---|---|---|---|---|---|\n",
        );
        for case in &self.cases {
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} |\n",
                case.id,
                case.area,
                case.cell,
                if case.kind == CellKind::Required {
                    "required"
                } else {
                    "denied"
                },
                case.status.label(),
                case.detail.replace('|', "\\|").replace('\n', " ")
            ));
        }
        text
    }
}

fn expected_path(profile: &Profile, area: &str) -> std::path::PathBuf {
    profile.root.join("expected").join(format!("{area}.json"))
}

pub fn read_expected(profile: &Profile, area: &str) -> Result<Expected> {
    let path = expected_path(profile, area);
    if !path.exists() {
        return Ok(Expected::default());
    }
    let file = |reason: String| Error::File {
        path: path.clone(),
        reason,
    };
    let text = std::fs::read_to_string(&path).map_err(|error| file(error.to_string()))?;
    serde_json::from_str(&text).map_err(|error| file(error.to_string()))
}

/// Judges one case's observations. `expected` is the reference's answer.
pub fn judge(
    case: &Case,
    expected: Option<&[Observation]>,
    observed: &[Observation],
) -> (Status, String) {
    if observed.len() != case.steps.len() {
        return (
            Status::Fail,
            format!("{} of {} steps ran", observed.len(), case.steps.len()),
        );
    }
    for (index, (step, seen)) in case.steps.iter().zip(observed).enumerate() {
        let at = format!("step {}", index + 1);
        if step.denied {
            let wanted = case.profile_sqlstate.as_deref().unwrap_or_default();
            let got = seen.error.as_ref().map(|error| error.sqlstate.as_str());
            if got != Some(wanted) {
                return (
                    Status::Fail,
                    format!(
                        "{at}: the profile refuses this with {wanted}; the server answered {}",
                        got.unwrap_or("with success")
                    ),
                );
            }
            continue;
        }
        if let Some(rows) = &step.profile_rows {
            let got = seen.results.last().map(|result| &result.rows);
            if seen.error.is_some() || got != Some(rows) {
                return (
                    Status::Fail,
                    format!("{at}: the profile's own rows were not returned"),
                );
            }
            continue;
        }
        let Some(expected) = expected else {
            return (
                Status::NotRecorded,
                "the reference's answer is not recorded".to_owned(),
            );
        };
        match expected.get(index) {
            Some(reference) if reference == seen => {}
            Some(reference) => {
                return (
                    Status::Fail,
                    format!(
                        "{at}: reference {}; server {}",
                        serde_json::to_string(reference).unwrap_or_default(),
                        serde_json::to_string(seen).unwrap_or_default()
                    ),
                );
            }
            None => return (Status::NotRecorded, format!("{at} has no recorded answer")),
        }
    }
    (Status::Pass, String::new())
}

/// Runs every case of the profile against the reference and writes its answers.
pub fn record(profile: &Profile, target: &Target, only: Option<&str>) -> Result<usize> {
    let mut admin = crate::session::maintenance(target).map_err(|error| {
        Error::Reference(format!(
            "{}:{} did not answer: {error}",
            target.host, target.port
        ))
    })?;
    let reports: String = admin
        .query_one("SHOW server_version", &[])
        .and_then(|row| row.try_get(0))
        .map_err(|error| Error::Reference(error.to_string()))?;
    if reports != profile.lock.reference.reports {
        return Err(Error::Reference(format!(
            "the server reports {reports:?}; the lock names {:?}",
            profile.lock.reference.reports
        )));
    }
    drop(admin);
    let mut recorded = 0;
    for area in &profile.areas {
        let mut expected = read_expected(profile, &area.id)?;
        expected.reference = profile.lock.reference.image.clone();
        expected.reports = reports.clone();
        let cases = &profile.cases[&area.id];
        if only.is_none() {
            expected.cases.retain(|id, _| {
                cases
                    .iter()
                    .any(|case| case.id == *id && case.needs.is_empty())
            });
        }
        for case in cases {
            if !case.needs.is_empty() || only.is_some_and(|prefix| !case.id.starts_with(prefix)) {
                continue;
            }
            match run_case(target, case)? {
                CaseRun::Ran(observations) => {
                    // Only a step that opens a connection may fail below SQL on
                    // the reference; anywhere else it is the case that is wrong.
                    for (index, (step, seen)) in case.steps.iter().zip(&observations).enumerate() {
                        let below_sql = seen.error.as_ref().is_some_and(|error| {
                            error.sqlstate == crate::session::CONNECTION_FAILED
                        });
                        if below_sql && step.kind != crate::profile::StepKind::Connect {
                            return Err(Error::Reference(format!(
                                "case {} step {} failed below SQL on the reference: {}",
                                case.id,
                                index + 1,
                                seen.error
                                    .as_ref()
                                    .map(|error| error.message.as_str())
                                    .unwrap_or_default()
                            )));
                        }
                    }
                    expected.cases.insert(case.id.clone(), observations);
                    recorded += 1;
                }
                CaseRun::NoListener(reason) => return Err(Error::Reference(reason)),
                CaseRun::SetupFailed(reason) => {
                    return Err(Error::Reference(format!(
                        "case {} setup failed on the reference: {reason}",
                        case.id
                    )));
                }
            }
        }
        let path = expected_path(profile, &area.id);
        let file = |reason: String| Error::File {
            path: path.clone(),
            reason,
        };
        std::fs::create_dir_all(path.parent().expect("the expected folder"))
            .map_err(|error| file(error.to_string()))?;
        let text =
            serde_json::to_string_pretty(&expected).map_err(|error| file(error.to_string()))?;
        std::fs::write(&path, format!("{text}\n")).map_err(|error| file(error.to_string()))?;
    }
    Ok(recorded)
}

/// Runs every case against a target and judges it.
pub fn run(profile: &Profile, target: &Target) -> Result<Report> {
    let mut results = Vec::with_capacity(profile.case_count());
    // Once one case finds no listener, no later case can find one.
    let mut no_listener: Option<String> = None;
    for area in &profile.areas {
        let expected = read_expected(profile, &area.id)?;
        let kinds: BTreeMap<&str, CellKind> = area
            .cells
            .iter()
            .map(|cell| (cell.id.as_str(), cell.kind))
            .collect();
        for case in &profile.cases[&area.id] {
            let (status, detail) = if !case.needs.is_empty() {
                (Status::NotRun, format!("needs {}", case.needs.join(", ")))
            } else if let Some(reason) = &no_listener {
                (Status::Unimplemented, reason.clone())
            } else {
                match run_case(target, case)? {
                    CaseRun::Ran(observed) => judge(
                        case,
                        expected.cases.get(&case.id).map(Vec::as_slice),
                        &observed,
                    ),
                    CaseRun::SetupFailed(reason) => (Status::Fail, format!("setup: {reason}")),
                    CaseRun::NoListener(reason) => {
                        let reason = format!(
                            "no PostgreSQL listener at {}:{}: {reason}",
                            target.host, target.port
                        );
                        no_listener = Some(reason.clone());
                        (Status::Unimplemented, reason)
                    }
                }
            };
            results.push(CaseResult {
                id: case.id.clone(),
                area: area.id.clone(),
                cell: case.cell.clone(),
                kind: kinds[case.cell.as_str()],
                status,
                detail,
            });
        }
    }
    for limit in &profile.allowlists.limits {
        for id in [&limit.below, &limit.at, &limit.over] {
            results.push(CaseResult {
                id: id.clone(),
                area: "limits".to_owned(),
                cell: limit.id.clone(),
                kind: CellKind::Required,
                status: Status::NotRun,
                detail: "needs the listener's limits; the case's statements are written with the listener".to_owned(),
            });
        }
    }
    let mut totals = BTreeMap::new();
    for result in &results {
        *totals.entry(result.status.label().to_owned()).or_insert(0) += 1;
    }
    Ok(Report {
        profile: profile.id.clone(),
        target: target.name.clone(),
        reference: profile.lock.reference.image.clone(),
        totals,
        cases: results,
    })
}

pub fn write(report: &Report, out: &Path) -> Result<()> {
    let file = |path: &Path, reason: String| Error::File {
        path: path.to_owned(),
        reason,
    };
    std::fs::create_dir_all(out).map_err(|error| file(out, error.to_string()))?;
    let json = out.join("report.json");
    let text =
        serde_json::to_string_pretty(report).map_err(|error| file(&json, error.to_string()))?;
    std::fs::write(&json, format!("{text}\n")).map_err(|error| file(&json, error.to_string()))?;
    let markdown = out.join("report.md");
    std::fs::write(&markdown, report.markdown()).map_err(|error| file(&markdown, error.to_string()))
}
