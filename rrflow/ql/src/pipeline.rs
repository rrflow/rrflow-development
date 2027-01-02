use crate::execute::{evidence, moved_on};
use crate::{
    execute_with, plan, BoundQuery, Catalog, Error, ExecutionBudget, Parameters, PhysicalPlan,
    Query, QueryExecution, Result, StoredFunctions, TimeExpr,
};
use rrflow_core::{ReadStamp, ScopeId};
use rrflow_kv::{Repositories, RuntimeReadBudget, RuntimeReadEvidence, SnapshotStore};
use std::borrow::Cow;

mod subquery;

/// One provider-neutral rrflowQL pipeline over a store as its caller
/// captured it.
///
/// The caller decides when the store is captured. Every catalogue, bound
/// query, physical plan, and execution produced here reads that capture, so
/// writers that go on meanwhile change neither which rows a statement finds
/// nor whether the newest state still answers it.
pub struct StampedQueryPipeline<'a, 's> {
    store: &'a SnapshotStore<'s>,
    read: ReadStamp,
    /// What `NOW` is for every statement of this pipeline, in the unit of the
    /// project's valid times.
    now: u64,
    /// The engine's function catalogue, for a query that calls `fn:name(...)`.
    functions: Option<&'a dyn StoredFunctions>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StampedQueryExecution {
    pub bound: BoundQuery,
    pub plan: PhysicalPlan,
    pub execution: QueryExecution,
}

impl<'a, 's> StampedQueryPipeline<'a, 's> {
    /// Reads `scope` at the newest commit of `store`. `now` is read from the
    /// caller's clock after the capture: a row that was committed before the
    /// capture then starts no later than it.
    pub fn new(store: &'a SnapshotStore<'s>, scope: &ScopeId, now: u64) -> Result<Self> {
        Ok(Self {
            store,
            read: store.runtime().read_stamp(scope)?,
            now,
            functions: None,
        })
    }

    /// Lets queries on this pipeline call the stored functions `functions` holds.
    pub fn with_functions(mut self, functions: &'a dyn StoredFunctions) -> Self {
        self.functions = Some(functions);
        self
    }

    pub fn read(&self) -> &ReadStamp {
        &self.read
    }

    pub fn bind(
        &self,
        query: &Query,
        parameters: &Parameters,
        budget: &ExecutionBudget,
    ) -> Result<BoundQuery> {
        self.bind_with_evidence(query, parameters, budget)
            .map(|(bound, _)| bound)
    }

    /// Binds a query after running the subqueries it holds: each is replaced
    /// by the values it returned at this pipeline's read stamp.
    fn bind_with_evidence(
        &self,
        query: &Query,
        parameters: &Parameters,
        budget: &ExecutionBudget,
    ) -> Result<(BoundQuery, RuntimeReadEvidence)> {
        let query = self.timed(query);
        let mut holds_subquery = false;
        query.subqueries(&mut |_| holds_subquery = true);
        if !holds_subquery {
            return self.bind_resolved(&query, parameters, budget);
        }
        let (resolved, used) = self.resolve_subqueries(&query, parameters, budget)?;
        let mut outer = budget.clone();
        outer.max_storage_keys = evidence::remaining(budget.max_storage_keys, used.keys_examined)?;
        let (bound, captured) = self.bind_resolved(&resolved, parameters, &outer)?;
        Ok((
            bound,
            evidence::combine(used, captured, budget.max_storage_keys)?,
        ))
    }

