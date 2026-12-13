// This diagnostic is independent of the durable runtime log. It is created
// before the transaction permit so its Drop runs after the permit is released.
pub(super) struct BeginTiming {
    request_sha256: String,
    started: std::time::Instant,
    stage_started: std::time::Instant,
    stage: usize,
    elapsed_ns: [u64; 6],
    pub(super) outcome: &'static str,
}

impl BeginTiming {
    pub(super) fn new(request_id: &str) -> Option<Self> {
        if !tracing::enabled!(target: "rrd_engine::transaction_diagnostic", tracing::Level::DEBUG) {
            return None;
        }
        let now = std::time::Instant::now();
        Some(Self {
            request_sha256: rrflow_core::digest::sha256_hex(request_id.as_bytes()),
            started: now,
            stage_started: now,
            stage: 0,
            elapsed_ns: [0; 6],
            outcome: "error",
        })
    }

    pub(super) fn advance(&mut self, stage: usize) {
        let now = std::time::Instant::now();
        self.elapsed_ns[self.stage] = nanos(now.duration_since(self.stage_started));
        self.stage_started = now;
        self.stage = stage;
    }
}

fn nanos(duration: std::time::Duration) -> u64 {
    u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX)
}

impl Drop for BeginTiming {
    fn drop(&mut self) {
        let now = std::time::Instant::now();
        self.elapsed_ns[self.stage] = nanos(now.duration_since(self.stage_started));
        tracing::debug!(
            target: "rrd_engine::transaction_diagnostic",
            request_sha256 = %self.request_sha256,
            outcome = self.outcome,
            last_stage = ["validation", "admission", "authentication", "replay", "snapshot", "publication"][self.stage],
            validation_ns = self.elapsed_ns[0],
            admission_ns = self.elapsed_ns[1],
            authentication_ns = self.elapsed_ns[2],
            replay_ns = self.elapsed_ns[3],
            snapshot_ns = self.elapsed_ns[4],
            publication_ns = self.elapsed_ns[5],
            total_ns = nanos(now.duration_since(self.started)),
            "transaction begin phase timings"
        );
    }
}
