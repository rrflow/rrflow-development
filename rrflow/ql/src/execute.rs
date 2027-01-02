use crate::catalog::{table_of, version_sources_for_sources};
use crate::physical::graph::{AdjacencyExpansion, TraversalPlan};
use crate::plan::{built_holds, counts_rows, read_authentication};
use crate::{
    execute_snapshot, highlight_offsets, index::index_artifact_name, rows_to_arrow_snapshot,
    ArrowReadStamp, Bm25Artifact, Bm25Config, Bm25Offset, BoundCondition, BoundFilter,
    BoundNearest, Error, Evaluation, FusionAnalysis, FusionBudget, IndexDefinition, IndexKind,
    IndexMaintenanceEvidence, LogicalOperator, PhysicalOperator, PhysicalPlan, Result,
    INDEX_ARTIFACT_CONTRACT_VERSION,
};
use crate::{BoundComputed, BoundExpression, StoredFunctions, HIDDEN_PREFIX};
use crate::{Join, OrderKey, Projection, Source, WalkStart};
use rrflow_core::result_identity::{self, ResultIdentityFamily, RESULT_IDENTITY_VERSION};
use rrflow_core::{
    Claim, GeoValue, RuntimeChange, RuntimeGeo, RuntimeMutation, RuntimeRecord, RuntimeRelation,
    RuntimeValue, SeriesValue,
};
use rrflow_kv::{
    CurrentTable, RuntimeReadBudget, RuntimeReadEvidence, RuntimeVersionedSource, StorageEngine,
};
use serde::de::{DeserializeSeed, IgnoredAny, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
use std::collections::BTreeMap;
use std::fmt;

mod answer;
mod artifact;
mod bm25;
mod budget;
mod config;
mod current_rows;
pub(crate) mod evidence;
mod expression;
mod hybrid;
mod nearest;
mod read_path;
mod rows;
mod run;
mod shape;

use answer::*;
use artifact::MaterializedIndex;
pub(crate) use bm25::*;
pub use budget::*;
use current_rows::*;
use expression::Evaluator;
pub use expression::MAX_STORED_CALLS;
use hybrid::*;
use nearest::*;
pub(crate) use read_path::moved_on;
use read_path::*;
pub(crate) use rows::*;
pub use run::*;
use shape::*;
