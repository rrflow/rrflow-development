//! One encoded semantic write plan for rrflowMX and rrflowKV.
//!
//! The plan is prepared against one captured storage snapshot. Preparation
//! validates logical state and encodes the complete semantic effect set,
//! including scope-bound versions, graph adjacency, index source deltas,
//! governed-function receipts, projection work, audit, and outcome state. It
//! cannot publish. The owning repository applies the plan to the same open
//! transaction and only that transaction's commit receipt makes its effects
//! authoritative.

use super::reader::{checked_key, get, get_json, read_sequence, values_for_scope, AccessRead};
use super::runtime_state::{current_accumulator, read_stamp_with, validate_read_stamp};
use super::{read_versioned, schema_at_read, RuntimeReadBudget, RuntimeVersionedSource};
use crate::keyspaces::{self, Space};
use crate::{Error, FunctionInvocationReceiptRecord, Result};
use rrflow_core::{
    projection_family, AuditEnvelope, ProjectionWork, ReadStamp, RuntimeChange, RuntimeCommit,
    RuntimeCommitOutcome, RuntimeDataSnapshot, RuntimeMutation, RuntimeRecord, RuntimeRef,
    RuntimeRelation, RuntimeSchemaRegistry,
};
use rrflow_tx::StorageTransaction;
use rrflow_tx::TransactionWriteSet;
use std::collections::{BTreeMap, BTreeSet};

mod conflicts;
pub(crate) use conflicts::FoldRead;
mod constraints;

#[cfg(test)]
#[path = "semantic_commit/constraint_tests.rs"]
mod constraint_tests;

mod effects;
mod plan;
mod retirements;
mod schema_check;
mod value_check;

use effects::*;
pub use plan::*;
use retirements::*;

#[cfg(test)]
mod tests;
