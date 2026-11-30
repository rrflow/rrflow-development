//! The contract every store's transaction implements.
//!
//! This is the physical byte transaction below the semantic repositories: a
//! captured snapshot, point and bounded range reads, a local put and delete
//! write set, commit, rollback and write-conflict reporting. Authentication,
//! authorization, schema semantics, index fan-out and idempotency receipts are
//! the work of the layers above; clients and adapters never build physical
//! keys or call this contract.

/// The key and value pairs a range read returns, in the order it reads them.
pub type Rows = Vec<(Vec<u8>, Vec<u8>)>;

/// Persistence policy for a write transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Durability {
    /// Authoritative writes. Journal is flushed and synced before commit returns.
    Authoritative,
    /// Telemetry writes. Buffered; a periodic flush or a later authoritative
    /// write carries them to disk.
    Buffered,
}

/// One open snapshot-isolated byte transaction, failing with the store's error `E`.
pub trait StorageTransaction<E>: Send {
    /// Sequence captured when this transaction began.
    fn snapshot_sequence(&self) -> u64;

    /// Reads one key through the transaction's immutable snapshot and local
    /// write overlay.
    fn get(&self, key: &[u8]) -> Result<Option<Vec<u8>>, E>;

    /// Reads at most `limit` visible rows from `[start, end)` in byte order.
    fn scan(&self, start: &[u8], end: &[u8], limit: usize) -> Result<Rows, E>;

    /// Whether `key` holds a value in the snapshot or the local write
    /// overlay. A store answers without reading the value where it can.
    fn contains_key(&self, key: &[u8]) -> Result<bool, E>;

    /// The length in bytes of the value `key` holds, or `None` when it holds
    /// none. A store answers without reading the value where it can.
    fn size_of(&self, key: &[u8]) -> Result<Option<u64>, E>;

    /// Reads at most `limit` visible rows from `[start, end)` from the
    /// greatest key down.
    fn scan_reverse(&self, start: &[u8], end: &[u8], limit: usize) -> Result<Rows, E>;

    /// Buffers or replaces the transaction-local value for one key.
    fn put(&mut self, key: Vec<u8>, value: Vec<u8>) -> Result<(), E>;

    /// Removes `key` and returns the value it held. A key that holds no value
    /// is left untouched and stages nothing.
    fn take(&mut self, key: &[u8]) -> Result<Option<Vec<u8>>, E> {
        let previous = self.get(key)?;
        if previous.is_some() {
            self.delete(key.to_vec())?;
        }
        Ok(previous)
    }

    /// Buffers a transaction-local tombstone for one key.
    fn delete(&mut self, key: Vec<u8>) -> Result<(), E>;

    /// Conflict-checks and atomically publishes the final write set. Consuming
    /// `self` makes every transaction single-use on success or failure.
    fn commit(self: Box<Self>, durability: Durability) -> Result<TransactionCommit, E>;

    /// Discards the write set. Dropping an open transaction has the same state
    /// effect but does not return a receipt.
    fn rollback(self: Box<Self>) -> Result<TransactionRollback, E>;

    /// Turns a transaction that has staged nothing into a measuring one: its
    /// writes are no longer refused at the physical payload ceiling and it
    /// can never commit. A caller stages a candidate batch, reads
    /// [`StorageTransaction::staged_encoded_bytes`], and rolls back.
    fn measure_only(&mut self) -> Result<(), E>;

    /// Exact byte length of the staged writes in the physical write-batch
    /// encoding, which is what the payload ceiling admits.
    fn staged_encoded_bytes(&self) -> usize;

    /// True for a measuring transaction; writes staged on its behalf are
    /// measured rather than refused at the payload ceiling.
    fn is_measuring(&self) -> bool;
}

/// What a commit published. Every store reports the same sequence interval;
/// whether it survives a restart is proved separately, because rrflowMX is
/// volatile by design.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransactionCommit {
    pub snapshot_sequence: u64,
    pub mutation_count: usize,
    pub first_sequence: Option<u64>,
    pub last_sequence: Option<u64>,
}

/// What a rollback discarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransactionRollback {
    pub snapshot_sequence: u64,
    pub discarded_mutations: usize,
}
