//! A project's address in one store.
//!
//! One store can hold several projects. Each has an address, a namespace and
//! a project, and every key of that project begins with it: the key codec
//! writes the namespace into its tenant slot and the project into its scope
//! slot, in front of the family. The keys of one project are therefore one
//! contiguous range of the store, and no key of one project can be mistaken
//! for another's.
//!
//! [`AddressedEngine`] is a store seen from one address. It implements the
//! same [`StorageEngine`] port as the store beneath it, so every repository
//! works over it unchanged. Because the runtime log, its cursor, the digest
//! chain, the audit chain and the outbox are all keys, each project has its
//! own: a commit in one project does not move another's cursor.
//!
//! A key written with no address belongs to the store itself. That range is
//! kept for what every project shares.
//!
//! The address is applied where a transaction meets the store. Reads that do
//! not go through a transaction (a snapshot bundle, a backup, an archive, an
//! inspection of a closed store) still see the whole store.

use crate::engine::{PhysicalStoreEvidence, StorageEngine};
use crate::error::{Error, Result};
use crate::key_codec::{prefix_end, KeyAddress, KeyCodec};
use rrflow_tx::{Durability, Rows, StorageTransaction, TransactionCommit, TransactionRollback};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// The longest namespace or project name, in bytes.
pub const STORE_ADDRESS_NAME_MAX_BYTES: usize = 64;

/// Where one project's keys live in a store: its namespace, then the project.
///
/// A name is 1 to 64 bytes of lowercase ASCII letters, digits, `-` and `_`,
/// and begins with a letter or a digit. Nothing else can be constructed, so a
/// name is safe in a key, a path and a log line.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "StoreAddressRecord", into = "StoreAddressRecord")]
pub struct StoreAddress {
    namespace: String,
    project: String,
}

/// The address as it is written down. Reading one back goes through
/// [`StoreAddress::new`], so a stored address is checked like a typed one.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct StoreAddressRecord {
    namespace: String,
    project: String,
}

impl TryFrom<StoreAddressRecord> for StoreAddress {
    type Error = Error;

    fn try_from(record: StoreAddressRecord) -> Result<Self> {
        Self::new(record.namespace, record.project)
    }
}

impl From<StoreAddress> for StoreAddressRecord {
    fn from(address: StoreAddress) -> Self {
        Self {
            namespace: address.namespace,
            project: address.project,
        }
    }
}

impl std::fmt::Display for StoreAddress {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}::{}", self.namespace, self.project)
    }
}

impl StoreAddress {
    pub fn new(namespace: impl Into<String>, project: impl Into<String>) -> Result<Self> {
        let namespace = namespace.into();
        let project = project.into();
        check_name("namespace", &namespace)?;
        check_name("project", &project)?;
        Ok(Self { namespace, project })
    }

    pub fn namespace(&self) -> &str {
        &self.namespace
    }

    pub fn project(&self) -> &str {
        &self.project
    }
}

fn check_name(field: &str, name: &str) -> Result<()> {
    let first_is_plain = name
        .bytes()
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let all_allowed = name.bytes().all(|byte| {
        byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
    });
    if !first_is_plain || !all_allowed || name.len() > STORE_ADDRESS_NAME_MAX_BYTES {
        return Err(Error::Substrate(format!(
            "store address {field} must be 1 to {STORE_ADDRESS_NAME_MAX_BYTES} bytes of lowercase \
             letters, digits, '-' and '_', beginning with a letter or digit"
        )));
    }
    Ok(())
}

/// The three byte strings that move a key between the store's own range and
/// one address's range.
#[derive(Debug)]
struct AddressRange {
    /// What every key begins with when it has no address.
    unaddressed: Vec<u8>,
    /// What every key of this address begins with.
    head: Vec<u8>,
    /// The first key after this address's range.
    end: Vec<u8>,
}

impl AddressRange {
    fn new(address: &StoreAddress) -> Result<Self> {
        let unaddressed = KeyCodec.address_head(KeyAddress::GLOBAL);
        let head = KeyCodec.address_head(KeyAddress {
            tenant: Some(address.namespace()),
            scope: Some(address.project()),
        });
        let end = prefix_end(&head)
            .ok_or_else(|| Error::Codec("store address has no key after its range".into()))?;
        Ok(Self {
            unaddressed,
            head,
            end,
        })
    }

    /// A key as the store holds it. A key that is not in the store's key
    /// format has no place in any project and is refused.
    fn stored(&self, key: &[u8]) -> Result<Vec<u8>> {
        let rest = key
            .strip_prefix(self.unaddressed.as_slice())
            .ok_or_else(|| {
                Error::Codec("a key outside the store's key format cannot be addressed".into())
            })?;
        let mut stored = Vec::with_capacity(self.head.len() + rest.len());
        stored.extend_from_slice(&self.head);
        stored.extend_from_slice(rest);
        Ok(stored)
    }

