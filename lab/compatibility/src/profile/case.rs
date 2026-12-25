//! One case of a profile: the steps to run and how each answer is judged.

use super::CellKind;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum StepKind {
    /// The simple query protocol; values come back as text.
    #[default]
    Simple,
    /// Parse, Bind, Describe, Execute, Sync with binary parameters and results.
    Extended,
    /// Extended, executed through a portal that is fetched `max_rows` at a time.
    Portal,
    /// `COPY ... FROM STDIN`, sending `data`.
    CopyIn,
    /// `COPY ... TO STDOUT`.
    CopyOut,
    /// The statement is cancelled from a second connection while it runs.
    Cancel,
    /// Opens the step's session with the step's own credentials and options.
    Connect,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Compare {
    /// Rows in the order sent.
    #[default]
    Exact,
    /// Rows as a multiset: the statement promises no order.
    Multiset,
    /// Columns, types and the number of rows only: the values change between runs.
    Shape,
}

/// A parameter of an extended-protocol step, sent in binary.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    /// The PostgreSQL type name the statement is prepared with.
    #[serde(rename = "type")]
    pub type_name: String,
    /// The value in its text form, for the types the harness can encode.
    #[serde(default)]
    pub value: Option<String>,
    /// The value's binary form in hexadecimal, for every other type.
    #[serde(default)]
    pub hex: Option<String>,
}

/// How a `connect` step opens its session. Absent fields take the target's own.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Connect {
    #[serde(default)]
    pub user: Option<String>,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub tls: bool,
    #[serde(default)]
    pub channel_binding: bool,
    #[serde(default)]
    pub application_name: Option<String>,
    #[serde(default)]
    pub options: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    /// Which of the case's connections runs the step; they open on first use.
    #[serde(default = "first_session")]
    pub session: String,
    #[serde(default)]
    pub kind: StepKind,
    #[serde(default)]
    pub sql: String,
    #[serde(default)]
    pub params: Vec<Parameter>,
    #[serde(default)]
    pub max_rows: Option<i32>,
    #[serde(default)]
    pub data: Option<String>,
    #[serde(default)]
    pub connect: Option<Connect>,
    #[serde(default)]
    pub compare: Compare,
    /// This is the step a denied case refuses.
    #[serde(default)]
    pub denied: bool,
    /// The profile's own answer where it differs from the reference's on
    /// purpose: the rows this step must return.
    #[serde(default)]
    pub profile_rows: Option<Vec<Vec<Option<String>>>>,
}

fn first_session() -> String {
    "a".into()
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Case {
    pub id: String,
    pub cell: String,
    pub title: String,
    /// What the harness or the reference lacks to run this case. A case that
    /// needs something is reported as not run, which blocks qualification.
    #[serde(default)]
    pub needs: Vec<String>,
    /// Statements run first on session `a`; any failure here fails the case.
    #[serde(default)]
    pub setup: Vec<String>,
    #[serde(default, rename = "step")]
    pub steps: Vec<Step>,
    /// The SQLSTATE the profile answers the denied step with.
    #[serde(default)]
    pub profile_sqlstate: Option<String>,
}

impl Case {
    pub(super) fn problems(&self, kind: CellKind) -> Vec<String> {
        let mut problems = Vec::new();
        let denied = self.steps.iter().filter(|step| step.denied).count();
        match kind {
            CellKind::Denied => {
                if self
                    .profile_sqlstate
                    .as_deref()
                    .is_none_or(|code| code.len() != 5)
                {
                    problems.push(format!(
                        "denied case {} names no five-character SQLSTATE",
                        self.id
                    ));
                }
                if denied != 1 && self.needs.is_empty() {
                    problems.push(format!(
                        "denied case {} must mark exactly one step as denied",
                        self.id
                    ));
                }
            }
            CellKind::Required => {
                if denied != 0 || self.profile_sqlstate.is_some() {
                    problems.push(format!("required case {} carries a denial", self.id));
                }
            }
        }
        if self.steps.is_empty() && self.needs.is_empty() {
            problems.push(format!(
                "case {} has no step and names nothing it needs",
                self.id
            ));
        }
        for (index, step) in self.steps.iter().enumerate() {
            let at = format!("case {} step {}", self.id, index + 1);
            match step.kind {
                StepKind::Connect => {
                    if step.connect.is_none() {
                        problems.push(format!("{at} connects without saying how"));
                    }
                }
                _ if step.sql.trim().is_empty() => problems.push(format!("{at} has no SQL")),
                StepKind::Portal if step.max_rows.is_none_or(|rows| rows < 1) => {
                    problems.push(format!("{at} fetches a portal without a positive max_rows"));
                }
                StepKind::CopyIn if step.data.is_none() => {
                    problems.push(format!("{at} copies in without data"));
                }
                _ => {}
            }
            if matches!(
                step.kind,
                StepKind::Simple
                    | StepKind::CopyIn
                    | StepKind::CopyOut
                    | StepKind::Cancel
                    | StepKind::Connect
            ) && !step.params.is_empty()
            {
                problems.push(format!(
                    "{at} gives parameters to a step that cannot bind them"
                ));
            }
            for parameter in &step.params {
                if parameter.value.is_some() && parameter.hex.is_some() {
                    problems.push(format!(
                        "{at} gives a parameter both a value and its hexadecimal"
                    ));
                }
            }
        }
        problems
    }
}
