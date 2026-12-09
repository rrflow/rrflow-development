//! RRFlow's internal build: measurement panels over a running RRD.
//!
//! The console reads the capability coverage record and counts it per component, drives a
//! running RRD through the public client to time writes, reads, queries, text and vector
//! search, keeps every run as a file so runs compare over time, installs baseline storage
//! configurations to measure them, and works out suggested defaults from what it measured.
//! It is a lab crate: it measures the product from outside and never ships in the signed
//! distribution (architecture.toml, "The lab measures the product from outside").

pub mod baseline;
pub mod command;
pub mod config;
pub mod coverage;
pub mod defaults;
pub mod engine;
pub mod error;
pub mod host;
pub mod latency;
pub mod measure;
pub mod panel;
pub mod repository;
pub mod run;
pub mod server;
