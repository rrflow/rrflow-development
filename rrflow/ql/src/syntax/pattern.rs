//! Graph patterns and the edge comparisons a walk applies: a pattern is a
//! chain of steps from one start, each step one edge of its own relation in
//! its own direction.
//!
//! ```text
//! FROM pattern START person:ann STEP works_at OUTGOING STEP located_in OUTGOING EDGE WHERE since < 2020
//! ```

use super::*;

/// At most this many steps in one pattern.
pub const MAX_PATTERN_STEPS: usize = 8;
/// At most this many comparisons in one EDGE WHERE.
pub const MAX_EDGE_FILTERS: usize = 16;

/// One step of a pattern: one edge of `relation`, walked in `direction`,
/// that passes every comparison in `edge_filters`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternStep {
    pub relation: RuntimeType,
    pub direction: TraversalDirection,
    /// Comparisons the step's edge must pass, joined by AND. Values are
    /// literals.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edge_filters: Vec<Filter>,
}

impl PatternStep {
    pub(super) fn canonical_into(&self, out: &mut String) {
        out.push_str(" STEP ");
        out.push_str(self.relation.as_str());
        out.push(' ');
        out.push_str(self.direction.canonical());
        edge_filters_into(&self.edge_filters, out);
    }
}

/// Writes ` EDGE WHERE a op v AND ...`, or nothing for no comparisons.
pub(super) fn edge_filters_into(filters: &[Filter], out: &mut String) {
    for (index, filter) in filters.iter().enumerate() {
        out.push_str(if index == 0 { " EDGE WHERE " } else { " AND " });
        filter.canonical_into(out);
    }
}

pub(super) fn validate_edge_filters(filters: &[Filter]) -> Result<(), ParseError> {
    if filters.len() > MAX_EDGE_FILTERS {
        return Err(ParseError::new(
            0,
            format!("EDGE WHERE holds at most {MAX_EDGE_FILTERS} comparisons"),
        ));
    }
    for filter in filters {
        filter.validate()?;
        if filter.comparison.is_match() {
            return Err(ParseError::new(0, "EDGE WHERE does not take MATCH"));
        }
        if matches!(filter.value, ValueExpr::Parameter(_)) {
            return Err(ParseError::new(0, "EDGE WHERE takes literal values"));
        }
    }
    Ok(())
}

pub(super) fn validate_pattern(steps: &[PatternStep]) -> Result<(), ParseError> {
    if !(1..=MAX_PATTERN_STEPS).contains(&steps.len()) {
        return Err(ParseError::new(
            0,
            format!("a pattern takes 1 to {MAX_PATTERN_STEPS} steps"),
        ));
    }
    for step in steps {
        validate_edge_filters(&step.edge_filters)?;
    }
    Ok(())
}
