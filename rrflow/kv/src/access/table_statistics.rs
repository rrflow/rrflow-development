//! What commits keep about each record table and each relation kind: how many
//! rows and bytes its current copies hold, and from which valid time on those
//! copies decide what is visible.
//!
//! A current copy is the last change of its identity, and of the changes that
//! have started the one written last decides. So from the newest retirement
//! on, an identity without a copy is not visible. From the newest start on,
//! every copy has started. From the newest end on, no copy with an end is
//! left. Each of the three is an upper bound: it rises with a change, and
//! falls only when no copy that could hold it is left.

use super::reader::{get_json, scan_space, AccessRead};
use super::semantic_commit::SemanticCommitPlan;
use crate::key_codec::KeyCodec;
use crate::keyspaces::{self, Space};
use crate::{Error, Result};
use rrflow_core::{
    RuntimeCommit, RuntimeLogicalModel, RuntimeMutation, RuntimeRecord, RuntimeRef,
    RuntimeRelation, RuntimeType, ScopeId,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod recount;
mod transition;

pub(crate) use recount::recount_table;
pub use recount::TableRecount;
use transition::LastChange;
pub(crate) use transition::{CommitTransitions, Transition};

/// A table whose current copies are kept: the records or the relations of one
/// kind.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurrentTable {
    Records(RuntimeType),
    Relations(RuntimeType),
}

impl CurrentTable {
    /// The table of `kind` under its declared model, when its current copies
    /// are kept this way.
    pub fn of(model: RuntimeLogicalModel, kind: RuntimeType) -> Option<Self> {
        if model.is_record_like() {
            return Some(Self::Records(kind));
        }
        (model == RuntimeLogicalModel::GraphRelation).then_some(Self::Relations(kind))
    }

    pub fn kind(&self) -> &RuntimeType {
        match self {
            Self::Records(kind) | Self::Relations(kind) => kind,
        }
    }

    /// Where the table keeps its current copies.
    pub(crate) const fn copies(&self) -> Space {
        match self {
            Self::Records(_) => keyspaces::RUNTIME_RECORDS,
            Self::Relations(_) => keyspaces::RUNTIME_RELATIONS,
        }
    }

