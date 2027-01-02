//! The versioned in-memory map.

use crate::error::{Error, Result};
use std::collections::BTreeMap;
use std::ops::Bound::{Excluded, Included};
use std::sync::{Mutex, MutexGuard};

#[cfg(test)]
mod tests;

/// One staged change: a key and its new value, or `None` to delete the key.
pub type Write = (Vec<u8>, Option<Vec<u8>>);

/// The sequences a publish assigned, one per write, in the order given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Published {
    pub first_sequence: u64,
    pub last_sequence: u64,
}

/// rrflowMX: a process-local store that keeps every version of every key.
///
/// Versions are never removed, so memory grows with the number of writes. The
/// store is the reference side of the storage conformance differentials and
/// the working state of a process that needs no persistence.
#[derive(Debug, Default)]
pub struct RrflowMxStore {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    sequence: u64,
    versions: BTreeMap<Vec<u8>, Vec<Version>>,
}

#[derive(Debug)]
struct Version {
    sequence: u64,
    value: Option<Vec<u8>>,
}

fn visible(versions: &[Version], snapshot_sequence: u64) -> Option<&Vec<u8>> {
    versions
        .iter()
        .rev()
        .find(|version| version.sequence <= snapshot_sequence)
        .and_then(|version| version.value.as_ref())
}

impl RrflowMxStore {
    pub fn new() -> Self {
        Self::default()
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().expect("rrflowMX store mutex")
    }

    /// The sequence of the newest published write; zero for an empty store.
    pub fn sequence(&self) -> u64 {
        self.lock().sequence
    }

    /// The value `key` held at `snapshot_sequence`.
    pub fn get(&self, key: &[u8], snapshot_sequence: u64) -> Option<Vec<u8>> {
        self.lock()
            .versions
            .get(key)
            .and_then(|versions| visible(versions, snapshot_sequence))
            .cloned()
    }

    /// The first `limit` keys in `[start, end)` that held a value at
    /// `snapshot_sequence`.
    pub fn scan(
        &self,
        start: &[u8],
        end: &[u8],
        limit: usize,
        snapshot_sequence: u64,
    ) -> BTreeMap<Vec<u8>, Vec<u8>> {
        self.lock()
            .versions
            .range::<[u8], _>((Included(start), Excluded(end)))
            .filter_map(|(key, versions)| {
                visible(versions, snapshot_sequence).map(|value| (key.clone(), value.clone()))
            })
            .take(limit)
            .collect()
    }

    /// Publishes `writes` as one atomic step, or nothing.
    ///
    /// Refused with [`Error::Conflict`] when any key in `writes` was changed
    /// after `snapshot_sequence`. An empty write set publishes nothing and
    /// returns `None`.
    pub fn publish(&self, snapshot_sequence: u64, writes: Vec<Write>) -> Result<Option<Published>> {
        if writes.is_empty() {
            return Ok(None);
        }
        let mut inner = self.lock();
        for (key, _) in &writes {
            let newest = inner
                .versions
                .get(key)
                .and_then(|versions| versions.last())
                .map(|version| version.sequence);
            if let Some(conflicting_sequence) =
                newest.filter(|sequence| *sequence > snapshot_sequence)
            {
                return Err(Error::Conflict {
                    snapshot_sequence,
                    conflicting_sequence,
                });
            }
        }
        let count = u64::try_from(writes.len()).map_err(|_| Error::SequenceOverflow)?;
        let first_sequence = inner
            .sequence
            .checked_add(1)
            .ok_or(Error::SequenceOverflow)?;
        let last_sequence = inner
            .sequence
            .checked_add(count)
            .ok_or(Error::SequenceOverflow)?;
        for (sequence, (key, value)) in (first_sequence..=last_sequence).zip(writes) {
            inner
                .versions
                .entry(key)
                .or_default()
                .push(Version { sequence, value });
        }
        inner.sequence = last_sequence;
        Ok(Some(Published {
            first_sequence,
            last_sequence,
        }))
    }
}
