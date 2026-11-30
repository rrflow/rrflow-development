//! rrflowTX: transaction time.
//!
//! A transaction reads one captured snapshot, stages puts and deletes locally,
//! and publishes them as one step or not at all. Isolation is snapshot
//! isolation, and a commit is refused when another transaction changed one of
//! its keys after the snapshot: the first committer wins. Both rules are fixed
//! today; the owner's "default rulings we can override" (2026-11-28) are not
//! built.
//!
//! [`StorageTransaction`] is the contract every store implements. It is generic
//! over the store's error type, so a store keeps its own failures typed; what
//! this crate itself refuses is [`Error`], and a store's error converts from it.
//! [`MxTransaction`] is the transaction over rrflowMX.

mod error;
mod mx;
mod transaction;
mod write_set;

pub use error::{Error, Result};
pub use mx::MxTransaction;
pub use transaction::{
    Durability, Rows, StorageTransaction, TransactionCommit, TransactionRollback,
};
pub use write_set::{validate_range, validate_read_key, TransactionWriteSet};
