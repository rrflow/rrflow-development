//! What one engine process has measured of its own work since it started.
//!
//! The values are counters and histograms kept in the process. They are
//! observations: they restart at zero with the process, are not written to the
//! project, and are not a consistent cut across instruments. The instrument
//! names are the signal catalogue's; this module is how a client reads them.

use crate::{invalid, CanonicalId, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub const METRIC_SNAPSHOT_FORMAT_VERSION: u16 = 1;
/// Upper bound of each duration bucket, in microseconds. A value above the
/// last bound is counted in one further bucket.
pub const METRIC_DURATION_BOUNDS_MICROS: [u64; 16] = [
    100,
    250,
    500,
    1_000,
    2_500,
    5_000,
    10_000,
    25_000,
    50_000,
    100_000,
    250_000,
    500_000,
    1_000_000,
    5_000_000,
    30_000_000,
    120_000_000,
];
/// Most operations one snapshot names: the catalogue is closed and far smaller.
pub const MAX_METRIC_OPERATIONS: usize = 1_024;
/// Most kinds of work one snapshot names as holders of the writer slot.
pub const MAX_METRIC_WRITER_WORK: usize = 256;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadMetrics {
    pub scope: String,
}

impl ReadMetrics {
    pub fn validate(&self) -> Result<()> {
        if self.scope.is_empty()
            || self.scope.len() > crate::MAX_ID_BYTES
            || self.scope.as_bytes().contains(&0)
        {
            return invalid("metric scope is invalid");
        }
        Ok(())
    }
}

/// Durations counted into the buckets of `METRIC_DURATION_BOUNDS_MICROS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DurationHistogram {
    pub bounds_micros: Vec<u64>,
    /// One count for each bound, then one for everything above the last.
    pub counts: Vec<u64>,
    pub sum_micros: u64,
    pub max_micros: u64,
}

impl DurationHistogram {
    pub fn observations(&self) -> u64 {
        self.counts.iter().sum()
    }

    fn validate(&self) -> Result<()> {
        if self.bounds_micros != METRIC_DURATION_BOUNDS_MICROS
            || self.counts.len() != METRIC_DURATION_BOUNDS_MICROS.len() + 1
        {
            return invalid("duration histogram buckets are not the contract's");
        }
        if self.observations() == 0 && (self.sum_micros != 0 || self.max_micros != 0) {
            return invalid("an empty duration histogram carries a duration");
        }
        if self.max_micros > self.sum_micros {
            return invalid("duration histogram maximum exceeds its sum");
        }
        Ok(())
    }
}

/// `rrflow.operation.count`, `.duration` and `.inflight` for one operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OperationMetric {
    /// The operation's catalogue name, or `unknown-request`.
    pub operation: String,
    /// Requests answered with a success status.
    pub succeeded: u64,
    /// Requests answered with any other status.
    pub refused: u64,
    /// Requests received and not yet answered.
    pub in_flight: u64,
    /// From the request being read to its answer being ready, both outcomes.
    pub duration: DurationHistogram,
}

/// `rrflow.queue.wait` and `.depth` for the one writer slot of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriterSlotMetric {
    /// Writers waiting for the slot now.
    pub waiting: u64,
    /// Whether a writer holds the slot now.
    pub held: bool,
    /// Writers that were given the slot.
    pub admitted: u64,
    /// Writers refused before they were given it: deadline, cancellation, limits.
    pub refused: u64,
    /// How long each admitted writer waited.
    pub wait: DurationHistogram,
    /// How long each refused writer had waited when it was refused.
    pub refused_wait: DurationHistogram,
    /// How long the slot was held, by the kind of work that held it, in the
    /// order of their names. Work that never held the slot is absent.
    pub holders: Vec<WriterHoldMetric>,
}

/// One kind of work that held the writer slot. While it holds the slot no
/// other write of the project can start.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WriterHoldMetric {
    /// The engine's name for the request the writer carried, from a closed
    /// set the engine's code defines; never a caller's text.
    pub work: String,
    /// From being given the slot to giving it back, once for each time.
    pub held: DurationHistogram,
}

/// `rrflow.process.memory` and `.cpu.time`. A value the platform did not give
/// is absent, never zero.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ProcessMetric {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resident_bytes: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu_time_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct MetricSnapshot {
    pub format_version: u16,
    pub instance_id: CanonicalId,
    pub observed_at_unix_ms: u64,
    /// Every counter here starts at zero at this time.
    pub measured_since_unix_ms: u64,
    /// In the order of their names. An operation never asked for is absent.
    pub operations: Vec<OperationMetric>,
    pub writer_slot: WriterSlotMetric,
    pub process: ProcessMetric,
}

