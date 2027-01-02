//! Selecting a commit-time index for a query.

use super::*;

/// The commit-bound index a query can narrow its read with, among those whose
/// entries hold at its known cursor and valid time: a BM25 index when
/// its only predicate is a MATCH on the index's field, otherwise the scalar
/// index whose leading fields the query binds by equality the furthest.
/// `ranked_rows` is how many ranked rows the query keeps (LIMIT after
/// OFFSET); a ranked cut is taken only when `ranked_cut_allowed`.
pub(super) fn select_commit_index<'a>(
    commit_indexes: &'a [BoundCommitIndex],
    filters: &[BoundFilter],
    ranked_rows: Option<usize>,
    match_field: Option<&str>,
    ranked_cut_allowed: bool,
) -> Option<(&'a BoundCommitIndex, CommitIndexProbe)> {
    if let Some(field) = match_field {
        let [filter] = filters else {
            return None;
        };
        if !ranked_cut_allowed {
            return None;
        }
        let RuntimeValue::String(query) = &filter.value else {
            return None;
        };
        let terms = filter.comparison.term_match()?;
        return commit_indexes.iter().find_map(|index| match &index.kind {
            IndexKind::Bm25 { config } if index.holds && index.fields.as_slice() == [field] => {
                Some((
                    index,
                    CommitIndexProbe::Bm25 {
                        query: query.clone(),
                        terms,
                        config: config.clone(),
                        top_k: ranked_rows
                            .unwrap_or(MAX_COMMIT_INDEX_TOP_K)
                            .min(MAX_COMMIT_INDEX_TOP_K),
                    },
                ))
            }
            _ => None,
        });
    }
    commit_indexes
        .iter()
        .filter(|index| index.holds && matches!(index.kind, IndexKind::Scalar))
        .filter_map(|index| {
            let values = index
                .fields
                .iter()
                .map_while(|field| {
                    filters.iter().find_map(|filter| {
                        (filter.field == *field && filter.comparison == ComparisonOperator::Equal)
                            .then(|| filter.value.clone())
                    })
                })
                .collect::<Vec<_>>();
            (!values.is_empty()).then_some((index, values))
        })
        .max_by(|(left, left_values), (right, right_values)| {
            left_values
                .len()
                .cmp(&right_values.len())
                .then_with(|| right.id.cmp(&left.id))
        })
        .map(|(index, values)| (index, CommitIndexProbe::Scalar { values }))
}

/// Documents a commit-bound BM25 read ranks at most.
pub const MAX_COMMIT_INDEX_TOP_K: usize = 10_000;
