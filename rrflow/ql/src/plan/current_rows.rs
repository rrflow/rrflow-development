//! Answering from a table's newest state: what its current copies decide at
//! one valid time, and which statements need no row at all.

use super::*;
use rrflow_kv::TableStatistics;

/// How much the current copies of a table decide about what is visible at one
/// valid time, from the least to the most.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CurrentCoverage {
    /// An identity without a copy is not visible. A copy that starts later
    /// leaves the answer to the versions before it.
    Complete,
    /// Every copy is the visible version of its identity until its end.
    Settled,
    /// Exactly the copies without an end are visible.
    Exact,
}

impl CurrentCoverage {
    pub(super) fn at(kept: &TableStatistics, valid_at: u64) -> Option<Self> {
        [
            (kept.exact_from(), Self::Exact),
            (kept.settled_from(), Self::Settled),
            (kept.complete_from(), Self::Complete),
        ]
        .into_iter()
        .find_map(|(from, coverage)| (valid_at >= from).then_some(coverage))
    }

    /// What a commit-bound index needs to answer. Its postings rank every
    /// document, so each must be visible; an equality entry only names rows
    /// that are then read.
    pub(super) fn of_index(kind: &IndexKind) -> Self {
        match kind {
            IndexKind::Bm25 { .. } => Self::Exact,
            _ => Self::Settled,
        }
    }
}

/// The table a statement may answer from without reading its history.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundCurrentRows {
    pub coverage: CurrentCoverage,
    pub model: RuntimeLogicalModel,
}

/// Whether the number of rows commits keep for the table is the whole answer.
pub(crate) fn counts_whole_table(bound: &BoundQuery) -> bool {
    let exact = bound
        .current
        .as_ref()
        .is_some_and(|current| current.coverage == CurrentCoverage::Exact);
    let whole_table = matches!(
        bound.version_sources.as_slice(),
        [RuntimeVersionedSource::Records { .. } | RuntimeVersionedSource::Relations { .. }]
    );
    exact
        && whole_table
        && counts_rows(&bound.projection)
        && bound.filters.is_empty()
        && bound.conditions.is_empty()
        && bound.computed.is_empty()
        && bound.having.is_none()
        && bound.nearest.is_none()
}

/// Whether an answer is a number of rows and nothing else.
pub(crate) fn counts_rows(projection: &Projection) -> bool {
    let Projection::Aggregate(aggregation) = projection else {
        return false;
    };
    aggregation.group_by.is_empty()
        && aggregation.outputs.iter().all(|output| {
            output.function == crate::AggregateFunction::Count && output.field.is_none()
        })
}

/// How the rows an answer rests on are checked against what was committed.
pub(crate) fn read_authentication(
    access: &PhysicalOperator,
    projection: &Projection,
) -> &'static str {
    match access {
        PhysicalOperator::TableStatisticsRead { .. } => "table_statistics_kept_by_commits",
        PhysicalOperator::CurrentRowsRead { .. } if projection.is_aggregate() => {
            "current_copies_compared_with_table_statistics"
        }
        PhysicalOperator::CurrentRowsRead { .. } => {
            "returned_rows_rfc9162_authenticated_semantic_versions"
        }
        _ => "rfc9162_authenticated_semantic_versions",
    }
}
