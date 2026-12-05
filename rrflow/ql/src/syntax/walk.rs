//! Where a graph walk, a traversal or a pattern, begins: one named record,
//! or each record a join's left side reads.
//!
//! ```text
//! FROM record:person JOIN traverse:knows START EACH person DIRECTION OUTGOING DEPTH 2 ON id = start_id
//! ```

use super::*;

/// Where a traversal begins: one record, or each current record of a type.
/// `START EACH kind` is a join's right side: it walks once from every record
/// the left side reads and carries the start on each row, so `ON id =
/// start_id` pairs a record with the walk that began at it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum WalkStart {
    One(RuntimeRef),
    Each { each: RuntimeType },
}

impl WalkStart {
    /// The record type the walk begins at.
    pub fn kind(&self) -> &RuntimeType {
        match self {
            Self::One(reference) => &reference.kind,
            Self::Each { each } => each,
        }
    }

    pub(super) fn canonical(&self) -> String {
        match self {
            Self::One(reference) => {
                format!("{}:{}", reference.kind, traversal_id(reference.id.as_str()))
            }
            Self::Each { each } => format!("EACH {each}"),
        }
    }
}

/// A walk source's start, and its target if it searches for one.
fn walk_of(source: &Source) -> Option<(&WalkStart, Option<&RuntimeRef>)> {
    match source {
        Source::Traversal { start, target, .. } => Some((start, target.as_ref())),
        Source::Pattern { start, .. } => Some((start, None)),
        _ => None,
    }
}

/// `START EACH` has left rows only in a join, and each walk pairs only with
/// the record it began at; any other pairing would join walks to records they
/// did not start from.
pub(super) fn validate_walk_starts(source: &Source, join: Option<&Join>) -> Result<(), ParseError> {
    if matches!(walk_of(source), Some((WalkStart::Each { .. }, _))) {
        return Err(ParseError::new(
            0,
            "START EACH walks from the rows of a join's left side and belongs only in JOIN",
        ));
    }
    let Some(join) = join else {
        return Ok(());
    };
    let Some((WalkStart::Each { each }, target)) = walk_of(&join.source) else {
        return Ok(());
    };
    if !matches!(source, Source::Record { kind } if kind == each) {
        return Err(ParseError::new(
            0,
            format!("START EACH {each} requires FROM record:{each}"),
        ));
    }
    if join.left_field != "id" || join.right_field != "start_id" {
        return Err(ParseError::new(0, "START EACH joins ON id = start_id"));
    }
    if target.is_some() {
        return Err(ParseError::new(
            0,
            "START EACH cannot search for a target with TO",
        ));
    }
    Ok(())
}