impl MetricSnapshot {
    pub fn validate(&self) -> Result<()> {
        if self.format_version != METRIC_SNAPSHOT_FORMAT_VERSION {
            return invalid(format!(
                "metric snapshot format version must be {METRIC_SNAPSHOT_FORMAT_VERSION}"
            ));
        }
        if self.measured_since_unix_ms > self.observed_at_unix_ms {
            return invalid("metric snapshot is observed before it began measuring");
        }
        if self.operations.len() > MAX_METRIC_OPERATIONS {
            return invalid("metric snapshot names too many operations");
        }
        for pair in self.operations.windows(2) {
            if pair[0].operation >= pair[1].operation {
                return invalid("metric snapshot operations are not in name order");
            }
        }
        for operation in &self.operations {
            if operation.operation.is_empty() || operation.operation.len() > crate::MAX_ID_BYTES {
                return invalid("metric snapshot operation name is invalid");
            }
            operation.duration.validate()?;
            if operation.duration.observations() != operation.succeeded + operation.refused {
                return invalid("operation durations do not match its answered requests");
            }
        }
        self.writer_slot.wait.validate()?;
        self.writer_slot.refused_wait.validate()?;
        if self.writer_slot.wait.observations() != self.writer_slot.admitted
            || self.writer_slot.refused_wait.observations() != self.writer_slot.refused
        {
            return invalid("writer slot waits do not match its admitted and refused writers");
        }
        if self.writer_slot.holders.len() > MAX_METRIC_WRITER_WORK {
            return invalid("metric snapshot names too many kinds of writer work");
        }
        for pair in self.writer_slot.holders.windows(2) {
            if pair[0].work >= pair[1].work {
                return invalid("writer slot holders are not in name order");
            }
        }
        let mut released = 0_u64;
        for holder in &self.writer_slot.holders {
            if holder.work.is_empty() || holder.work.len() > crate::MAX_ID_BYTES {
                return invalid("writer slot holder name is invalid");
            }
            holder.held.validate()?;
            released = released.saturating_add(holder.held.observations());
        }
        // A writer that holds the slot now is admitted and not yet released.
        if released > self.writer_slot.admitted {
            return invalid("the writer slot was given back more often than it was given");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn histogram(counts_at: &[(usize, u64)], sum: u64, max: u64) -> DurationHistogram {
        let mut counts = vec![0; METRIC_DURATION_BOUNDS_MICROS.len() + 1];
        for (index, count) in counts_at {
            counts[*index] = *count;
        }
        DurationHistogram {
            bounds_micros: METRIC_DURATION_BOUNDS_MICROS.to_vec(),
            counts,
            sum_micros: sum,
            max_micros: max,
        }
    }

    fn snapshot() -> MetricSnapshot {
        MetricSnapshot {
            format_version: METRIC_SNAPSHOT_FORMAT_VERSION,
            instance_id: CanonicalId::new("instance-a").unwrap(),
            observed_at_unix_ms: 20,
            measured_since_unix_ms: 10,
            operations: vec![OperationMetric {
                operation: "memory-save".into(),
                succeeded: 2,
                refused: 1,
                in_flight: 0,
                duration: histogram(&[(0, 2), (16, 1)], 130_000_090, 130_000_000),
            }],
            writer_slot: WriterSlotMetric {
                waiting: 0,
                held: false,
                admitted: 2,
                refused: 1,
                wait: histogram(&[(1, 2)], 400, 250),
                refused_wait: histogram(&[(13, 1)], 4_000_000, 4_000_000),
                holders: vec![WriterHoldMetric {
                    work: "SaveMemory".into(),
                    held: histogram(&[(4, 2)], 4_000, 2_400),
                }],
            },
            process: ProcessMetric {
                resident_bytes: Some(1),
                cpu_time_ms: None,
            },
        }
    }

    #[test]
    fn a_snapshot_whose_counts_agree_is_valid_and_round_trips() {
        let snapshot = snapshot();
        snapshot.validate().unwrap();
        let text = serde_json::to_string(&snapshot).unwrap();
        assert!(!text.contains("cpu_time_ms"));
        assert_eq!(
            serde_json::from_str::<MetricSnapshot>(&text).unwrap(),
            snapshot
        );
    }

    #[test]
    fn durations_that_do_not_match_the_answered_requests_are_refused() {
        let mut wrong = snapshot();
        wrong.operations[0].succeeded = 3;
        assert!(wrong.validate().is_err());
        let mut wrong = snapshot();
        wrong.writer_slot.admitted = 5;
        assert!(wrong.validate().is_err());
        // Given back three times, given twice.
        let mut wrong = snapshot();
        wrong.writer_slot.holders[0].held = histogram(&[(4, 3)], 6_000, 2_400);
        assert!(wrong.validate().is_err());
        let mut wrong = snapshot();
        wrong
            .writer_slot
            .holders
            .push(wrong.writer_slot.holders[0].clone());
        assert!(wrong.validate().is_err());
    }

    #[test]
    fn other_buckets_an_unordered_list_and_a_backward_clock_are_refused() {
        let mut wrong = snapshot();
        wrong.operations[0].duration.bounds_micros[0] = 99;
        assert!(wrong.validate().is_err());
        let mut wrong = snapshot();
        wrong.operations.push(wrong.operations[0].clone());
        assert!(wrong.validate().is_err());
        let mut wrong = snapshot();
        wrong.measured_since_unix_ms = 21;
        assert!(wrong.validate().is_err());
        assert!(ReadMetrics {
            scope: String::new()
        }
        .validate()
        .is_err());
    }
}
