//! Running a query and polling a live one: authorization, the data policy,
//! the limits, and the public shape of rows and analysis.

use super::*;

pub(in crate::engine) mod index;

impl RrdEngine {
    #[allow(clippy::too_many_arguments)]
    pub fn execute_query(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ExecuteQuery,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<QueryResult> {
        self.execute_query_scoped(
            session_id,
            token,
            request,
            &self.instance_resource(),
            now,
            request_id,
            operation_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn execute_query_scoped(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &ExecuteQuery,
        resource: &ResourcePath,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<QueryResult> {
        request
            .validate()
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        let (_, _, authorization) = self.authorize_resource(
            session_id,
            token,
            SecurityAction::QueryExecute,
            resource,
            now,
            request_id,
            operation_id,
        )?;
        let configuration = self.enforce_query_configuration("query.execute", &request.budget)?;
        let (security_policy_revision, authorization_sha256, data_policy) = authorization
            .map_or_else(
                || {
                    (
                        0,
                        digest::sha256_hex(b"rrd-security-disabled-loopback-development"),
                        None,
                    )
                },
                |authorization| {
                    (
                        authorization.policy_revision,
                        authorization.authorization_sha256,
                        authorization.data_policy,
                    )
                },
            );
        let expected_scope = format!("instance:{}", self.instance);
        if request.scope != expected_scope {
            return Err(ServiceError::WrongScope);
        }
        let scope = ScopeId::new(request.scope.clone())
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        let mut query = rrflow_ql::parse(&request.query)
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        // A NEAREST ranking is a vector search, as the retrieval API's is,
        // and a call to a stored function runs it; a subquery's count too.
        let mut also = Vec::new();
        if query.any_query(&|query| query.nearest.is_some()) {
            also.push(SecurityAction::VectorSearch);
        }
        let calls_stored = query.any_query(&rrflow_ql::Query::calls_stored);
        if calls_stored {
            also.push(SecurityAction::FunctionExecute);
        }
        for action in also {
            self.authorize_resource(
                session_id,
                token,
                action,
                resource,
                now,
                request_id,
                operation_id,
            )?;
        }
        let functions = calls_stored
            .then(|| self.load_current_function_catalogue())
            .transpose()?
            .map(super::function::QueryFunctions::new);
        if let Some(policy) = &data_policy {
            apply_query_policy(&mut query, policy)?;
        }
        let parameters = request
            .parameters
            .iter()
            .map(|(name, value)| Ok((name.clone(), runtime_value(value)?)))
            .collect::<Result<rrflow_ql::Parameters>>()?;
        let budget = query_execution_budget(&request.budget)?;
        let store =
            SnapshotStore::capture(&self.storage).map_err(super::error::query_storage_error)?;
        let at = super::clock::statement_time(now)?;
        let mut pipeline =
            rrflow_ql::StampedQueryPipeline::new(&store, &scope, at).map_err(ServiceError::from)?;
        if let Some(functions) = &functions {
            pipeline = pipeline.with_functions(functions);
        }
        let stamped = pipeline
            .run(&query, &parameters, &budget)
            .map_err(ServiceError::from)?;
        let bound = stamped.bound;
        let plan = stamped.plan;
        let execution = stamped.execution;
        let rows = execution
            .batches
            .iter()
            .flat_map(|batch| batch.rows.iter())
            .map(|row| {
                Ok(QueryRowSnapshot {
                    identity: row.identity.clone(),
                    values: row
                        .values
                        .iter()
                        .map(|(name, value)| Ok((name.clone(), query_value(value)?)))
                        .collect::<Result<_>>()?,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let selected_versions = u64::try_from(execution.selected_versions)
            .map_err(|_| ServiceError::Query("selected versions exceed u64".into()))?;
        let analysis = execution
            .analysis
            .as_ref()
            .map(public_query_analysis)
            .transpose()?;
        let read_evidence = crate::runtime::public_read_evidence(execution.read_evidence)?;
        Ok(QueryResult {
            configuration,
            canonical_query: query.canonical(),
            scope: request.scope.clone(),
            read_manifest_sha256: execution.read_manifest.clone(),
            known_at_cursor: execution.known_at_cursor,
            valid_at: execution.valid_at,
            result_identity_version: rrflow_core::result_identity::RESULT_IDENTITY_VERSION,
            schema_revision: bound.schema_revision,
            plan: QueryPlanSnapshot {
                plan_sha256: plan.digest.clone(),
                security_policy_revision,
                authorization_sha256,
                exact: plan.explanation.contract.exact,
                deterministic_order: plan.explanation.contract.deterministic_order.clone(),
                authorization_boundary: plan.explanation.contract.authorization_boundary.clone(),
                candidates: plan
                    .explanation
                    .candidates
                    .iter()
                    .map(|candidate| QueryPlanCandidate {
                        name: candidate.name.clone(),
                        selected: candidate.selected,
                        exact: candidate.exact,
                        reason: candidate.reason.clone(),
                    })
                    .collect(),
            },
            execution: QueryExecutionSnapshot {
                selected_versions,
                read_evidence,
                returned_rows: u64::try_from(execution.returned_rows)
                    .map_err(|_| ServiceError::Query("returned rows exceed u64".into()))?,
                output_bytes: u64::try_from(execution.output_bytes)
                    .map_err(|_| ServiceError::Query("output bytes exceed u64".into()))?,
                truncated: execution.truncated,
                analysis,
            },
            rows,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn poll_live_query(
        &self,
        session_id: &CorrelationId,
        token: &CorrelationId,
        request: &PollLiveQuery,
        now: u64,
        request_id: &str,
        operation_id: &str,
    ) -> Result<LiveQueryDeltaResult> {
        request
            .validate()
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        let (_, _, authorization) = self.authorize_resource(
            session_id,
            token,
            SecurityAction::QueryLivePoll,
            &self.instance_resource(),
            now,
            request_id,
            operation_id,
        )?;
        self.poll_live_query_page(
            request,
            authorization
                .as_ref()
                .and_then(|authorization| authorization.data_policy.as_ref()),
        )
    }

    /// One live page. A grant's data policy rewrites the query exactly as it
    /// does a one-shot query, so the page and every later delta hold only the
    /// rows and fields the policy admits.
    pub(in crate::engine) fn poll_live_query_page(
        &self,
        request: &PollLiveQuery,
        data_policy: Option<&rrflow_security::DataPolicy>,
    ) -> Result<LiveQueryDeltaResult> {
        request
            .validate()
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        self.enforce_query_configuration("query.live.page", &request.budget)?;
        let expected_scope = format!("instance:{}", self.instance);
        if request.scope != expected_scope {
            return Err(ServiceError::WrongScope);
        }
        let scope = ScopeId::new(request.scope.clone())
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        let mut query = rrflow_ql::parse(&request.query)
            .map_err(|error| ServiceError::Query(error.to_string()))?;
        if let Some(policy) = data_policy {
            apply_query_policy(&mut query, policy)?;
        }
        let parameters = request
            .parameters
            .iter()
            .map(|(name, value)| Ok((name.clone(), runtime_value(value)?)))
            .collect::<Result<rrflow_ql::Parameters>>()?;
        let live_budget = rrflow_ql::LiveQueryBudget {
            execution: query_execution_budget(&request.budget)?,
            max_delta_rows: usize::try_from(request.max_delta_rows)
                .map_err(|_| ServiceError::Query("live query delta budget exceeds usize".into()))?,
        };
        let started = Instant::now();
        let timeout = Duration::from_millis(request.wait_timeout_ms);
        let (delta, timed_out, waited_ms) = loop {
            let delta = rrflow_ql::poll_live_query(
                &self.storage,
                &scope,
                &query,
                &parameters,
                request.after_cursor,
                request.result_identity_version,
                &live_budget,
            )
            .map_err(ServiceError::from)?;
            let elapsed = started.elapsed();
            if delta.through_cursor > request.after_cursor
                || request.wait_timeout_ms == 0
                || elapsed >= timeout
            {
                let timed_out = delta.through_cursor == request.after_cursor
                    && delta.added.is_empty()
                    && delta.updated.is_empty()
                    && delta.removed.is_empty()
                    && request.wait_timeout_ms > 0
                    && elapsed >= timeout;
                break (
                    delta,
                    timed_out,
                    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX),
                );
            }
            std::thread::sleep(
                timeout
                    .saturating_sub(elapsed)
                    .min(Duration::from_millis(25)),
            );
        };
        Ok(LiveQueryDeltaResult {
            timed_out,
            waited_ms,
            query_sha256: delta.query_digest,
            result_identity_version: delta.result_identity_version,
            from_cursor: delta.from_cursor,
            through_cursor: delta.through_cursor,
            head_cursor: delta.head_cursor,
            added: delta
                .added
                .iter()
                .map(public_query_row)
                .collect::<Result<_>>()?,
            updated: delta
                .updated
                .iter()
                .map(|change| {
                    Ok(LiveQueryRowChange {
                        before: public_query_row(&change.before)?,
                        after: public_query_row(&change.after)?,
                    })
                })
                .collect::<Result<_>>()?,
            removed: delta
                .removed
                .iter()
                .map(public_query_row)
                .collect::<Result<_>>()?,
        })
    }
}

/// Narrows a query, and every subquery it holds, to what a data policy lets
/// its caller read.
pub(in crate::engine) fn apply_query_policy(
    query: &mut rrflow_ql::Query,
    policy: &rrflow_security::DataPolicy,
) -> Result<()> {
    // A subquery reads a source of its own under the same policy.
    let mut nested = Ok(());
    query.subqueries_mut(&mut |subquery| {
        if nested.is_ok() {
            nested = apply_query_policy(subquery, policy);
        }
    });
    nested?;
    // A predicate, a sort key or a computed value over a field the caller
    // may not read reveals it, as PostgreSQL's column privileges also hold.
    // The policy's own predicates are appended after this check. A computed
    // column cannot take a source field's name, so it cannot stand in for one
    // the policy filters on.
    if let Some(allowed) = &policy.allowed_fields {
        if query
            .fields_read()
            .into_iter()
            .any(|field| !allowed.contains(field))
        {
            return Err(ServiceError::PermissionDenied);
        }
        // The ranking reads each vector; the policy must name its distance.
        if query.nearest.is_some() && !allowed.contains("_distance") {
            return Err(ServiceError::PermissionDenied);
        }
    }
    for predicate in policy.predicates() {
        query.filters.push(Filter {
            field: predicate.field.clone(),
            comparison: ComparisonOperator::Equal,
            value: ValueExpr::Literal(predicate.value.clone()),
        });
    }
    if let Some(allowed) = &policy.allowed_fields {
        let computed = |field: &String| query.computed.iter().any(|column| column.name == *field);
        match &query.projection {
            // Every field the caller may read, and what the query computes
            // from them.
            Projection::All => {
                query.projection = Projection::Fields(
                    allowed
                        .iter()
                        .cloned()
                        .chain(query.computed.iter().map(|column| column.name.clone()))
                        .collect(),
                )
            }
            Projection::Fields(requested)
                if requested
                    .iter()
                    .all(|field| allowed.contains(field) || computed(field)) => {}
            Projection::Fields(_) => return Err(ServiceError::PermissionDenied),
            // Groups and totals read only the fields they name, which the
            // check above covered; the row policy decides which rows they
            // cover. COUNT(*) reads none.
            Projection::Aggregate(_) => {}
        }
    }
    query
        .validate()
        .map_err(|error| ServiceError::Query(error.to_string()))
}

fn public_query_row(row: &rrflow_ql::QueryRow) -> Result<QueryRowSnapshot> {
    Ok(QueryRowSnapshot {
        identity: row.identity.clone(),
        values: row
            .values
            .iter()
            .map(|(name, value)| Ok((name.clone(), query_value(value)?)))
            .collect::<Result<_>>()?,
    })
}

fn query_execution_budget(
    budget: &rrd_contract::QueryBudget,
) -> Result<rrflow_ql::ExecutionBudget> {
    let max_storage_keys = usize::try_from(budget.max_storage_keys)
        .map_err(|_| ServiceError::Query("query key budget exceeds usize".into()))?;
    Ok(rrflow_ql::ExecutionBudget {
        max_storage_keys: budget.max_storage_keys,
        max_input_rows: max_storage_keys,
        max_rows: usize::try_from(budget.max_rows)
            .map_err(|_| ServiceError::Query("query row budget exceeds usize".into()))?,
        max_output_bytes: usize::try_from(budget.max_output_bytes)
            .map_err(|_| ServiceError::Query("query output budget exceeds usize".into()))?,
        max_batch_rows: usize::try_from(budget.max_batch_rows)
            .map_err(|_| ServiceError::Query("query batch budget exceeds usize".into()))?,
        max_memory_bytes: usize::try_from(budget.max_memory_bytes)
            .map_err(|_| ServiceError::Query("query memory budget exceeds usize".into()))?,
        max_spill_bytes: usize::try_from(budget.max_spill_bytes)
            .map_err(|_| ServiceError::Query("query spill budget exceeds usize".into()))?,
        max_elapsed_ms: budget.max_elapsed_ms,
    })
}

fn public_query_analysis(
    analysis: &rrflow_ql::FusionAnalysis,
) -> Result<QueryExecutionAnalysisSnapshot> {
    let number = |value: usize, label: &str| {
        u64::try_from(value).map_err(|_| ServiceError::Query(format!("query {label} exceeds u64")))
    };
    Ok(QueryExecutionAnalysisSnapshot {
        engine: analysis.engine.clone(),
        provider_scans: number(analysis.provider_scans, "provider scans")?,
        input_rows: number(analysis.input_rows, "analysis input rows")?,
        input_batches: number(analysis.input_batches, "analysis input batches")?,
        input_memory_bytes: number(analysis.input_memory_bytes, "analysis input memory")?,
        output_batches: number(analysis.output_batches, "analysis output batches")?,
        projection_pushdown: analysis.projection_pushdown.clone(),
        filter_pushdown: analysis.filter_pushdown.clone(),
        limit_pushdown: analysis.limit_pushdown.clone(),
        physical_operators: number(analysis.physical_operators, "physical operators")?,
        peak_memory_bytes: number(analysis.peak_memory_bytes, "peak memory bytes")?,
        spill_count: number(analysis.spill_count, "spill count")?,
        spilled_bytes: number(analysis.spilled_bytes, "spilled bytes")?,
        spilled_rows: number(analysis.spilled_rows, "spilled rows")?,
        elapsed_micros: analysis.elapsed_micros,
    })
}
