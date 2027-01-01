//! The transaction over rrflowMX. Nothing written through it survives the process.

use crate::error::Error;
use crate::transaction::{
    Durability, Rows, StorageTransaction, TransactionCommit, TransactionRollback,
};
use crate::write_set::{validate_range, validate_read_key, TransactionWriteSet};
use rrflow_mx::RrflowMxStore;
use std::ops::Bound::{Excluded, Included};

#[cfg(test)]
mod tests;

const TARGET: &str = "rrflow_tx::transaction";

/// A snapshot transaction over one [`RrflowMxStore`].
pub struct MxTransaction<'a> {
    store: &'a RrflowMxStore,
    snapshot_sequence: u64,
    writes: TransactionWriteSet,
}

impl<'a> MxTransaction<'a> {
    /// Opens a transaction at the store's newest sequence.
    pub fn begin(store: &'a RrflowMxStore) -> Self {
        let snapshot_sequence = store.sequence();
        tracing::debug!(
            target: TARGET,
            storage_profile = "rrflow_mx",
            snapshot_sequence,
            outcome = "begun",
            "storage transaction began"
        );
        Self {
            store,
            snapshot_sequence,
            writes: TransactionWriteSet::default(),
        }
    }
}

impl<E: From<Error>> StorageTransaction<E> for MxTransaction<'_> {
    fn snapshot_sequence(&self) -> u64 {
        self.snapshot_sequence
    }

    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, E> {
        validate_read_key(key)?;
        if let Some(value) = self.writes.get(key) {
            return Ok(value.map(<[u8]>::to_vec));
        }
        Ok(self.store.get(key, self.snapshot_sequence))
    }

    fn scan(&self, start: &[u8], end: &[u8], limit: usize) -> Result<Rows, E> {
        validate_range(start, end, limit)?;
        let staged = || {
            self.writes
                .mutations()
                .range::<[u8], _>((Included(start), Excluded(end)))
        };
        // Each staged write can hide one stored row, so as many more are read.
        let stored = limit.saturating_add(staged().count());
        let mut visible = self.store.scan(start, end, stored, self.snapshot_sequence);
        for (key, value) in staged() {
            match value {
                Some(value) => {
                    visible.insert(key.clone(), value.clone());
                }
                None => {
                    visible.remove(key.as_slice());
                }
            }
        }
        Ok(visible.into_iter().take(limit).collect())
    }

    fn contains_key(&self, key: &[u8]) -> Result<bool, E> {
        Ok(StorageTransaction::<E>::get(self, key)?.is_some())
    }

    fn size_of(&self, key: &[u8]) -> Result<Option<u64>, E> {
        Ok(StorageTransaction::<E>::get(self, key)?.map(|value| value.len() as u64))
    }

    fn scan_reverse(&self, start: &[u8], end: &[u8], limit: usize) -> Result<Rows, E> {
        // The reference answer: every visible row of the range, read backward.
        let mut rows = StorageTransaction::<E>::scan(self, start, end, usize::MAX)?;
        rows.reverse();
        rows.truncate(limit);
        Ok(rows)
    }

    fn put(&mut self, key: Vec<u8>, value: Vec<u8>) -> Result<(), E> {
        Ok(self.writes.put(key, value)?)
    }

    fn delete(&mut self, key: Vec<u8>) -> Result<(), E> {
        Ok(self.writes.delete(key)?)
    }

    fn measure_only(&mut self) -> Result<(), E> {
        Ok(self.writes.measure_only()?)
    }

    fn staged_encoded_bytes(&self) -> usize {
        self.writes.encoded_len()
    }

    fn is_measuring(&self) -> bool {
        self.writes.is_measuring()
    }

    fn commit(self: Box<Self>, _durability: Durability) -> Result<TransactionCommit, E> {
        if self.writes.is_measuring() {
            return Err(Error::MeasuringCommit.into());
        }
        let Self {
            store,
            snapshot_sequence,
            writes,
        } = *self;
        let mutation_count = writes.len();
        if mutation_count == 0 {
            tracing::debug!(
                target: TARGET,
                storage_profile = "rrflow_mx",
                snapshot_sequence,
                mutation_count,
                outcome = "read_only",
                "storage transaction committed without a write"
            );
            return Ok(TransactionCommit {
                snapshot_sequence,
                mutation_count,
                first_sequence: None,
                last_sequence: None,
            });
        }
        let staged = writes
            .into_batch()?
            .into_operations()
            .into_iter()
            .map(|operation| match operation {
                rrflow_lsm::Mutation::Put { key, value } => (key, Some(value)),
                rrflow_lsm::Mutation::Delete { key } => (key, None),
            })
            .collect();
        let published = match store.publish(snapshot_sequence, staged) {
            Ok(published) => published.expect("a non-empty write set publishes"),
            Err(error) => {
                if let rrflow_mx::Error::Conflict {
                    conflicting_sequence,
                    ..
                } = error
                {
                    tracing::warn!(
                        target: TARGET,
                        storage_profile = "rrflow_mx",
                        snapshot_sequence,
                        conflicting_sequence,
                        mutation_count,
                        outcome = "conflict",
                        "storage transaction commit denied"
                    );
                }
                return Err(Error::from(error).into());
            }
        };
        tracing::debug!(
            target: TARGET,
            storage_profile = "rrflow_mx",
            snapshot_sequence,
            mutation_count,
            first_sequence = published.first_sequence,
            last_sequence = published.last_sequence,
            outcome = "committed",
            "storage transaction committed"
        );
        Ok(TransactionCommit {
            snapshot_sequence,
            mutation_count,
            first_sequence: Some(published.first_sequence),
            last_sequence: Some(published.last_sequence),
        })
    }

    fn rollback(self: Box<Self>) -> Result<TransactionRollback, E> {
        let outcome = TransactionRollback {
            snapshot_sequence: self.snapshot_sequence,
            discarded_mutations: self.writes.len(),
        };
        tracing::debug!(
            target: TARGET,
            storage_profile = "rrflow_mx",
            snapshot_sequence = outcome.snapshot_sequence,
            discarded_mutations = outcome.discarded_mutations,
            outcome = "rolled_back",
            "storage transaction rolled back"
        );
        Ok(outcome)
    }
}
