//! The rows an execution returns, projected, counted and cut at its limits.

use super::*;

pub(super) struct Answer<'a> {
    plan: &'a PhysicalPlan,
    projection: &'a Projection,
    budget: &'a ExecutionBudget,
    rows: Vec<QueryRow>,
    output_bytes: usize,
    truncated: bool,
}

impl<'a> Answer<'a> {
    pub(super) fn new(
        plan: &'a PhysicalPlan,
        projection: &'a Projection,
        budget: &'a ExecutionBudget,
    ) -> Self {
        Self {
            plan,
            projection,
            budget,
            rows: Vec::new(),
            output_bytes: 0,
            truncated: false,
        }
    }

    /// Returns rows in their order up to the row or byte limit.
    pub(super) fn take(&mut self, rows: impl IntoIterator<Item = QueryRow>) -> Result<()> {
        for mut row in rows {
            if self.rows.len() == self.budget.max_rows {
                self.truncated = true;
                break;
            }
            apply_projection(&mut row, self.projection);
            let bytes = serde_json::to_vec(&row)?.len();
            if self.output_bytes.saturating_add(bytes) > self.budget.max_output_bytes {
                self.truncated = true;
                break;
            }
            self.output_bytes += bytes;
            self.rows.push(row);
        }
        Ok(())
    }

    /// Records that the statement has more rows than it returned.
    pub(super) fn cut(&mut self) {
        self.truncated = true;
    }

    pub(super) fn finish(
        self,
        selected_versions: usize,
        read_evidence: RuntimeReadEvidence,
        analysis: Option<FusionAnalysis>,
    ) -> QueryExecution {
        let contract = &self.plan.explanation.contract;
        let chunks = self.rows.chunks(self.budget.max_batch_rows);
        let last = chunks.len();
        QueryExecution {
            plan_digest: self.plan.digest.clone(),
            read_manifest: self.plan.logical.read.manifest_id.clone(),
            valid_at: contract.valid_at,
            known_at_cursor: contract.known_at_cursor,
            selected_versions,
            read_evidence,
            returned_rows: self.rows.len(),
            output_bytes: self.output_bytes,
            truncated: self.truncated,
            batches: chunks
                .enumerate()
                .map(|(ordinal, rows)| QueryBatch {
                    ordinal,
                    rows: rows.to_vec(),
                    done: ordinal + 1 == last,
                })
                .collect(),
            analysis: analysis.filter(|_| self.plan.logical.explain_analyze),
        }
    }
}

/// Keeps the columns a projection names and drops the binder's own.
pub(super) fn apply_projection(row: &mut QueryRow, projection: &Projection) {
    row.values.retain(|field, _| {
        !field.starts_with(HIDDEN_PREFIX)
            && match projection {
                Projection::Fields(fields) => fields.contains(field),
                _ => true,
            }
    });
}