    /// A scan bound as the store holds it. A bound need not be a key: one
    /// below every key becomes the start of this address's range and one
    /// above every key becomes its end, so no scan leaves the range.
    fn stored_bound(&self, bound: &[u8]) -> Vec<u8> {
        match bound.strip_prefix(self.unaddressed.as_slice()) {
            Some(rest) => {
                let mut stored = Vec::with_capacity(self.head.len() + rest.len());
                stored.extend_from_slice(&self.head);
                stored.extend_from_slice(rest);
                stored
            }
            None if bound < self.unaddressed.as_slice() => self.head.clone(),
            None => self.end.clone(),
        }
    }

    /// A stored key as the caller named it.
    fn named(&self, stored: &[u8]) -> Result<Vec<u8>> {
        let rest = stored.strip_prefix(self.head.as_slice()).ok_or_else(|| {
            Error::Codec("the store returned a key outside the address it was read at".into())
        })?;
        let mut named = Vec::with_capacity(self.unaddressed.len() + rest.len());
        named.extend_from_slice(&self.unaddressed);
        named.extend_from_slice(rest);
        Ok(named)
    }

    fn named_rows(&self, rows: Rows) -> Result<Rows> {
        rows.into_iter()
            .map(|(key, value)| Ok((self.named(&key)?, value)))
            .collect()
    }
}

/// One store, seen from one address.
pub struct AddressedEngine<'a> {
    storage: &'a dyn StorageEngine,
    address: StoreAddress,
    range: AddressRange,
}

impl<'a> AddressedEngine<'a> {
    pub fn new(storage: &'a dyn StorageEngine, address: StoreAddress) -> Result<Self> {
        let range = AddressRange::new(&address)?;
        Ok(Self {
            storage,
            address,
            range,
        })
    }

    pub fn address(&self) -> &StoreAddress {
        &self.address
    }
}

impl StorageEngine for AddressedEngine<'_> {
    fn begin_transaction(&self) -> Result<Box<dyn StorageTransaction<Error> + '_>> {
        Ok(Box::new(AddressedTransaction {
            inner: self.storage.begin_transaction()?,
            range: &self.range,
        }))
    }

    fn physical_store_evidence(&self) -> Result<PhysicalStoreEvidence> {
        self.storage.physical_store_evidence()
    }
}

struct AddressedTransaction<'a> {
    inner: Box<dyn StorageTransaction<Error> + 'a>,
    range: &'a AddressRange,
}

impl StorageTransaction<Error> for AddressedTransaction<'_> {
    fn snapshot_sequence(&self) -> u64 {
        self.inner.snapshot_sequence()
    }

    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        self.inner.get(&self.range.stored(key)?)
    }

    fn scan(&self, start: &[u8], end: &[u8], limit: usize) -> Result<Rows> {
        let rows = self.inner.scan(
            &self.range.stored_bound(start),
            &self.range.stored_bound(end),
            limit,
        )?;
        self.range.named_rows(rows)
    }

    fn contains_key(&self, key: &[u8]) -> Result<bool> {
        self.inner.contains_key(&self.range.stored(key)?)
    }

    fn size_of(&self, key: &[u8]) -> Result<Option<u64>> {
        self.inner.size_of(&self.range.stored(key)?)
    }

    fn scan_reverse(&self, start: &[u8], end: &[u8], limit: usize) -> Result<Rows> {
        let rows = self.inner.scan_reverse(
            &self.range.stored_bound(start),
            &self.range.stored_bound(end),
            limit,
        )?;
        self.range.named_rows(rows)
    }

    fn put(&mut self, key: Vec<u8>, value: Vec<u8>) -> Result<()> {
        self.inner.put(self.range.stored(&key)?, value)
    }

    fn take(&mut self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        self.inner.take(&self.range.stored(key)?)
    }

    fn delete(&mut self, key: Vec<u8>) -> Result<()> {
        self.inner.delete(self.range.stored(&key)?)
    }

    fn commit(self: Box<Self>, durability: Durability) -> Result<TransactionCommit> {
        self.inner.commit(durability)
    }

    fn rollback(self: Box<Self>) -> Result<TransactionRollback> {
        self.inner.rollback()
    }

    fn measure_only(&mut self) -> Result<()> {
        self.inner.measure_only()
    }

    fn staged_encoded_bytes(&self) -> usize {
        self.inner.staged_encoded_bytes()
    }

    fn is_measuring(&self) -> bool {
        self.inner.is_measuring()
    }
}
