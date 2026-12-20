//! Digest-verified local backup catalogue over retained logical archives.
//!
//! Every digest here detects changed bytes. None authenticates a producer:
//! the catalogue shares the engram's filesystem trust domain, so a keyed
//! authenticator would be stored beside the key it protects. Operations that
//! read a catalogue say "verify", never "authenticate".

use crate::archive::{
    control_family_covers, control_family_of, export_logical_archive, inspect_control_archive,
    inspect_logical_archive, read_control_archive,
    restore_logical_archive_to_new_root_with_options, validate_control_families,
    ControlArchiveInventory, LogicalArchiveInventory, LogicalRestoreReport,
    CONTROL_ARCHIVE_VERSION,
};
use crate::archive::{ControlArchiveWriter, CATALOGUE_CONTROL_FAMILIES};
use rrflow_core::digest;
use rrflow_core::{ObjectReference, RuntimeMutation, ScopeId};
use rrflow_kv::filesystem::{AnchorInput, AnchoredPath, OpenOptions};
use rrflow_kv::{
    ControlTransition, Error, ImmutableObjectStore, LocalObjectStore, Result, RrflowKvStore,
    StorageEngine,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::{Component, Path};
use std::sync::atomic::{AtomicU64, Ordering};

mod catalogue;
mod catalogues;
mod control_journal;
mod create;
mod object_payloads;
mod persistence;
mod restore;
mod retention;
mod types;
mod validation;

pub use catalogue::*;
use catalogues::*;
use control_journal::*;
pub use create::*;
use object_payloads::*;
use persistence::*;
pub use restore::*;
use retention::*;
pub use types::*;
use validation::*;

#[cfg(test)]
mod capture_tests;

#[cfg(test)]
mod tests;
