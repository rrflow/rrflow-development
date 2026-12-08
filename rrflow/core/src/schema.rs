//! One persisted catalogue and schema contract for every logical runtime model.

use crate::{Error, Result, RuntimeType, RuntimeValue};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod organisation;
mod registry;
mod types;
mod validation;

pub use organisation::*;
pub use registry::*;
pub use types::*;
use validation::*;
pub use validation::{require_table, RuntimeMutationFamily};

#[cfg(test)]
mod tests;
