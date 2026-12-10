//! `declared` runs any system from its definition file. The others are named
//! adapters that are being replaced by definitions, one at a time.
pub mod custom;
pub mod declared;
pub mod milvus;
pub mod rrflow;
pub mod surrealdb;
