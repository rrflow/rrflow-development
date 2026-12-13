//! Author a catalogue revision from rrflowQL schema statements.
use crate::syntax::{
    is_schema_statement, parse_schema_statement, split_statements, ParseError, SchemaStatement,
    MAX_SCHEMA_TEXT_BYTES,
};
use rrflow_core::RuntimeSchemaRegistry;

mod definition;
mod description;

use definition::apply;
#[cfg(feature = "execution")]
pub(crate) use description::described_statements;
pub use description::schema_text;

type CoreResult<T> = rrflow_core::Result<T>;

fn invalid<T>(reason: impl Into<String>) -> CoreResult<T> {
    Err(rrflow_core::Error::InvalidRuntime {
        reason: reason.into(),
    })
}

/// The one schema revision `statements` make from `current`: the next
/// revision number, every statement applied in order, checked as a whole.
/// The commit then checks it against the data it constrains.
pub fn schema_revision(
    statements: &[SchemaStatement],
    current: Option<&RuntimeSchemaRegistry>,
) -> CoreResult<RuntimeSchemaRegistry> {
    let migration = statements
        .iter()
        .map(SchemaStatement::canonical)
        .collect::<Vec<_>>()
        .join("; ");
    let mut registry = match current {
        Some(current) => current.clone(),
        None => RuntimeSchemaRegistry::empty(0, ""),
    };
    registry.revision += 1;
    registry.migration = migration;
    for statement in statements {
        apply(&mut registry, statement)?;
    }
    registry.validate()?;
    check_references(&registry)?;
    Ok(registry)
}

/// A whole catalogue written in rrflowQL: every statement applied to an empty
/// catalogue, given its revision number and migration note, checked whole.
pub fn parse_schema(
    text: &str,
    revision: u64,
    migration: &str,
) -> CoreResult<RuntimeSchemaRegistry> {
    if text.len() > MAX_SCHEMA_TEXT_BYTES {
        return invalid(format!(
            "schema text is {} bytes; the limit is {MAX_SCHEMA_TEXT_BYTES}",
            text.len()
        ));
    }
    let mut registry = RuntimeSchemaRegistry::empty(revision, migration);
    let mut pieces = split_statements(text);
    if pieces.last().is_some_and(|(_, piece)| piece.is_empty()) {
        pieces.pop();
    }
    for (offset, piece) in pieces {
        let parse_error = |message: String| rrflow_core::Error::InvalidRuntime {
            reason: ParseError::new(offset, message).to_string(),
        };
        if piece.is_empty() {
            return Err(parse_error("empty schema statement".into()));
        }
        if !is_schema_statement(piece) {
            return Err(parse_error("expected a schema statement".into()));
        }
        let statement = parse_schema_statement(piece, offset).map_err(|error| {
            rrflow_core::Error::InvalidRuntime {
                reason: error.to_string(),
            }
        })?;
        apply(&mut registry, &statement)?;
    }
    registry.validate()?;
    check_references(&registry)?;
    Ok(registry)
}

/// Every table an edge or event names exists in the same catalogue, so no
/// write can be admitted against an endpoint nothing can hold.
fn check_references(registry: &RuntimeSchemaRegistry) -> CoreResult<()> {
    let named = registry
        .relations
        .iter()
        .flat_map(|(kind, edge)| edge.from.iter().chain(&edge.to).map(move |end| (kind, end)))
        .chain(registry.events.iter().flat_map(|(kind, event)| {
            event
                .subject_types
                .iter()
                .map(move |subject| (kind, subject))
        }));
    for (kind, target) in named {
        if !registry.tables.contains_key(target) {
            return invalid(format!("table {kind} names {target}, which is not a table"));
        }
    }
    Ok(())
}
