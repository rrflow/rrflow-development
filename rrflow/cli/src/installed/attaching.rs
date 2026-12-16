//! `rrflow attach`: propose that a serving process take one more project,
//! and approve, reject or show that proposal.
//!
//! Proposing changes nothing, so a person or an AI may do it. Approving is
//! the operator's step: it names the proposal's digest, asks the serving
//! process, and waits for the project's own serving record.

use super::*;
use rrd_engine::{ProposedAttachment, ServingAttachState};

#[derive(Debug, Serialize)]
struct ProposalReport {
    status: &'static str,
    project_root: String,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    proposed: Option<ProposedAttachment>,
}

#[derive(Debug, Serialize)]
struct AttachReport {
    status: &'static str,
    project_root: String,
    instance_id: String,
    proposal_sha256: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    served_as: Option<String>,
    /// The serving process that was asked.
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    process_id: Option<u32>,
    /// Why the serving process did not attach the project.
    #[serde(skip_serializing_if = "Option::is_none")]
    reason: Option<String>,
    /// From the approval to the serving process's answer, as this command saw it.
    waited_ms: u64,
    wait_limit_ms: u64,
    poll_interval_ms: u64,
}

fn root(project: &Path) -> Result<String, BoxError> {
    Ok(std::fs::canonicalize(project)?.display().to_string())
}

fn proposal_lines(proposed: &ProposedAttachment) -> String {
    let proposal = &proposed.proposal;
    format!(
        "serve as: {}\nin the process serving: {}\nproposed by: {}\nproposal: {}",
        proposal.served_as,
        proposal.target_project_root,
        proposal.proposed_by,
        proposed.proposal_sha256
    )
}

pub(super) fn attach(
    action: &AttachAction,
    json: bool,
    registry: RegistryOptions<'_>,
) -> Result<Execution, BoxError> {
    match action {
        AttachAction::Propose {
            project,
            to,
            served_as,
            proposed_by,
        } => {
            let name = namespaces::parse_name(served_as)?;
            let proposed = RrdEngine::propose_serving_attach(
                project,
                to,
                &name,
                proposed_by,
                wall_clock_millis()?,
            )?;
            let human = format!(
                "RRFlow attachment proposed; nothing is attached until the operator approves it\n{}\napprove with: rrflow attach approve --project {} --expect {}",
                proposal_lines(&proposed),
                project.display(),
                proposed.proposal_sha256
            );
            let report = ProposalReport {
                status: "proposed",
                project_root: root(project)?,
                proposed: Some(proposed),
            };
            Ok(Execution {
                text: render(&report, json, human)?,
                success: true,
            })
        }
        AttachAction::Status { project } => {
            let proposed = RrdEngine::read_attach_proposal(project)?;
            let human = match &proposed {
                Some(proposed) => format!(
                    "RRFlow attachment waiting for approval\n{}",
                    proposal_lines(proposed)
                ),
                None => "no RRFlow attachment is proposed for this project".into(),
            };
            let report = ProposalReport {
                status: if proposed.is_some() {
                    "proposed"
                } else {
                    "none"
                },
                project_root: root(project)?,
                proposed,
            };
            Ok(Execution {
                text: render(&report, json, human)?,
                success: true,
            })
        }
        AttachAction::Reject { project, expect } => {
            let removed = RrdEngine::reject_attach_proposal(project, expect)?;
            let report = ProposalReport {
                status: if removed { "rejected" } else { "none" },
                project_root: root(project)?,
                proposed: None,
            };
            let human = if removed {
                "RRFlow attachment proposal rejected and removed".to_owned()
            } else {
                "no RRFlow attachment proposal with that digest is waiting".to_owned()
            };
            Ok(Execution {
                text: render(&report, json, human)?,
                success: removed,
            })
        }
        AttachAction::Approve {
            project,
            expect,
            wait_ms,
            poll_interval_ms,
        } => approve(
            project,
            expect,
            Duration::from_millis(*wait_ms),
            Duration::from_millis(*poll_interval_ms),
            json,
            registry,
        ),
    }
}

fn approve(
    project: &Path,
    expect: &str,
    wait_limit: Duration,
    poll_interval: Duration,
    json: bool,
    registry: RegistryOptions<'_>,
) -> Result<Execution, BoxError> {
    let locator = RrdEngine::read_project_locator(project)?;
    let mut report = AttachReport {
        status: "not_serving",
        project_root: root(project)?,
        instance_id: locator.identity.instance_id.to_string(),
        proposal_sha256: expect.to_owned(),
        served_as: None,
        url: None,
        process_id: None,
        reason: None,
        waited_ms: 0,
        wait_limit_ms: wait_limit.as_millis() as u64,
        poll_interval_ms: poll_interval.as_millis() as u64,
    };
    // The approval is the operator's, so it is also what keeps the project in
    // the namespace proposed for it, which has to exist.
    if let Some(proposed) = RrdEngine::read_attach_proposal(project)?
        .filter(|proposed| proposed.proposal_sha256 == expect)
    {
        let name = namespaces::parse_name(&proposed.proposal.served_as.to_string())?;
        if let Err(error) = resolve_registry(registry)?.place_project(project, &name) {
            let reason = error.to_string();
            let human = format!("RRFlow did not attach this project: {reason}");
            report.status = "refused";
            report.reason = Some(reason);
            return Ok(Execution {
                text: render(&report, json, human)?,
                success: false,
            });
        }
    }
    // Timed from the approval, so the figure is what the operator waits.
    let started = Instant::now();
    if let Some(request) = RrdEngine::approve_serving_attach(project, expect)? {
        report.url = Some(request.record().url.clone());
        report.process_id = Some(request.record().process_id);
        report.status = match request.wait(wait_limit, poll_interval)? {
            ServingAttachState::Attached(record) => {
                report.served_as = record.served_as;
                "attached"
            }
            ServingAttachState::Refused(reason) => {
                report.reason = Some(reason);
                "refused"
            }
            ServingAttachState::Pending => "timed_out",
        };
    }
    report.waited_ms = started.elapsed().as_millis() as u64;
    tracing::info!(
        target: "rrflow::installed",
        operation = "attach.approve",
        instance_id = %report.instance_id,
        status = report.status,
        elapsed_ms = report.waited_ms,
        "installed lifecycle operation completed"
    );
    let asked = format!(
        "{} (process {})",
        report.url.as_deref().unwrap_or("an unrecorded endpoint"),
        report
            .process_id
            .map_or_else(|| "unknown".into(), |process| process.to_string())
    );
    let human = match report.status {
        "attached" => format!(
            "RRFlow attached this project to {asked}\nserved as: {}\ninstance: {}\nwaited: {} ms",
            report.served_as.as_deref().unwrap_or("no name"),
            report.instance_id,
            report.waited_ms
        ),
        "refused" => format!(
            "RRFlow at {asked} did not attach this project: {}\ninstance: {}",
            report.reason.as_deref().unwrap_or("no reason given"),
            report.instance_id
        ),
        "not_serving" => format!(
            "the project this proposal names as its target is not being served, so there is no process to attach to\ninstance: {}",
            report.instance_id
        ),
        _ => format!(
            "RRFlow at {asked} did not answer within {} ms. The approval stays in place: a serving process that finds it still acts on it\ninstance: {}",
            report.wait_limit_ms, report.instance_id
        ),
    };
    Ok(Execution {
        text: render(&report, json, human)?,
        success: report.status == "attached",
    })
}
