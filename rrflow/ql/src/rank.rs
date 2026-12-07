//! Reciprocal rank fusion: the one formula by which RRFlow fuses ranked
//! lists, in rrflowQL's hybrid NEAREST and in the engine's retrieval and
//! context paths.
//!
//! A row at 1-based `rank` in a list contributes `weight / (k + rank)`, and
//! a fused score is the sum over the lists that hold the row (Cormack, Clarke
//! and Buettcher, 2009). Only ranks enter, so lists scored on different
//! scales fuse without calibration.

/// The contribution of one row at 1-based `rank` in one list.
pub fn reciprocal_rank(rank_constant: f64, weight: f64, rank: u64) -> f64 {
    weight / (rank_constant + rank as f64)
}

/// The fields a hybrid NEAREST adds to the rows it keeps, besides
/// `_distance` and `_rank`: the fused score, each list's rank, and the BM25
/// evidence of a row the text ranking found.
pub const HYBRID_FIELDS: [&str; 7] = [
    "_fused",
    "_vector_rank",
    "_text_rank",
    "_score",
    "_matched_terms",
    "_highlight",
    "_highlight_offsets",
];

#[cfg(test)]
mod tests {
    use super::reciprocal_rank;

    #[test]
    fn a_row_contributes_its_weight_over_the_constant_plus_its_rank() {
        assert_eq!(reciprocal_rank(60.0, 1.0, 1), 1.0 / 61.0);
        assert_eq!(reciprocal_rank(60.0, 0.5, 4), 0.5 / 64.0);
        assert!(reciprocal_rank(1.0, 1.0, 1) > reciprocal_rank(1.0, 1.0, 2));
    }
}
