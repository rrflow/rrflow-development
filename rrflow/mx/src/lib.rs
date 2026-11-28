//! rrflowMX: in-memory working state.
//!
//! One versioned byte map held in process memory. A reader names the sequence it
//! reads at and sees the newest value at or below it. A writer publishes a set of
//! puts and deletes against the sequence it read at, and is refused when another
//! writer changed one of its keys after that sequence.
//!
//! This crate depends on no other RRFlow crate. The transaction contract is
//! implemented over this store by the crate that owns that contract, not here.

mod error;
mod store;

pub use error::{Error, Result};
pub use store::{Published, RrflowMxStore, Write};
