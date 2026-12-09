//! Every tunable of the console with its default. A run records the values it used,
//! so two runs are only compared when their workloads match.

use serde::{Deserialize, Serialize};

/// The address `rrflow serve` binds unless told otherwise.
pub const DEFAULT_ENDPOINT: &str = "127.0.0.1:9477";

/// Where ad-hoc runs are kept on this machine. `/.rrflow/dev/` is ignored by Git.
pub const DEFAULT_RUNS_DIR: &str = ".rrflow/dev/console/runs";

/// The baseline runs committed as evidence; the panels show them until this machine has
/// runs of its own.
pub const EVIDENCE_RUNS_DIR: &str = "docs/evidence/console-baselines-20261208/runs";

/// The coverage record the panels read. It, not the panel, is the record.
pub const COVERAGE_FILE: &str = "docs/reference/components/capability-coverage.json";

/// How big one measurement run is. Small enough to finish in about a minute on a laptop,
/// large enough that p95 rests on a hundred or more samples per operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workload {
    /// Records written one per transaction, through rrflowQL.
    pub single_writes: u32,
    /// Transactions of `batch_size` records each, through the native commit.
    pub batches: u32,
    pub batch_size: u32,
    /// Point reads by identity.
    pub point_reads: u32,
    /// Each of the filter, order-and-page and count queries runs this many times.
    pub queries: u32,
    /// BM25 text searches.
    pub text_searches: u32,
    /// Vectors written, and exact nearest-neighbour searches run against them.
    pub vectors: u32,
    pub vector_dimensions: u32,
    pub vector_searches: u32,
    pub top_k: u32,
    /// Seconds one request may take before the run fails.
    pub request_timeout_s: u64,
}

impl Default for Workload {
    fn default() -> Self {
        Self {
            single_writes: 200,
            batches: 20,
            batch_size: 100,
            point_reads: 300,
            queries: 100,
            text_searches: 200,
            vectors: 2_000,
            vector_dimensions: 128,
            vector_searches: 200,
            top_k: 10,
            request_timeout_s: 60,
        }
    }
}

impl Workload {
    /// A run small enough for a test or a quick look; never the source of a default.
    pub fn smoke() -> Self {
        Self {
            single_writes: 10,
            batches: 2,
            batch_size: 10,
            point_reads: 10,
            queries: 5,
            text_searches: 5,
            vectors: 64,
            vector_dimensions: 16,
            vector_searches: 10,
            top_k: 5,
            request_timeout_s: 60,
        }
    }
}
