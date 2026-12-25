//! Compatibility profiles, measured from outside the product.
//!
//! A profile is a folder of definitions: the cells of its required matrix, the
//! cases that cover each cell, its allowlists and resource limits, and the lock
//! of the reference server whose answers are the oracle. `profile` reads and
//! checks that folder. `session` runs a case's steps over the wire and says
//! what it observed. `target` describes a server to run against and starts the
//! locked reference. `report` compares what a server answered with what the
//! reference answered and writes the support report.
//!
//! Nothing here is linked into the product, and a server with no listener is
//! reported as unimplemented for every case: never as a pass.
pub mod command;
pub mod error;
pub mod observation;
pub mod profile;
pub mod report;
pub mod session;
pub mod target;

pub use error::{Error, Result};
