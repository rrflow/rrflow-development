//! Executing a physical plan and the read paths it can take.

use super::*;

pub fn execute<E: StorageEngine>(
    engine: &E,
    plan: &PhysicalPlan,
    budget: &ExecutionBudget,
) -> Result<QueryExecution> {
    execute_with(engine, plan, budget, None)
}

/// As `execute`, with the function catalogue a plan that calls a stored
/// function needs.
pub fn execute_with<E: StorageEngine>(
    engine: &E,
    plan: &PhysicalPlan,
    budget: &ExecutionBudget,
    functions: Option<&dyn StoredFunctions>,
) -> Result<QueryExecution> {
    plan.verify()?;
    budget.validate()?;
    let contract = &plan.explanation.contract;
    if contract.read_manifest != plan.logical.read.manifest_id {
        return Err(Error::Integrity(
            "plan explanation names a different read stamp".into(),
        ));
    }
    let shape = PlanShape::read(plan)?;
    let access = ReadPath::from_plan(plan, &shape)?;
    let mut loaded = access.load(
        engine,
        &plan.logical.read,
        &shape,
        RuntimeReadBudget::new(budget.max_storage_keys)?,
        budget.max_input_rows,
    )?;
    let input_rows = loaded
        .rows
        .len()
        .saturating_add(loaded.right_rows.as_ref().map_or(0, std::vec::Vec::len));
    if input_rows > budget.max_input_rows {
        return Err(Error::Budget(format!(
            "query selected {input_rows} input rows, budget allows {}",
            budget.max_input_rows
        )));
    }
    if let Some(join) = &shape.join {
        let right = loaded.right_rows.take().ok_or_else(|| {
            Error::Integrity("join plan did not load its right-hand source".into())
        })?;
        let right_fields = plan
            .logical
            .field_types
            .keys()
            .filter(|field| field.starts_with("right."))
            .map(String::as_str)
            .collect::<Vec<_>>();
        loaded.rows = exact_join_rows(&loaded.rows, &right, join, &right_fields, budget.max_rows)?;
    } else if loaded.right_rows.is_some() {
        return Err(Error::Integrity(
            "single-source plan unexpectedly loaded join rows".into(),
        ));
    }
    // Computed columns exist on every row before WHERE reads them.
    let evaluator = Evaluator::new(functions);
    evaluator.materialize(&mut loaded.rows, &shape.computed)?;
    // BM25 corpus statistics are calculated from the complete authoritative
    // source snapshot, before relational predicates narrow the result set.
    let bm25_scores = match loaded.ranked.take() {
        Some(ranked) => ranked_scores(&loaded.rows, &shape, ranked)?,
        None => bm25_scores(&loaded.rows, &shape, text_ranking(&shape)?, loaded.bm25)?,
    };
    let has_match = shape
        .filters
        .iter()
        .any(|filter| filter.comparison.is_match());
    let snapshot = rows_to_arrow_snapshot(
        &loaded.rows,
        &plan.logical.field_types,
        ArrowReadStamp {
            read_manifest: plan.logical.read.manifest_id.clone(),
            scope: plan.logical.read.scope.to_string(),
            valid_at: shape.valid_at,
            known_at_cursor: shape.known_at_cursor,
            source_cursor: plan.logical.source_cursor,
            schema_revision: plan.logical.schema_revision,
        },
        budget.max_batch_rows,
    )?;
    loaded.rows.clear();
    loaded.rows.shrink_to_fit();
    let fusion = execute_snapshot(
        snapshot,
        &Evaluation {
            filters: &shape.filters,
            conditions: &shape.conditions,
            projection: &shape.projection,
            order: &shape.order,
            // HAVING removes groups before OFFSET and LIMIT count them.
            limit: shape.limit.filter(|_| shape.having.is_none()),
            offset: shape.offset.filter(|_| shape.having.is_none()),
            ranked: has_match || shape.nearest.is_some(),
        },
        &FusionBudget {
            max_batch_rows: budget.max_batch_rows,
            max_memory_bytes: budget.max_memory_bytes,
            max_spill_bytes: budget.max_spill_bytes,
            max_elapsed_ms: budget.max_elapsed_ms,
        },
    )?;
    let analysis = plan.logical.explain_analyze.then_some(fusion.analysis);
    let mut rows = fusion.rows;
    let fuse = shape
        .nearest
        .as_ref()
        .and_then(|nearest| nearest.fuse.as_ref());
    match (&loaded.nearest, fuse) {
        (Some(distances), Some(fuse)) => {
            rows = rank_hybrid(
                rows,
                distances,
                &bm25_scores,
                fuse.rank_constant,
                shape.offset,
                shape.limit,
            )?;
        }
        (Some(distances), None) => {
            rows = rank_nearest(rows, distances, shape.offset, shape.limit)?;
        }
        (None, _) => {}
    }
    if loaded.nearest.is_none() && shape.nearest.is_some() {
        return Err(Error::Integrity("NEAREST plan loaded no distances".into()));
    }
    if has_match {
        rows.retain(|row| bm25_scores.contains_key(&row.identity));
        rows.sort_by(|left, right| {
            bm25_scores[&right.identity]
                .score
                .total_cmp(&bm25_scores[&left.identity].score)
                .then_with(|| left.identity.cmp(&right.identity))
        });
        // The ranking owns OFFSET, LIMIT and COUNT for a MATCH query.
        if let Projection::Aggregate(aggregation) = &shape.projection {
            rows = vec![crate::fusion::ranked_count_row(aggregation, rows.len())];
        } else {
            rows.drain(..shape.offset.unwrap_or(0).min(rows.len()));
            if let Some(query_limit) = shape.limit {
                rows.truncate(query_limit);
            }
        }
        for row in &mut rows {
            if let Some(evidence) = bm25_scores.get(&row.identity) {
                annotate_text(row, evidence);
            }
        }
    }
    if let Some(having) = &shape.having {
        let mut kept = Vec::with_capacity(rows.len());
        for row in rows {
            if evaluator.holds(having, &row)? {
                kept.push(row);
            }
        }
        kept.drain(..shape.offset.unwrap_or(0).min(kept.len()));
        if let Some(limit) = shape.limit {
            kept.truncate(limit);
        }
        rows = kept;
    }
    let semantic_rows = rows.len();
    rows.truncate(budget.max_rows);
    let row_truncated = rows.len() < semantic_rows;
    let mut accepted = Vec::with_capacity(rows.len());
    let mut output_bytes = 0usize;
    let mut byte_truncated = false;
    for mut row in rows {
        apply_projection(&mut row, &shape.projection);
        row.values
            .retain(|field, _| !field.starts_with(HIDDEN_PREFIX));
        let bytes = serde_json::to_vec(&row)?.len();
        if output_bytes.saturating_add(bytes) > budget.max_output_bytes {
            byte_truncated = true;
            break;
        }
        output_bytes += bytes;
        accepted.push(row);
    }
    let returned_rows = accepted.len();
    let truncated = byte_truncated || row_truncated;
    let chunk_count = returned_rows.div_ceil(budget.max_batch_rows);
    let batches = accepted
        .chunks(budget.max_batch_rows)
        .enumerate()
        .map(|(ordinal, rows)| QueryBatch {
            ordinal,
            rows: rows.to_vec(),
            done: ordinal + 1 == chunk_count,
        })
        .collect();
    Ok(QueryExecution {
        plan_digest: plan.digest.clone(),
        read_manifest: plan.logical.read.manifest_id.clone(),
        valid_at: contract.valid_at,
        known_at_cursor: contract.known_at_cursor,
        selected_versions: loaded.selected_versions,
        read_evidence: loaded.read_evidence,
        returned_rows,
        output_bytes,
        truncated,
        batches,
        analysis,
    })
}

