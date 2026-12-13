use crate::{
    execute_with, plan, BoundQuery, Catalog, Error, ExecutionBudget, Parameters, PhysicalPlan,
    Query, QueryExecution, Result, StoredFunctions,
};
use rrflow_core::ReadStamp;
use rrflow_kv::{RuntimeReadBudget, RuntimeReadEvidence, StorageEngine};

#[path = "pipeline/evidence.rs"]
mod evidence;
mod subquery;

/// One provider-neutral rrflowQL pipeline bound to a caller-owned read stamp.
///
/// The caller decides when the read coordinate is captured. Every catalogue,
/// bound query, physical plan, and execution produced here must retain that
/// coordinate, including when observability writes advance the live head.
pub struct StampedQueryPipeline<'a, E: StorageEngine> {
    engine: &'a E,
    read: ReadStamp,
    /// The engine's function catalogue, for a query that calls `fn:name(...)`.
    functions: Option<&'a dyn StoredFunctions>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StampedQueryExecution {
    pub bound: BoundQuery,
    pub plan: PhysicalPlan,
    pub execution: QueryExecution,
}

impl<'a, E: StorageEngine> StampedQueryPipeline<'a, E> {
    pub fn new(engine: &'a E, read: ReadStamp) -> Result<Self> {
        read.validate()
            .map_err(|error| Error::Integrity(error.to_string()))?;
        Ok(Self {
            engine,
            read,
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
        let mut holds_subquery = false;
        query.subqueries(&mut |_| holds_subquery = true);
        if !holds_subquery {
            return self.bind_resolved(query, parameters, budget);
        }
        let (resolved, used) = self.resolve_subqueries(query, parameters, budget)?;
        let mut outer = budget.clone();
        outer.max_storage_keys = evidence::remaining(budget.max_storage_keys, used.keys_examined)?;
        let (bound, captured) = self.bind_resolved(&resolved, parameters, &outer)?;
        Ok((
            bound,
            evidence::combine(used, captured, budget.max_storage_keys)?,
        ))
    }

    fn bind_resolved(
        &self,
        query: &Query,
        parameters: &Parameters,
        budget: &ExecutionBudget,
    ) -> Result<(BoundQuery, RuntimeReadEvidence)> {
        let catalog = Catalog::capture_for_sources_at(
            self.engine,
            self.read.clone(),
            &[],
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
                self.engine,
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
        let execution = execute_with(self.engine, physical, budget, self.functions)?;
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
        if bound.read != self.read {
            return Err(Error::Integrity(
                "bound query does not retain the pipeline read stamp".into(),
            ));
        }
        Ok(())
    }

    fn require_plan_read(&self, physical: &PhysicalPlan) -> Result<()> {
        physical.verify()?;
        if physical.logical.read != self.read
            || physical.explanation.contract.read_manifest != self.read.manifest_id
        {
            return Err(Error::Integrity(
                "physical plan does not retain the pipeline read stamp".into(),
            ));
        }
        Ok(())
    }
}