    /// `query` with this pipeline's time in the place of `NOW`.
    fn timed<'q>(&self, query: &'q Query) -> Cow<'q, Query> {
        if query.temporal.valid_at != TimeExpr::Now {
            return Cow::Borrowed(query);
        }
        let mut timed = query.clone();
        timed.temporal.valid_at = TimeExpr::Literal(self.now);
        Cow::Owned(timed)
    }

    fn bind_resolved(
        &self,
        query: &Query,
        parameters: &Parameters,
        budget: &ExecutionBudget,
    ) -> Result<(BoundQuery, RuntimeReadEvidence)> {
        let catalog = Catalog::capture_for_statement(
            self.store,
            self.read.clone(),
            query,
            RuntimeReadBudget::new(budget.max_storage_keys)?,
        )?;
        let (candidate, required) =
            crate::plan::prepare_binding(query, parameters, &catalog, self.functions)?;
        let (bound, captured) = if catalog.covers_version_sources(&required) {
            (candidate, catalog.read_evidence)
        } else {
            let remaining =
                evidence::remaining(budget.max_storage_keys, catalog.read_evidence.keys_examined)?;
            let full = Catalog::capture_for_query_at(
                self.store,
                self.read.clone(),
                query,
                RuntimeReadBudget::new(remaining)?,
            )?;
            let (bound, required) =
                crate::plan::prepare_binding(query, parameters, &full, self.functions)?;
            full.require_version_sources(&required)?;
            let captured = evidence::combine(
                catalog.read_evidence,
                full.read_evidence,
                budget.max_storage_keys,
            )?;
            (bound, captured)
        };
        self.require_bound_read(&bound)?;
        Ok((bound, captured))
    }

    pub fn plan(&self, bound: &BoundQuery) -> Result<PhysicalPlan> {
        self.require_bound_read(bound)?;
        let physical = plan(bound)?;
        self.require_plan_read(&physical)?;
        Ok(physical)
    }

    pub fn execute(
        &self,
        physical: &PhysicalPlan,
        budget: &ExecutionBudget,
    ) -> Result<QueryExecution> {
        self.require_plan_read(physical)?;
        let execution = execute_with(self.store, physical, budget, self.functions)?;
        let contract = &physical.explanation.contract;
        if execution.plan_digest != physical.digest
            || execution.read_manifest != self.read.manifest_id
            || execution.valid_at != contract.valid_at
            || execution.known_at_cursor != contract.known_at_cursor
        {
            return Err(Error::Integrity(
                "query execution changed its stamped plan coordinate".into(),
            ));
        }
        Ok(execution)
    }

    pub fn run(
        &self,
        query: &Query,
        parameters: &Parameters,
        budget: &ExecutionBudget,
    ) -> Result<StampedQueryExecution> {
        let (bound, captured) = self.bind_with_evidence(query, parameters, budget)?;
        let plan = self.plan(&bound)?;
        let mut execution_budget = budget.clone();
        execution_budget.max_storage_keys =
            evidence::remaining(budget.max_storage_keys, captured.keys_examined)?;
        let mut execution = self.execute(&plan, &execution_budget)?;
        execution.read_evidence =
            evidence::combine(captured, execution.read_evidence, budget.max_storage_keys)?;
        Ok(StampedQueryExecution {
            bound,
            plan,
            execution,
        })
    }

    fn require_bound_read(&self, bound: &BoundQuery) -> Result<()> {
        self.require_read(&bound.read, "bound query")
    }

    fn require_plan_read(&self, physical: &PhysicalPlan) -> Result<()> {
        physical.verify()?;
        self.require_read(&physical.logical.read, "physical plan")?;
        if physical.explanation.contract.read_manifest != self.read.manifest_id {
            return Err(Error::Integrity(
                "physical plan does not retain the pipeline read stamp".into(),
            ));
        }
        Ok(())
    }

    /// What was bound or planned at another commit of this project is out of
    /// date; anything else that differs is not what this pipeline made.
    fn require_read(&self, read: &ReadStamp, what: &str) -> Result<()> {
        if read == &self.read {
            return Ok(());
        }
        if read.scope == self.read.scope && read.commit_cursor != self.read.commit_cursor {
            return Err(moved_on());
        }
        Err(Error::Integrity(format!(
            "{what} does not retain the pipeline read stamp"
        )))
    }
}
