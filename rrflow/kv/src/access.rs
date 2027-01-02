//! Canonical encoded access paths shared by semantic repositories.
//!
//! This boundary owns physical key selection, stamped reads, and preparation
//! of canonical semantic write plans. It does not authenticate,
//! authorize, select a storage profile, or publish a transaction.

mod function;
mod index;
pub(crate) mod lexical_index;
mod proof_nodes;
pub(crate) mod reader;
mod referential;
pub(crate) mod runtime_state;
mod semantic_commit;
mod table_statistics;
mod vector;
mod versioned_read;

pub(crate) use function::{
    encode_function_invocation_receipts, put_standalone_function_receipt, validate_coordinate,
};
pub use function::{
    FunctionArtifactMediaTypeRecord, FunctionArtifactRecord, FunctionCatalogueHeadRecord,
    FunctionCatalogueMembershipRecord, FunctionCataloguePublication, FunctionCatalogueSnapshot,
    FunctionDefinitionRecord, FunctionInvocationReceiptRecord, TransactionFunctionBindingRecord,
    FUNCTION_CATALOGUE_STATE_FORMAT_VERSION, FUNCTION_INVOCATION_RECEIPT_FORMAT_VERSION,
};
pub(crate) use index::{
    backfill_index_page, commit_binding, encode_record_index_effects, has_index_bindings,
    index_source_deltas, lexical_binding, prospective_index_binding, restore_index_commit_bindings,
    scalar_lookup, synchronize_index_commit_bindings,
};
pub use index::{
    IndexCommitBindingDefinition, IndexCommitBindingKind, IndexSourceDelta, IndexSourceRow,
    INDEX_COMMIT_BINDING_CONTRACT_VERSION, INDEX_SOURCE_DELTA_CONTRACT_VERSION,
};
pub use lexical_index::{IndexLookup, LexicalHit, LexicalQuery, LexicalSearch};
pub(crate) use referential::relation_actions;
pub use semantic_commit::SemanticCommitPlan;
pub(crate) use semantic_commit::{prepare_semantic_commit, FoldRead};
pub(crate) use table_statistics::{
    encode_table_statistics, recount_table, scope_table_statistics, table_statistics,
    CommitTransitions, Transition,
};
pub use table_statistics::{CurrentTable, TableRecount, TableStatistics};
pub(crate) use vector::{
    encode_vector_retirement, encode_vector_source_effects, encode_vector_version,
    RuntimeVectorHead,
};
pub use vector::{
    VectorSourceAddress, VectorSourceDelta, VectorSourceVersion,
    VECTOR_SOURCE_DELTA_CONTRACT_VERSION,
};
pub(crate) use versioned_read::{
    read_vector_deltas, read_versioned, read_versioned_expanding, read_versioned_with_table,
    read_versioned_with_tables, schema_at_read,
};
pub use versioned_read::{
    CurrentRow, CurrentRows, CurrentScan, RuntimeAdjacencyDirection, RuntimeReadAccessPath,
    RuntimeReadBudget, RuntimeReadEvidence, RuntimeReadPathEvidence, RuntimeVectorDeltaRead,
    RuntimeVersionedRead, RuntimeVersionedSource, RUNTIME_VERSIONED_READ_CONTRACT_VERSION,
};