pub(super) enum ReadPath {
    Versioned {
        sources: Vec<RuntimeVersionedSource>,
    },
    Adjacency {
        sources: Vec<RuntimeVersionedSource>,
        traversals: Vec<TraversalPlan>,
    },
    Index {
        id: rrflow_core::ProjectionId,
        kind: IndexKind,
        generation: u64,
        source_cursor: u64,
        schema_revision: u64,
        valid_at: u64,
        config_digest: String,
        artifact_digest: String,
        artifact_rows: u64,
    },
    CommitIndex {
        id: rrflow_core::ProjectionId,
        probe: crate::plan::CommitIndexProbe,
        model: rrflow_core::RuntimeLogicalModel,
        fallback: Vec<RuntimeVersionedSource>,
    },
}

pub(super) struct LoadedAccess {
    pub(super) rows: Vec<QueryRow>,
    pub(super) right_rows: Option<Vec<QueryRow>>,
    pub(super) bm25: Option<Bm25Artifact>,
    /// Scores a commit-bound BM25 index computed over every current document.
    pub(super) ranked: Option<Ranked>,
    /// Each current vector's distance to a NEAREST query vector.
    pub(super) nearest: Option<BTreeMap<String, f64>>,
    pub(super) selected_versions: usize,
    pub(super) read_evidence: RuntimeReadEvidence,
}

/// A commit-bound BM25 ranking: scores and matched terms by row identity, and
/// the configuration that analysed them.
pub(super) struct Ranked {
    pub(super) config: Bm25Config,
    pub(super) hits: BTreeMap<String, (f64, Vec<String>)>,
}
