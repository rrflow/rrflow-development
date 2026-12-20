//! rrflowDB: the coordinator over the stores.
//!
//! What needs more than one store to be right belongs here. Today that is one
//! thing: a record and the immutable objects it names made visible by one
//! commit. The stores themselves are rrflowKV's.

mod coordinator;

pub use coordinator::{DataRuntime, DataRuntimeAccess, DataRuntimeRef, DataRuntimeStep};
