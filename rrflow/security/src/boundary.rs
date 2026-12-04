//! The wall between projects: blocked unless granted.
//!
//! Every operation that reaches from one project into another is a
//! [`BoundaryRequest`]. A [`BoundaryProfile`] decides it. With no rule the
//! answer is blocked, and a block is never an untyped refusal: it is a
//! [`BoundaryInterrupt`] that says who asked, for what, and which grants would
//! let it through, so that a client can stop and ask a person.
//!
//! What the person answers becomes a [`BoundaryRule`]. A rule allows or
//! blocks, at one of five reaches ([`BoundaryScope`]): this run only, one
//! directed edge between two projects, one exact command, a command pattern in
//! one project, or everywhere. Every rule can be revoked, and a revoked rule
//! stays in the profile as history. The rules a person has made are their
//! profile: the record of where their boundaries are.
//!
//! A block always wins over an allow. An operation inside one project is not
//! a crossing and is not decided here; the principal's grants decide it
//! (`authorization.rs`).
//!
//! This module decides and holds no storage. Nothing calls it yet.

use crate::{Error, Result};
use rrflow_db::StoreAddress;
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// The most rules one profile holds, live and revoked together.
pub const MAX_BOUNDARY_RULES: usize = 4_096;
/// The longest command name or pattern, in bytes.
pub const MAX_BOUNDARY_COMMAND_BYTES: usize = 128;
/// The longest run name, rule name or deciding principal, in bytes.
pub const MAX_BOUNDARY_NAME_BYTES: usize = 128;
/// The longest context a request carries into its interrupt, in bytes.
pub const MAX_BOUNDARY_CONTEXT_BYTES: usize = 1_024;

/// What a crossing does to the project it reaches into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryAccess {
    Read,
    Write,
}

/// One operation reaching from one project into another.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryRequest {
    /// The project the caller works in.
    pub from: StoreAddress,
    /// The project the operation reaches into.
    pub to: StoreAddress,
    /// The operation, by its name in the catalogue.
    pub command: String,
    pub access: BoundaryAccess,
    /// The run this request belongs to. An allow-once rule holds for one run.
    pub run: String,
    /// What the caller was doing, in its own words, for the person who is asked.
    pub context: String,
}

impl BoundaryRequest {
    pub fn validate(&self) -> Result<()> {
        check_command(&self.command)?;
        check_name("run", &self.run)?;
        if self.context.len() > MAX_BOUNDARY_CONTEXT_BYTES {
            return Err(Error::Invalid("boundary context is too long".into()));
        }
        Ok(())
    }
}

/// How far a per-project rule reaches along the edge between two projects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EdgeDirection {
    /// The first project may read the second.
    OneDirectionalRead,
    /// Each may read the other.
    BiDirectional,
    /// Each may read and write the other.
    BiDirectionalReadWrite,
}

/// A command name, or every command that begins with a prefix (`vector-*`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct CommandPattern(String);

impl CommandPattern {
    pub fn new(pattern: impl Into<String>) -> Result<Self> {
        let pattern = pattern.into();
        let name = pattern.strip_suffix('*').unwrap_or(&pattern);
        if pattern == "*" {
            return Ok(Self(pattern));
        }
        check_command(name)?;
        Ok(Self(pattern))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn matches(&self, command: &str) -> bool {
        match self.0.strip_suffix('*') {
            Some(prefix) => command.starts_with(prefix),
            None => self.0 == command,
        }
    }
}

impl TryFrom<String> for CommandPattern {
    type Error = Error;

    fn try_from(pattern: String) -> Result<Self> {
        Self::new(pattern)
    }
}

impl From<CommandPattern> for String {
    fn from(pattern: CommandPattern) -> Self {
        pattern.0
    }
}

/// How far one rule reaches.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "scope", rename_all = "snake_case", deny_unknown_fields)]
pub enum BoundaryScope {
    /// One command across one edge, for one run. It is never written down.
    Once {
        from: StoreAddress,
        to: StoreAddress,
        command: String,
        run: String,
    },
    /// The edge between two projects, in one or both directions.
    Project {
        from: StoreAddress,
        to: StoreAddress,
        direction: EdgeDirection,
    },
    /// One exact command across one directed edge, whatever it reads or writes.
    Command {
        from: StoreAddress,
        to: StoreAddress,
        command: String,
    },
    /// Commands matching a pattern, reaching into one project from any other.
    ProjectPattern {
        project: StoreAddress,
        pattern: CommandPattern,
    },
    /// Commands matching a pattern, between any two projects.
    Global { pattern: CommandPattern },
}

impl BoundaryScope {
    fn validate(&self) -> Result<()> {
        match self {
            Self::Once {
                from,
                to,
                command,
                run,
            } => {
                check_edge(from, to)?;
                check_command(command)?;
                check_name("run", run)
            }
            Self::Project { from, to, .. } => check_edge(from, to),
            Self::Command { from, to, command } => {
                check_edge(from, to)?;
                check_command(command)
            }
            Self::ProjectPattern { .. } | Self::Global { .. } => Ok(()),
        }
    }

