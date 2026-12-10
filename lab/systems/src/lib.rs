//! The systems RRFlow Lab runs tests against: RRFlow itself and the systems it
//! is measured against. Each system has a typed description (`binding`). A system
//! the lab has no source for is `declared`: its definition file carries a
//! `connector`, the HTTP requests the lab sends and where each reply's answer is,
//! and one adapter runs any such definition. A new system is a new definition
//! file; no source changes.
//!
//! Only a system's public API is spoken, so no comparator code enters this
//! repository.
pub mod adapter;
pub mod adapters;
pub mod binding;
pub mod connector;
pub mod registry;
pub mod sources;
