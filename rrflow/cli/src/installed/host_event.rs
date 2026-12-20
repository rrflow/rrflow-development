//! `rrflow host-event`: what a host's hook stub runs.
//!
//! A stateless translator (Gate I, I-04). It reads the event the host wrote to
//! standard input, says it to the engine serving this project in the engine's
//! own terms, and prints what the host should do with the answer. It decides
//! nothing: what is kept and what is added is the engine's, by the operator's
//! settings.

use super::*;
use rrd_contract::{
    HostCompactionTrigger, HostEvent, HostSessionSource, HostToolOutcome, SubmitHostEvent,
    HOST_EVENT_VERSION,
};
use std::io::Read;

/// The most a host may write for one event.
const MAX_INPUT_BYTES: u64 = 4 * 1024 * 1024;

fn text<'a>(input: &'a serde_json::Value, field: &str) -> Option<&'a str> {
    input.get(field).and_then(serde_json::Value::as_str)
}

/// Claude Code's hook input as an engine event. An event the engine has no
/// name for is `None`: it is not reported.
fn claude_event(input: &serde_json::Value) -> Result<Option<HostEvent>, BoxError> {
    let event = match text(input, "hook_event_name") {
        Some("SessionStart") => HostEvent::SessionStarted {
            source: match text(input, "source") {
                Some("resume") => HostSessionSource::Resume,
                Some("clear") => HostSessionSource::Clear,
                Some("compact") => HostSessionSource::Compact,
                Some("fork") => HostSessionSource::Fork,
                _ => HostSessionSource::Startup,
            },
        },
        Some("UserPromptSubmit") => HostEvent::PromptSubmitted {
            prompt: text(input, "prompt")
                .ok_or("the host's prompt event carries no prompt")?
                .to_owned(),
        },
        Some(name @ ("PostToolUse" | "PostToolUseFailure")) => HostEvent::ToolUsed {
            tool: text(input, "tool_name")
                .ok_or("the host's tool event names no tool")?
                .chars()
                .take(128)
                .collect(),
            outcome: if name == "PostToolUse" {
                HostToolOutcome::Succeeded
            } else {
                HostToolOutcome::Failed
            },
        },
        Some("Stop") => HostEvent::TurnEnded {
            last_message: text(input, "last_assistant_message").map(str::to_owned),
        },
        Some("PreCompact") => HostEvent::CompactionRequested {
            trigger: match text(input, "trigger") {
                Some("manual") => HostCompactionTrigger::Manual,
                _ => HostCompactionTrigger::Auto,
            },
        },
        Some("SessionEnd") => HostEvent::SessionEnded {
            reason: text(input, "reason")
                .unwrap_or("other")
                .chars()
                .take(128)
                .collect(),
        },
        _ => return Ok(None),
    };
    Ok(Some(event))
}

pub(super) fn host_event(
    project: &Path,
    host: &str,
    address: Option<std::net::SocketAddr>,
    served_as: Option<&str>,
) -> Result<Execution, BoxError> {
    if host != "claude-code" {
        return Err(
            format!("no translator for host {host:?}; the one built is claude-code").into(),
        );
    }
    let mut bytes = Vec::new();
    std::io::stdin()
        .take(MAX_INPUT_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err("the host's event is larger than this command accepts".into());
    }
    let input: serde_json::Value = serde_json::from_slice(&bytes)?;
    let host_session = text(&input, "session_id").ok_or("the host's event names no session")?;
    let name = text(&input, "hook_event_name")
        .unwrap_or_default()
        .to_owned();
    let Some(event) = claude_event(&input)? else {
        return Ok(Execution {
            text: String::new(),
            success: true,
        });
    };

    let now = wall_clock_millis()?;
    let invocation = format!(
        "{now}-{}-{}",
        std::process::id(),
        &digest::sha256_hex(&bytes)[..16]
    );
    let locator = RrdEngine::read_project_locator(project)?;
    let record = RrdEngine::read_serving_record(project)?;
    let address = match address {
        Some(address) => address,
        None => record
            .as_ref()
            .ok_or("no served endpoint is recorded for this project; start it with `rrflow serve`")?
            .address()?,
    };
    let served_as = served_as.map(str::to_owned).or_else(|| {
        record
            .as_ref()
            .filter(|record| record.address().ok() == Some(address))
            .and_then(|record| record.served_as.clone())
    });
    let scope = format!("instance:{}", locator.identity.instance_id);
    let credential = RrdEngine::read_installed_api_key(project)?;
    let client = RrdClient::connect_local(
        address,
        locator.identity.instance_id,
        // A host waits up to 30 seconds for a prompt's hook. One attempt inside
        // that, not the default five seconds tried twice: an engine that is
        // busy indexing answers late, and a second attempt would meet the first.
        ClientConfig {
            request_timeout: Duration::from_secs(25),
            max_attempts: 1,
            ..ClientConfig::default()
        },
    )?;
    let client = match &served_as {
        Some(name) => client.for_project(rrd_contract::ServedProjectName::parse(name)?),
        None => client,
    };
    let options = |step: &str| {
        RequestOptions::mutation(
            &format!("host-{step}-request-{invocation}"),
            &format!("host-{step}-operation-{invocation}"),
            &format!("host-{step}-idempotency-{invocation}"),
        )
    };
    let answer = runtime()?.block_on(async {
        let session = client
            .create_session(
                credential.principal_id.clone(),
                credential.credential(),
                CreateSession {
                    limits: SessionLimits {
                        idle_timeout_ms: 30_000,
                        absolute_timeout_ms: 60_000,
                        max_open_transactions: 1,
                    },
                },
                options("session")?,
            )
            .await?;
        let answer = client
            .submit_host_event(
                &session,
                SubmitHostEvent {
                    contract_version: HOST_EVENT_VERSION,
                    scope,
                    host: rrd_contract::CanonicalId::new(host)
                        .map_err(|error| rrd_client::Error::Contract(error.to_string()))?,
                    host_session: rrd_contract::CorrelationId::new(host_session)
                        .map_err(|error| rrd_client::Error::Contract(error.to_string()))?,
                    event,
                },
                options("event")?,
            )
            .await;
        let closed = client
            .close_session(&session, CloseSession {}, options("close")?)
            .await;
        let answer = answer?;
        closed?;
        Ok::<_, rrd_client::Error>(answer)
    })?;

    // What the host does with the answer, in the host's own words. Only the
    // events the host lets add context say anything.
    let text = match (&answer.additional_context, name.as_str()) {
        (Some(context), "UserPromptSubmit" | "SessionStart") => {
            serde_json::to_string(&serde_json::json!({
                "hookSpecificOutput": {
                    "hookEventName": name,
                    "additionalContext": context,
                }
            }))?
        }
        _ => String::new(),
    };
    Ok(Execution {
        text,
        success: true,
    })
}
