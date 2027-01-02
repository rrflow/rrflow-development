use crate::catalog::{normalize_version_sources, version_sources_for_sources};
use crate::{Catalog, Error, IndexKind, Result};
use crate::{
    ComparisonOperator, Condition, CursorExpr, Filter, Join, OrderKey, Projection, Query, Source,
    TimeExpr, ValueExpr, WalkStart, QUERY_CONTRACT_VERSION,
};
use rrflow_core::{
    digest, ProjectionId, ProjectionState, ReadStamp, RuntimeLogicalModel, RuntimeSchemaRegistry,
    RuntimeType, RuntimeValue, RuntimeValueType,
};
use rrflow_kv::RuntimeVersionedSource;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod binding;
mod commit_index;
mod current_rows;
mod expression;
mod fields;
mod planner;
mod sources;
mod types;

pub use binding::*;
pub use commit_index::*;
pub use current_rows::*;
pub use expression::*;
pub(crate) use fields::*;
pub use planner::*;
use sources::*;
pub use types::*;
