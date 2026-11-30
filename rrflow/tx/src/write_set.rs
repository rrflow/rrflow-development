//! The writes a transaction has staged, sized as the persistent format sizes them.

use crate::error::{Error, Result};
use rrflow_lsm::{Mutation, WriteBatch, WriteBatchSize};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

/// Refuses a key the persistent format cannot store.
pub fn validate_read_key(key: &[u8]) -> Result<()> {
    Mutation::Delete { key: key.to_vec() }
        .validate()
        .map_err(Error::from)
}

/// Refuses a range that is empty or asks for no rows.
pub fn validate_range(start: &[u8], end: &[u8], limit: usize) -> Result<()> {
    if start >= end {
        return Err(Error::EmptyRange);
    }
    if limit == 0 {
        return Err(Error::ZeroLimit);
    }
    Ok(())
}

/// Puts and deletes staged by one transaction, last write per key wins, with
/// the running size of the write batch they would encode to.
#[derive(Debug, Default)]
pub struct TransactionWriteSet {
    writes: BTreeMap<Vec<u8>, Option<Vec<u8>>>,
    write_size: WriteBatchSize,
    measuring: bool,
}

impl TransactionWriteSet {
    pub fn len(&self) -> usize {
        self.writes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.writes.is_empty()
    }

    /// The staged value of `key`: `Some(None)` for a staged delete, `None`
    /// when nothing is staged for it.
    pub fn get(&self, key: &[u8]) -> Option<Option<&[u8]>> {
        self.writes.get(key).map(|value| value.as_deref())
    }

    pub fn measure_only(&mut self) -> Result<()> {
        if !self.writes.is_empty() {
            return Err(Error::MeasuringAfterWrite);
        }
        self.measuring = true;
        Ok(())
    }

    pub fn is_measuring(&self) -> bool {
        self.measuring
    }

    pub fn encoded_len(&self) -> usize {
        self.write_size.encoded_len()
    }

    fn sized(&self, key: &[u8], value: Option<&[u8]>) -> Result<WriteBatchSize> {
        let previous = self.writes.get(key).map(|value| value.as_deref());
        Ok(if self.measuring {
            self.write_size
                .with_replacement_unbounded(key, previous, value)?
        } else {
            self.write_size.with_replacement(key, previous, value)?
        })
    }

    pub fn put(&mut self, key: Vec<u8>, value: Vec<u8>) -> Result<()> {
        let size = self.sized(&key, Some(&value))?;
        self.writes.insert(key, Some(value));
        self.write_size = size;
        Ok(())
    }

    pub fn delete(&mut self, key: Vec<u8>) -> Result<()> {
        let size = self.sized(&key, None)?;
        self.writes.insert(key, None);
        self.write_size = size;
        Ok(())
    }

    pub fn into_mutations(self) -> BTreeMap<Vec<u8>, Option<Vec<u8>>> {
        self.writes
    }

    pub fn mutations(&self) -> &BTreeMap<Vec<u8>, Option<Vec<u8>>> {
        &self.writes
    }

    pub fn into_batch(self) -> Result<WriteBatch> {
        let mutations = self
            .writes
            .into_iter()
            .map(|(key, value)| match value {
                Some(value) => Mutation::Put { key, value },
                None => Mutation::Delete { key },
            })
            .collect();
        WriteBatch::new(mutations).map_err(Error::from)
    }
}