    /// Where the table keeps every version.
    pub(crate) const fn versions(&self) -> Space {
        match self {
            Self::Records(_) => keyspaces::RUNTIME_RECORD_VERSIONS,
            Self::Relations(_) => keyspaces::RUNTIME_RELATION_VERSIONS,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableStatistics {
    /// Current copies without an end.
    pub rows: u64,
    /// Every current copy.
    pub copies: u64,
    /// Bytes stored for those copies.
    pub bytes: u64,
    /// Not before the start of any copy.
    pub newest_start: u64,
    /// Not before the end of any copy.
    pub newest_end: u64,
    /// Not before the retirement of any identity without a copy.
    pub newest_retirement: u64,
    /// The cursor of the table's last change.
    pub changed_at: u64,
}

impl TableStatistics {
    /// The valid time from which an identity without a copy is not visible. A
    /// copy that starts later than the asked time still needs its history.
    pub fn complete_from(&self) -> u64 {
        self.newest_retirement
    }

    /// The valid time from which every copy is the visible version of its
    /// identity until its end.
    pub fn settled_from(&self) -> u64 {
        self.newest_start.max(self.newest_retirement)
    }

    /// The valid time from which exactly the copies without an end are
    /// visible, which is what `rows` counts.
    pub fn exact_from(&self) -> u64 {
        self.settled_from().max(self.newest_end)
    }

    fn add(&mut self, copy: HeldCopy) -> Result<()> {
        self.copies = add(self.copies, 1)?;
        self.bytes = add(self.bytes, copy.bytes)?;
        self.newest_start = self.newest_start.max(copy.valid_from);
        match copy.valid_to {
            Some(end) => self.newest_end = self.newest_end.max(end),
            None => self.rows = add(self.rows, 1)?,
        }
        Ok(())
    }

    fn remove(&mut self, copy: HeldCopy) -> Result<()> {
        self.copies = subtract(self.copies, 1)?;
        self.bytes = subtract(self.bytes, copy.bytes)?;
        if copy.valid_to.is_none() {
            self.rows = subtract(self.rows, 1)?;
        }
        Ok(())
    }

    /// Drops a time that no copy can hold any more.
    fn settle(&mut self) {
        if self.copies == 0 {
            self.newest_start = 0;
        }
        if self.copies == self.rows {
            self.newest_end = 0;
        }
    }
}

/// A current copy as far as its table's statistics go.
#[derive(Debug, Clone, Copy)]
struct HeldCopy {
    bytes: u64,
    valid_from: u64,
    valid_to: Option<u64>,
}

/// A record or a relation: what has a current copy with an interval.
trait Copied {
    fn interval(&self) -> (u64, Option<u64>);

    fn held(&self, bytes: u64) -> HeldCopy {
        let (valid_from, valid_to) = self.interval();
        HeldCopy {
            bytes,
            valid_from,
            valid_to,
        }
    }
}

impl Copied for RuntimeRecord {
    fn interval(&self) -> (u64, Option<u64>) {
        (self.valid_from, self.valid_to)
    }
}

impl Copied for RuntimeRelation {
    fn interval(&self) -> (u64, Option<u64>) {
        (self.valid_from, self.valid_to)
    }
}

fn add(left: u64, right: u64) -> Result<u64> {
    left.checked_add(right).ok_or(Error::SequenceOverflow)
}

fn subtract(left: u64, right: u64) -> Result<u64> {
    left.checked_sub(right).ok_or_else(|| {
        Error::Substrate("a table's kept statistics are smaller than its current copies".into())
    })
}

/// What commits kept about `table`: nothing counted when nothing was ever
/// written to it.
pub(crate) fn table_statistics(
    reader: &(impl AccessRead + ?Sized),
    scope: &ScopeId,
    table: &CurrentTable,
) -> Result<TableStatistics> {
    kept(reader, scope, table.copies(), table.kind())
}

fn kept(
    reader: &(impl AccessRead + ?Sized),
    scope: &ScopeId,
    copies: Space,
    kind: &RuntimeType,
) -> Result<TableStatistics> {
    Ok(get_json(
        reader,
        keyspaces::RUNTIME_TABLE_STATISTICS,
        &keyspaces::runtime_table_statistics_key(scope, copies, kind),
    )?
    .unwrap_or_default())
}

/// Every table of a scope that anything was ever written to, with what
/// commits kept about it.
pub(crate) fn scope_table_statistics(
    reader: &(impl AccessRead + ?Sized),
    scope: &ScopeId,
) -> Result<BTreeMap<CurrentTable, TableStatistics>> {
    scan_space(
        reader,
        keyspaces::RUNTIME_TABLE_STATISTICS,
        &keyspaces::runtime_scope_prefix(keyspaces::RUNTIME_TABLE_STATISTICS, scope),
    )?
    .into_iter()
    .map(|(key, bytes)| {
        Ok((
            keyspaces::parse_runtime_table_statistics_key(KeyCodec, &key)?,
            serde_json::from_slice(&bytes)?,
        ))
    })
    .collect()
}

/// Writes what the commit leaves of each table it changes. The bytes of a new
/// copy are the ones the plan stores.
pub(crate) fn encode_table_statistics(
    reader: &(impl AccessRead + ?Sized),
    plan: &mut SemanticCommitPlan,
    scope: &ScopeId,
    transitions: &CommitTransitions<'_>,
) -> Result<()> {
    encode_family(
        reader,
        plan,
        scope,
        keyspaces::RUNTIME_RECORDS,
        &transitions.records,
    )?;
    encode_family(
        reader,
        plan,
        scope,
        keyspaces::RUNTIME_RELATIONS,
        &transitions.relations,
    )
}

fn encode_family<T: Copied>(
    reader: &(impl AccessRead + ?Sized),
    plan: &mut SemanticCommitPlan,
    scope: &ScopeId,
    copies: Space,
    transitions: &BTreeMap<RuntimeRef, Transition<'_, T>>,
) -> Result<()> {
    let mut changed = BTreeMap::<&RuntimeType, TableStatistics>::new();
    for (reference, transition) in transitions {
        let statistics = match changed.entry(&reference.kind) {
            std::collections::btree_map::Entry::Occupied(entry) => entry.into_mut(),
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(kept(reader, scope, copies, &reference.kind)?)
            }
        };
        if let Some(before) = &transition.before {
            statistics.remove(before.held(transition.before_bytes))?;
        }
        match transition.last {
            LastChange::Written(copy) => {
                let key = keyspaces::runtime_identity_key(copies, scope, reference);
                let stored = plan.staged(&key).ok_or_else(|| {
                    Error::Substrate("a commit counts a current copy it does not store".into())
                })?;
                statistics.add(copy.held(stored.len() as u64))?;
            }
            LastChange::Retired(at) => {
                statistics.newest_retirement = statistics.newest_retirement.max(at);
            }
        }
        statistics.changed_at = statistics.changed_at.max(transition.source_cursor);
    }
    for (kind, mut statistics) in changed {
        statistics.settle();
        plan.put_json(
            keyspaces::RUNTIME_TABLE_STATISTICS,
            &keyspaces::runtime_table_statistics_key(scope, copies, kind),
            &statistics,
        )?;
    }
    Ok(())
}
