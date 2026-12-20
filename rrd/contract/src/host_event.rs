//! What an AI client's host tells the engine about one of its sessions.
//!
//! A host hook is a one-call stub (ADR-0004). Each call carries one event of a
//! session: it began, a prompt was submitted, a tool ran, a turn ended, a
//! compaction is coming, it ended. The engine decides what is recorded from
//! the operator's settings, never from the caller.

use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const HOST_EVENT_VERSION: u16 = 1;
/// The longest prompt or assistant message one event may carry.
pub const MAX_HOST_EVENT_TEXT_BYTES: usize = 262_144;
const MAX_HOST_EVENT_LABEL_BYTES: usize = 128;
/// The most context one prompt of a host session may be given.
pub const MAX_HOST_SESSION_CONTEXT_BYTES: u64 = 65_536;
/// What the engine adds to a prompt when the operator states no preference.
pub const DEFAULT_HOST_SESSION_CONTEXT_BYTES: u64 = 4_096;

/// How the host says a session began.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HostSessionSource {
    Startup,
    Resume,
    Clear,
    Compact,
    Fork,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HostToolOutcome {
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HostCompactionTrigger {
    Manual,
    Auto,
}

/// One thing that happened in a host session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "event", rename_all = "snake_case", deny_unknown_fields)]
pub enum HostEvent {
    SessionStarted {
        source: HostSessionSource,
    },
    PromptSubmitted {
        prompt: String,
    },
    ToolUsed {
        tool: String,
        outcome: HostToolOutcome,
    },
    TurnEnded {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        last_message: Option<String>,
    },
    CompactionRequested {
        trigger: HostCompactionTrigger,
    },
    SessionEnded {
        reason: String,
    },
}

impl HostEvent {
    /// The name the engine records the event under.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::SessionStarted { .. } => "session_started",
            Self::PromptSubmitted { .. } => "prompt_submitted",
            Self::ToolUsed { .. } => "tool_used",
            Self::TurnEnded { .. } => "turn_ended",
            Self::CompactionRequested { .. } => "compaction_requested",
            Self::SessionEnded { .. } => "session_ended",
        }
    }

    /// The text of the event that is content: a prompt or a reply.
    pub fn content(&self) -> Option<&str> {
        match self {
            Self::PromptSubmitted { prompt } => Some(prompt),
            Self::TurnEnded { last_message } => last_message.as_deref(),
            _ => None,
        }
    }

    fn validate(&self) -> Result<()> {
        let label = |value: &str, what: &str| {
            if value.is_empty()
                || value.len() > MAX_HOST_EVENT_LABEL_BYTES
                || value.bytes().any(|byte| byte.is_ascii_control())
            {
                return invalid(format!(
                    "host event {what} must be 1..={MAX_HOST_EVENT_LABEL_BYTES} plain bytes"
                ));
            }
            Ok(())
        };
        match self {
            Self::ToolUsed { tool, .. } => label(tool, "tool")?,
            Self::SessionEnded { reason } => label(reason, "reason")?,
            Self::PromptSubmitted { prompt } if prompt.trim().is_empty() => {
                return invalid("a submitted prompt has text");
            }
            _ => {}
        }
        if self
            .content()
            .is_some_and(|text| text.len() > MAX_HOST_EVENT_TEXT_BYTES || text.contains('\0'))
        {
            return invalid(format!(
                "host event text must be at most {MAX_HOST_EVENT_TEXT_BYTES} bytes without NUL"
            ));
        }
        Ok(())
    }
}

/// One event of one session of one host, submitted by its hook stub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SubmitHostEvent {
    pub contract_version: u16,
    pub scope: String,
    /// The host product, such as `claude-code`.
    pub host: CanonicalId,
    /// The session's identity as the host states it.
    pub host_session: CorrelationId,
    pub event: HostEvent,
}

impl SubmitHostEvent {
    pub fn validate(&self) -> Result<()> {
        if self.contract_version != HOST_EVENT_VERSION {
            return invalid("unsupported host event version");
        }
        if self.scope.is_empty() || self.scope.len() > 256 || self.scope.as_bytes().contains(&0) {
            return invalid("host event scope must be 1..=256 bytes without NUL");
        }
        self.event.validate()
    }
}

/// How much of a session the operator's setting lets the engine keep.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum HostSessionRecording {
    /// Nothing is written.
    Off,
    /// That the event happened: its kind, time, and the size and digest of any text.
    Metadata,
    /// The above and the text itself.
    Content,
}

impl HostSessionRecording {
    /// The setting's stored value.
    pub const fn level(self) -> u64 {
        self as u64
    }

    pub const fn from_level(level: u64) -> Self {
        match level {
            0 => Self::Off,
            1 => Self::Metadata,
            _ => Self::Content,
        }
    }
}

/// What the engine did with the event, and what applies to the session now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HostEventAnswer {
    /// The setting the event was handled under.
    pub recording: HostSessionRecording,
    /// The session's record, when anything was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<DataReference>,
    /// The event's record, when anything was recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_event: Option<DataReference>,
    /// The prompt flight a submitted prompt became, when its text was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub flight_id: Option<CanonicalId>,
    /// How many bytes of context the operator lets the engine add to a prompt.
    pub context_bytes_allowed: u64,
    /// Context to add to the session now. Never more than `context_bytes_allowed`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_context: Option<String>,
    pub idempotent_replay: bool,
}

impl HostEventAnswer {
    pub fn validate(&self) -> Result<()> {
        if self.recording == HostSessionRecording::Off
            && (self.session.is_some() || self.recorded_event.is_some() || self.flight_id.is_some())
        {
            return invalid("a host event handled with recording off names nothing recorded");
        }
        if self.session.is_some() != self.recorded_event.is_some() {
            return invalid("a recorded host event names its session and its record together");
        }
        if self
            .additional_context
            .as_ref()
            .is_some_and(|context| context.len() as u64 > self.context_bytes_allowed)
        {
            return invalid("additional context exceeds what the operator allows");
        }
        Ok(())
    }
}
