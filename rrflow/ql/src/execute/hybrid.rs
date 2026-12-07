//! The hybrid ranking: the distance ranking and the BM25 ranking of the same
//! admitted vectors, fused by reciprocal rank.
//!
//! Both lists rank only the rows WHERE admitted. Every admitted vector has a
//! distance, so every one has a vector rank; a vector the words do not match
//! has no text rank and gains nothing from that list. Each list breaks ties
//! by row identity, as NEAREST and MATCH do alone, and so does the fused
//! order, so the same read gives the same ranking on every engine.

use super::*;
use crate::reciprocal_rank;

/// Orders the admitted rows by fused score, then identity, and cuts them to
/// the page. Each kept row gains `_fused`, `_rank`, `_distance`,
/// `_vector_rank` and `_text_rank` (null when the words did not match it),
/// and the BM25 evidence of a row they matched.
pub(super) fn rank_hybrid(
    rows: Vec<QueryRow>,
    distances: &BTreeMap<String, f64>,
    text: &BTreeMap<String, Bm25Evidence>,
    rank_constant: u32,
    offset: Option<usize>,
    limit: Option<usize>,
) -> Result<Vec<QueryRow>> {
    if let Some(row) = rows
        .iter()
        .find(|row| !distances.contains_key(&row.identity))
    {
        return Err(Error::Integrity(format!(
            "hybrid NEAREST row {} has no distance",
            row.identity
        )));
    }
    let vector_ranks = ranks(&rows, |left, right| {
        distances[&left.identity].total_cmp(&distances[&right.identity])
    });
    let text_ranks = ranks(
        &rows
            .iter()
            .filter(|row| text.contains_key(&row.identity))
            .cloned()
            .collect::<Vec<_>>(),
        |left, right| {
            text[&right.identity]
                .score
                .total_cmp(&text[&left.identity].score)
        },
    );
    let constant = f64::from(rank_constant);
    let fused = rows
        .iter()
        .map(|row| {
            let score = std::iter::once(vector_ranks.get(&row.identity))
                .chain(std::iter::once(text_ranks.get(&row.identity)))
                .flatten()
                .map(|rank| reciprocal_rank(constant, 1.0, *rank))
                .sum::<f64>();
            (row.identity.clone(), score)
        })
        .collect::<BTreeMap<_, _>>();
    let mut rows = rows;
    rows.sort_by(|left, right| {
        fused[&right.identity]
            .total_cmp(&fused[&left.identity])
            .then_with(|| left.identity.cmp(&right.identity))
    });
    let skipped = offset.unwrap_or(0).min(rows.len());
    rows.drain(..skipped);
    if let Some(limit) = limit {
        rows.truncate(limit);
    }
    for (position, row) in rows.iter_mut().enumerate() {
        let identity = row.identity.clone();
        let decimal = |value: f64| RuntimeValue::Decimal(format!("{value:.17}"));
        let rank = |ranks: &BTreeMap<String, u64>| {
            ranks
                .get(&identity)
                .map_or(RuntimeValue::Null, |rank| RuntimeValue::Unsigned(*rank))
        };
        row.values
            .insert("_fused".into(), decimal(fused[&identity]));
        row.values.insert(
            "_rank".into(),
            RuntimeValue::Unsigned((skipped + position + 1) as u64),
        );
        row.values
            .insert("_distance".into(), decimal(distances[&identity]));
        row.values
            .insert("_vector_rank".into(), rank(&vector_ranks));
        row.values.insert("_text_rank".into(), rank(&text_ranks));
        if let Some(evidence) = text.get(&identity) {
            annotate_text(row, evidence);
        }
    }
    Ok(rows)
}

/// The 1-based rank of each row under `order`, ties broken by identity.
fn ranks(
    rows: &[QueryRow],
    order: impl Fn(&QueryRow, &QueryRow) -> std::cmp::Ordering,
) -> BTreeMap<String, u64> {
    let mut ordered = rows.iter().collect::<Vec<_>>();
    ordered
        .sort_by(|left, right| order(left, right).then_with(|| left.identity.cmp(&right.identity)));
    ordered
        .into_iter()
        .enumerate()
        .map(|(position, row)| (row.identity.clone(), position as u64 + 1))
        .collect()
}
