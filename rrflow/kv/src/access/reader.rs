//! Reads of single keys and key ranges, over whatever holds one captured
//! state of a store: a transaction, a snapshot or an opened database.

use crate::key_codec::{prefix_end, KeyCodec};
use crate::keyspaces::{self, Space};
use crate::{Error, Result};
use rrflow_core::ScopeId;
use rrflow_tx::StorageTransaction;
use serde::de::DeserializeOwned;

pub(crate) fn checked_key(space: Space, key: &[u8]) -> Result<Vec<u8>> {
    keyspaces::validate_space(KeyCodec, space, key)?;
    Ok(key.to_vec())
}

pub(crate) trait AccessRead {
    fn read_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>>;

    fn scan_range(&self, start: &[u8], end: &[u8], limit: usize)
        -> Result<Vec<(Vec<u8>, Vec<u8>)>>;

    /// True when writes prepared from this reader are being measured, not
    /// committed; see `RuntimeRepository::measure_commit_with_control`.
    fn measuring(&self) -> bool {
        false
    }
}

impl<R: AccessRead + ?Sized> AccessRead for &R {
    fn read_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        (**self).read_key(key)
    }

    fn scan_range(
        &self,
        start: &[u8],
        end: &[u8],
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        (**self).scan_range(start, end, limit)
    }

    fn measuring(&self) -> bool {
        (**self).measuring()
    }
}

impl<R: AccessRead + ?Sized> AccessRead for Box<R> {
    fn read_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        (**self).read_key(key)
    }

    fn scan_range(
        &self,
        start: &[u8],
        end: &[u8],
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        (**self).scan_range(start, end, limit)
    }

    fn measuring(&self) -> bool {
        (**self).measuring()
    }
}

impl AccessRead for dyn StorageTransaction<crate::Error> + '_ {
    fn read_key(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        self.get(key)
    }

    fn scan_range(
        &self,
        start: &[u8],
        end: &[u8],
        limit: usize,
    ) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
        self.scan(start, end, limit)
    }

    fn measuring(&self) -> bool {
        self.is_measuring()
    }
}

pub(crate) fn get(
    reader: &(impl AccessRead + ?Sized),
    space: Space,
    key: &[u8],
) -> Result<Option<Vec<u8>>> {
    reader.read_key(&checked_key(space, key)?)
}

pub(crate) fn get_json<T: DeserializeOwned>(
    reader: &(impl AccessRead + ?Sized),
    space: Space,
    key: &[u8],
) -> Result<Option<T>> {
    get(reader, space, key)?
        .map(|bytes| serde_json::from_slice(&bytes).map_err(Error::from))
        .transpose()
}

pub(crate) fn read_sequence(reader: &(impl AccessRead + ?Sized), key: &[u8]) -> Result<u64> {
    get(reader, keyspaces::META, key)?
        .as_deref()
        .map(decode_sequence)
        .transpose()
        .map(Option::unwrap_or_default)
}

pub(crate) fn decode_sequence(value: &[u8]) -> Result<u64> {
    std::str::from_utf8(value)
        .map_err(|error| Error::CorruptWatermark(error.to_string()))?
        .parse::<u64>()
        .map_err(|error| Error::CorruptWatermark(error.to_string()))
}

pub(crate) fn put_sequence(
    transaction: &mut dyn StorageTransaction<crate::Error>,
    key: &[u8],
    sequence: u64,
) -> Result<()> {
    transaction.put(
        checked_key(keyspaces::META, key)?,
        sequence.to_string().into_bytes(),
    )
}

pub(crate) fn scan_space(
    reader: &(impl AccessRead + ?Sized),
    space: Space,
    prefix: &[u8],
) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
    let start = if prefix.is_empty() {
        keyspaces::space_prefix(space)
    } else {
        checked_key(space, prefix)?
    };
    let end = prefix_end(&start)
        .ok_or_else(|| Error::Substrate("canonical key prefix has no upper bound".into()))?;
    reader.scan_range(&start, &end, usize::MAX)
}

pub(crate) fn scan_space_bounded(
    reader: &(impl AccessRead + ?Sized),
    space: Space,
    prefix: &[u8],
    limit: usize,
) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
    if limit == 0 {
        return Err(Error::Substrate(
            "canonical key-prefix scan limit must be greater than zero".into(),
        ));
    }
    let start = if prefix.is_empty() {
        keyspaces::space_prefix(space)
    } else {
        checked_key(space, prefix)?
    };
    let end = prefix_end(&start)
        .ok_or_else(|| Error::Substrate("canonical key prefix has no upper bound".into()))?;
    reader.scan_range(&start, &end, limit)
}

pub(crate) fn scan_space_bounded_from(
    reader: &(impl AccessRead + ?Sized),
    space: Space,
    prefix: &[u8],
    from: &[u8],
    limit: usize,
) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
    if limit == 0 {
        return Err(Error::Substrate(
            "canonical key-prefix scan limit must be greater than zero".into(),
        ));
    }
    let prefix = checked_key(space, prefix)?;
    let from = checked_key(space, from)?;
    let end = prefix_end(&prefix)
        .ok_or_else(|| Error::Substrate("canonical key prefix has no upper bound".into()))?;
    if from < prefix || from >= end {
        return Err(Error::Substrate(
            "canonical range start escaped its key prefix".into(),
        ));
    }
    reader.scan_range(&from, &end, limit)
}

pub(crate) fn scan_space_from(
    reader: &(impl AccessRead + ?Sized),
    space: Space,
    from: &[u8],
) -> Result<Vec<(Vec<u8>, Vec<u8>)>> {
    let start = checked_key(space, from)?;
    let prefix = keyspaces::space_prefix(space);
    let end = prefix_end(&prefix)
        .ok_or_else(|| Error::Substrate("canonical key space has no upper bound".into()))?;
    reader.scan_range(&start, &end, usize::MAX)
}

pub(crate) fn values_for_scope<T: DeserializeOwned>(
    reader: &(impl AccessRead + ?Sized),
    space: Space,
    scope: &ScopeId,
) -> Result<Vec<T>> {
    let prefix = keyspaces::runtime_scope_prefix(space, scope);
    scan_space(reader, space, &prefix)?
        .into_iter()
        .map(|(_, value)| serde_json::from_slice(&value).map_err(Error::from))
        .collect()
}