    fn covers(&self, request: &BoundaryRequest) -> bool {
        match self {
            Self::Once {
                from,
                to,
                command,
                run,
            } => {
                *from == request.from
                    && *to == request.to
                    && *command == request.command
                    && *run == request.run
            }
            Self::Project {
                from,
                to,
                direction,
            } => {
                let forward = *from == request.from && *to == request.to;
                let backward = *from == request.to && *to == request.from;
                match (direction, request.access) {
                    (EdgeDirection::OneDirectionalRead, BoundaryAccess::Read) => forward,
                    (EdgeDirection::BiDirectional, BoundaryAccess::Read) => forward || backward,
                    (EdgeDirection::BiDirectionalReadWrite, _) => forward || backward,
                    (_, BoundaryAccess::Write) => false,
                }
            }
            Self::Command { from, to, command } => {
                *from == request.from && *to == request.to && *command == request.command
            }
            Self::ProjectPattern { project, pattern } => {
                *project == request.to && pattern.matches(&request.command)
            }
            Self::Global { pattern } => pattern.matches(&request.command),
        }
    }

    /// Whether the rule lasts beyond the run it was made in.
    pub fn is_persisted(&self) -> bool {
        !matches!(self, Self::Once { .. })
    }
}

/// Whether a rule lets a crossing through or stops it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryEffect {
    Allow,
    Block,
}

/// One decision a person made, kept.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryRule {
    pub id: String,
    pub effect: BoundaryEffect,
    pub scope: BoundaryScope,
    /// The principal who decided.
    pub decided_by: String,
    pub decided_at: u64,
    /// When the rule was taken back. A revoked rule decides nothing and is
    /// kept as history.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<u64>,
}

impl BoundaryRule {
    pub fn is_live(&self) -> bool {
        self.revoked_at.is_none()
    }
}

/// A crossing that was stopped, as a value a client can show and answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "interrupt", rename_all = "snake_case", deny_unknown_fields)]
pub enum BoundaryInterrupt {
    TraversalBlocked {
        from: StoreAddress,
        to: StoreAddress,
        attempted_op: String,
        access: BoundaryAccess,
        context: String,
        /// The rule that stopped it. `None` means no rule allowed it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        blocked_by: Option<String>,
        /// Each allow that would let this request through, narrowest first.
        /// Empty when a block stopped it: that block is revoked first.
        would_allow: Vec<BoundaryScope>,
    },
}

/// What the wall answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoundaryDecision {
    /// The request stays inside one project; the principal's grants decide it.
    SameProject,
    /// A live rule allows it.
    Allowed { rule: String },
    /// Stopped. The caller pauses and a person decides.
    Interrupted(BoundaryInterrupt),
}

impl BoundaryDecision {
    pub fn is_allowed(&self) -> bool {
        !matches!(self, Self::Interrupted(_))
    }
}

/// Every rule a person has made about crossings, live and revoked.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoundaryProfile {
    rules: Vec<BoundaryRule>,
}

impl BoundaryProfile {
    pub fn rules(&self) -> &[BoundaryRule] {
        &self.rules
    }

    /// The rules that outlast a run: everything except allow-once.
    pub fn persisted(&self) -> Self {
        Self {
            rules: self
                .rules
                .iter()
                .filter(|rule| rule.scope.is_persisted())
                .cloned()
                .collect(),
        }
    }

    /// Checks a profile read back from storage.
    pub fn validate(&self) -> Result<()> {
        if self.rules.len() > MAX_BOUNDARY_RULES {
            return Err(Error::Invalid(
                "boundary profile holds too many rules".into(),
            ));
        }
        for (index, rule) in self.rules.iter().enumerate() {
            check_rule(rule)?;
            if self.rules[..index].iter().any(|other| other.id == rule.id) {
                return Err(Error::Invalid("boundary rule id is repeated".into()));
            }
        }
        Ok(())
    }

    /// Adds a decision. An allow-once rule can only allow: a block for one run
    /// is the default already.
    pub fn decide_rule(&mut self, rule: BoundaryRule) -> Result<()> {
        check_rule(&rule)?;
        if rule.revoked_at.is_some() {
            return Err(Error::Invalid("a new boundary rule is not revoked".into()));
        }
        if self.rules.len() >= MAX_BOUNDARY_RULES {
            return Err(Error::Invalid(
                "boundary profile holds too many rules".into(),
            ));
        }
        if self.rules.iter().any(|other| other.id == rule.id) {
            return Err(Error::Invalid("boundary rule id is already used".into()));
        }
        self.rules.push(rule);
        Ok(())
    }

