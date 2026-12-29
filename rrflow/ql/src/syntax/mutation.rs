//! Write statements: the rrflowQL text that writes a record or a relation, or
//! retires one, inside a transaction program.
//!
//! ```text
//! PUT record prompt:p1 AT VALID 1100 (title "one", score 1)
//! PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 UNTIL 1900 (weight 0.5)
//! RETIRE relation caused:c1 AT VALID 1300
//! ```
//!
//! A `PUT` writes one whole version: it does not tell a first write from a
//! replacement. A statement names the mutation a typed `MUTATE $binding`
//! carries, and the engine lowers both into one mutation list. This parser
//! reads no catalogue; `crate::mutation` gives each value the type its table
//! declares.

use super::*;
use std::collections::BTreeMap;

mod parse;

pub(crate) use parse::{is_write_statement, parse_write_statement};

#[cfg(test)]
mod tests;

/// What a statement writes: a record, or a relation between two records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteFamily {
    Record,
    Relation,
}

impl WriteFamily {
    /// The family's word, as a statement and a query source write it.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::Relation => "relation",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "statement", rename_all = "snake_case")]
pub enum WriteStatement {
    /// Writes one version of a record.
    PutRecord(RecordWrite),
    /// Writes one version of a relation between two records.
    PutRelation(RelationWrite),
    /// Ends a record or a relation at a valid time.
    Retire(Retirement),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordWrite {
    pub reference: RuntimeRef,
    pub valid_from: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<u64>,
    /// Each field once, with its value as written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, RuntimeValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationWrite {
    pub reference: RuntimeRef,
    pub from: RuntimeRef,
    pub to: RuntimeRef,
    pub valid_from: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_to: Option<u64>,
    /// Each field once, with its value as written.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, RuntimeValue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Retirement {
    pub family: WriteFamily,
    pub reference: RuntimeRef,
    pub effective_at: u64,
}

impl WriteStatement {
    /// A statement is valid when its canonical text reads back as itself, so
    /// a tree built without the parser meets every rule the parser holds.
    pub fn validate(&self) -> Result<(), ParseError> {
        let text = self.canonical();
        if parse_write_statement(&text, 0)? == *self {
            Ok(())
        } else {
            Err(ParseError::new(
                0,
                format!("write statement does not read back as written: {text}"),
            ))
        }
    }

    /// The statement's one canonical spelling. Fields print in name order.
    pub fn canonical(&self) -> String {
        match self {
            Self::PutRecord(record) => {
                let mut text = format!("PUT record {}", reference(&record.reference));
                window(&mut text, record.valid_from, record.valid_to);
                fields(&mut text, &record.fields);
                text
            }
            Self::PutRelation(relation) => {
                let mut text = format!(
                    "PUT relation {} FROM {} TO {}",
                    reference(&relation.reference),
                    reference(&relation.from),
                    reference(&relation.to)
                );
                window(&mut text, relation.valid_from, relation.valid_to);
                fields(&mut text, &relation.fields);
                text
            }
            Self::Retire(retirement) => format!(
                "RETIRE {} {} AT VALID {}",
                retirement.family.as_str(),
                reference(&retirement.reference),
                retirement.effective_at
            ),
        }
    }
}

/// One mutation of a transaction program, in the order the program wrote it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ProgramMutation {
    /// `MUTATE $name`: a typed mutation the request supplies under `name`.
    Binding(String),
    /// A `PUT` or `RETIRE` statement.
    Write(WriteStatement),
}

impl ProgramMutation {
    pub(super) fn canonical(&self) -> String {
        match self {
            Self::Binding(binding) => format!("MUTATE ${binding}"),
            Self::Write(statement) => statement.canonical(),
        }
    }
}

fn reference(reference: &RuntimeRef) -> String {
    format!("{}:{}", reference.kind.as_str(), reference.id.as_str())
}

fn window(text: &mut String, valid_from: u64, valid_to: Option<u64>) {
    text.push_str(&format!(" AT VALID {valid_from}"));
    if let Some(valid_to) = valid_to {
        text.push_str(&format!(" UNTIL {valid_to}"));
    }
}

fn fields(text: &mut String, fields: &BTreeMap<String, RuntimeValue>) {
    if fields.is_empty() {
        return;
    }
    let written = fields
        .iter()
        .map(|(name, value)| format!("{} {}", field_name(name), value_text(value)))
        .collect::<Vec<_>>();
    text.push_str(&format!(" ({})", written.join(", ")));
}
