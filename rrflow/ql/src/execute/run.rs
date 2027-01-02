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
    let evaluator = Evaluator::new(functions);
    let access = match Access::from_plan(plan, &shape)? {
        Access::CurrentRows(source) => {
            return CurrentEvaluation {
                engine,
                plan,
                shape: &shape,
                source: &source,
                budget,
                evaluator: &evaluator,
            }
            .run()
        }
        Access::TableStatistics(table) => return count_table(engine, plan, &shape, &table, budget),
        Access::Load(access) => access,
    };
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
        arrow_stamp(plan, &shape),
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
        &budget.into(),
    )?;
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
        rows = rank_text(rows, &bm25_scores, &shape);
        for row in &mut rows {
            if let Some(evidence) = bm25_scores.get(&row.identity) {
                annotate_text(row, evidence);
            }
        }
    }
    let mut answer = Answer::new(plan, &shape.projection, budget);
    answer.take(keep_groups(rows, &shape, &evaluator)?)?;
    Ok(answer.finish(
        loaded.selected_versions,
        loaded.read_evidence,
        Some(fusion.analysis),
    ))
}

/// Orders the rows a MATCH admits by score, then by identity. The ranking
/// owns OFFSET, LIMIT and COUNT.
pub(super) fn rank_text(
    mut rows: Vec<QueryRow>,
    scores: &BTreeMap<String, Bm25Evidence>,
    shape: &PlanShape,
) -> Vec<QueryRow> {
    rows.retain(|row| scores.contains_key(&row.identity));
    if let Projection::Aggregate(aggregation) = &shape.projection {
        return vec![crate::fusion::ranked_count_row(aggregation, rows.len())];
    }
    rows.sort_by(|left, right| {
        scores[&right.identity]
            .score
            .total_cmp(&scores[&left.identity].score)
            .then_with(|| left.identity.cmp(&right.identity))
    });
    offset_and_limit(rows, shape)
}

/// Keeps the groups HAVING admits. OFFSET and LIMIT count only those.
pub(super) fn keep_groups(
    rows: Vec<QueryRow>,
    shape: &PlanShape,
    evaluator: &Evaluator<'_>,
) -> Result<Vec<QueryRow>> {
    let Some(having) = &shape.having else {
        return Ok(rows);
    };
    let mut kept = Vec::with_capacity(rows.len());
    for row in rows {
        if evaluator.holds(having, &row)? {
            kept.push(row);
        }
    }
    Ok(offset_and_limit(kept, shape))
}

fn offset_and_limit(mut rows: Vec<QueryRow>, shape: &PlanShape) -> Vec<QueryRow> {
    rows.drain(..shape.offset.unwrap_or(0).min(rows.len()));
    rows.truncate(shape.limit.unwrap_or(usize::MAX));
    rows
}

pub(super) fn arrow_stamp(plan: &PhysicalPlan, shape: &PlanShape) -> ArrowReadStamp {
    ArrowReadStamp {
        read_manifest: plan.logical.read.manifest_id.clone(),
        scope: plan.logical.read.scope.to_string(),
        valid_at: shape.valid_at,
        known_at_cursor: shape.known_at_cursor,
        source_cursor: plan.logical.source_cursor,
        schema_revision: plan.logical.schema_revision,
    }
}
pub(super) enum ReadPath {
    Versioned {
        sources: Vec<RuntimeVersionedSource>,
    },
    Adjacency {
        sources: Vec<RuntimeVersionedSource>,
        traversals: Vec<TraversalPlan>,
    },
    Index(MaterializedIndex),
    CommitIndex {
        id: rrflow_core::ProjectionId,
        probe: crate::plan::CommitIndexProbe,
        model: rrflow_core::RuntimeLogicalModel,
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