    /// Takes a rule back. It stops deciding from now and stays as history.
    pub fn revoke(&mut self, id: &str, at: u64) -> Result<()> {
        let rule = self
            .rules
            .iter_mut()
            .find(|rule| rule.id == id)
            .ok_or_else(|| Error::Invalid("boundary rule is not in the profile".into()))?;
        if rule.revoked_at.is_some() {
            return Err(Error::Invalid("boundary rule is already revoked".into()));
        }
        if at < rule.decided_at {
            return Err(Error::Invalid(
                "a boundary rule is revoked no earlier than it was made".into(),
            ));
        }
        rule.revoked_at = Some(at);
        Ok(())
    }

    /// Drops the allow-once rules of a run that has ended.
    pub fn end_run(&mut self, run: &str) {
        self.rules.retain(
            |rule| !matches!(&rule.scope, BoundaryScope::Once { run: held, .. } if held == run),
        );
    }

    /// Decides one request. A live block that covers it wins; otherwise a
    /// live allow that covers it; otherwise it is blocked.
    pub fn decide(&self, request: &BoundaryRequest) -> Result<BoundaryDecision> {
        request.validate()?;
        if request.from == request.to {
            return Ok(BoundaryDecision::SameProject);
        }
        let covering = |effect: BoundaryEffect| {
            self.rules
                .iter()
                .find(|rule| rule.is_live() && rule.effect == effect && rule.scope.covers(request))
        };
        if let Some(block) = covering(BoundaryEffect::Block) {
            return Ok(BoundaryDecision::Interrupted(interrupt(
                request,
                Some(block.id.clone()),
            )));
        }
        if let Some(allow) = covering(BoundaryEffect::Allow) {
            return Ok(BoundaryDecision::Allowed {
                rule: allow.id.clone(),
            });
        }
        Ok(BoundaryDecision::Interrupted(interrupt(request, None)))
    }
}

fn interrupt(request: &BoundaryRequest, blocked_by: Option<String>) -> BoundaryInterrupt {
    let would_allow = if blocked_by.is_some() {
        Vec::new()
    } else {
        offered_scopes(request)
    };
    BoundaryInterrupt::TraversalBlocked {
        from: request.from.clone(),
        to: request.to.clone(),
        attempted_op: request.command.clone(),
        access: request.access,
        context: request.context.clone(),
        blocked_by,
        would_allow,
    }
}

/// The allows that would let a request through, narrowest first: this run,
/// this command, this edge, this command into that project, this command
/// everywhere. A person picks one; nothing wider is offered than was asked.
fn offered_scopes(request: &BoundaryRequest) -> Vec<BoundaryScope> {
    let exact = CommandPattern(request.command.clone());
    vec![
        BoundaryScope::Once {
            from: request.from.clone(),
            to: request.to.clone(),
            command: request.command.clone(),
            run: request.run.clone(),
        },
        BoundaryScope::Command {
            from: request.from.clone(),
            to: request.to.clone(),
            command: request.command.clone(),
        },
        BoundaryScope::Project {
            from: request.from.clone(),
            to: request.to.clone(),
            direction: match request.access {
                BoundaryAccess::Read => EdgeDirection::OneDirectionalRead,
                BoundaryAccess::Write => EdgeDirection::BiDirectionalReadWrite,
            },
        },
        BoundaryScope::ProjectPattern {
            project: request.to.clone(),
            pattern: exact.clone(),
        },
        BoundaryScope::Global { pattern: exact },
    ]
}

fn check_rule(rule: &BoundaryRule) -> Result<()> {
    check_name("rule id", &rule.id)?;
    check_name("deciding principal", &rule.decided_by)?;
    rule.scope.validate()?;
    if rule.effect == BoundaryEffect::Block && !rule.scope.is_persisted() {
        return Err(Error::Invalid(
            "an allow-once rule cannot block: a crossing is blocked already".into(),
        ));
    }
    if rule.revoked_at.is_some_and(|at| at < rule.decided_at) {
        return Err(Error::Invalid(
            "a boundary rule is revoked no earlier than it was made".into(),
        ));
    }
    Ok(())
}

fn check_edge(from: &StoreAddress, to: &StoreAddress) -> Result<()> {
    if from == to {
        return Err(Error::Invalid(
            "a boundary rule joins two different projects".into(),
        ));
    }
    Ok(())
}

fn check_command(command: &str) -> Result<()> {
    let allowed = command.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'.')
    });
    if command.is_empty() || command.len() > MAX_BOUNDARY_COMMAND_BYTES || !allowed {
        return Err(Error::Invalid(
            "a boundary command is 1 to 128 bytes of lowercase letters, digits, '-' and '.'".into(),
        ));
    }
    Ok(())
}

fn check_name(field: &str, name: &str) -> Result<()> {
    if name.is_empty()
        || name.len() > MAX_BOUNDARY_NAME_BYTES
        || name.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(Error::Invalid(format!(
            "boundary {field} is 1 to {MAX_BOUNDARY_NAME_BYTES} bytes with no control character"
        )));
    }
    Ok(())
}
