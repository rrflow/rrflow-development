//! rrflowQL syntax, deterministic binding, planning, and execution.
//!
//! The implementation begins from exact, typed semantic version ranges at one
//! authenticated read stamp. Immutable projections may compete only when the
//! bound query proves their source/schema coordinates and artifact digest;
//! DataFusion evaluates the resulting rows but never owns transactional state.

mod bm25;
#[cfg(feature = "execution")]
mod catalog;
mod error;
#[cfg(feature = "execution")]
mod execute;
#[cfg(feature = "execution")]
mod fusion;
#[cfg(feature = "execution")]
mod graphql;
#[cfg(feature = "execution")]
mod index;
#[cfg(feature = "execution")]
mod live;
mod mutation;
/// Native physical access operators. The module root file is planned for F-03.
#[cfg(feature = "execution")]
mod physical {
    pub(crate) mod graph;
}
#[cfg(feature = "execution")]
mod pipeline;
#[cfg(feature = "execution")]
mod plan;
#[cfg(feature = "execution")]
mod rank;
mod schema;
mod syntax;

pub use bm25::{
    highlight_offsets, Bm25Analyzer, Bm25Artifact, Bm25Config, Bm25Document, Bm25Hit,
    Bm25Identifiers, Bm25Offset, Bm25Posting, Bm25Stemmer, Bm25Tokenizer, TermMatch,
    BM25_ARTIFACT_CONTRACT_VERSION,
};
#[cfg(feature = "execution")]
pub use catalog::{Catalog, KeptTable, SchemaVersion, SourceWatermarks};
pub use error::{Error, Result};
#[cfg(feature = "execution")]
pub use execute::{
    execute, execute_with, ExecutionBudget, QueryBatch, QueryExecution, QueryRow, MAX_STORED_CALLS,
};
#[cfg(feature = "execution")]
pub use fusion::{execute_snapshot, Evaluation, FusionAnalysis, FusionBudget, AGGREGATE_IDENTITY};
#[cfg(feature = "execution")]
pub use graphql::{
    bind_graphql, derive_graphql_schema, lower_graphql, GraphqlFieldDefinition, GraphqlRequest,
    GraphqlSchema, GraphqlSourceDefinition, GraphqlSourceFamily, LoweredGraphqlQuery,
    GRAPHQL_ADAPTER_CONTRACT_VERSION, MAX_GRAPHQL_DOCUMENT_BYTES, MAX_GRAPHQL_VARIABLES,
};
#[cfg(feature = "execution")]
pub use index::{
    IndexAnalyticsArtifact, IndexArtifact, IndexArtifactPublication, IndexArtifactReference,
    IndexCatalogue, IndexCatalogueRepository, IndexCountGroup, IndexDefinition, IndexEntry,
    IndexKind, IndexMaintenanceEvidence, IndexMutationContext, IndexOperationReceipt,
    INDEX_ARTIFACT_CONTRACT_VERSION, INDEX_CATALOGUE_CONTRACT_VERSION,
};
#[cfg(feature = "execution")]
pub use live::{poll_live_query, LiveQueryBudget, LiveQueryDelta, LiveRowChange};
pub use mutation::{bind_writes, BoundWrite, WriteRefusal};
#[cfg(feature = "execution")]
pub use pipeline::{StampedQueryExecution, StampedQueryPipeline};
#[cfg(feature = "execution")]
pub use plan::{
    bind, plan, BoundCondition, BoundFilter, BoundIndexCandidate, BoundNearest, BoundNearestTarget,
    BoundQuery, CandidatePath, ExecutionContract, LogicalOperator, LogicalPlan, Parameters,
    PhysicalOperator, PhysicalPlan, PlanExplanation, QueryFieldTypes,
};
#[cfg(feature = "execution")]
pub use plan::{
    BoundCommitIndex, BoundCurrentRows, BoundFuse, CommitIndexProbe, CurrentCoverage,
    MAX_COMMIT_INDEX_TOP_K,
};
#[cfg(feature = "execution")]
pub use plan::{
    BoundComputed, BoundExpression, ScalarFunction, StoredFunctionSignature, StoredFunctions,
    HIDDEN_PREFIX,
};
#[cfg(feature = "execution")]
pub use rank::{reciprocal_rank, HYBRID_FIELDS};
#[cfg(feature = "execution")]
pub use rrflow_arrow::{
    record_batch_to_rows, rows_to_arrow_snapshot, rows_to_record_batch, ArrowReadStamp,
    ArrowSnapshot,
};
pub use schema::{parse_schema, schema_revision, schema_text};
pub use syntax::*;
