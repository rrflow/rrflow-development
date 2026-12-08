//! Latency and throughput of one kind of operation, measured at the caller.

use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// Timings of one operation kind, kept until the phase ends.
#[derive(Debug, Default)]
pub struct Recorder {
    samples_us: Vec<u64>,
    items: u64,
    started: Option<Instant>,
    elapsed: Duration,
}

impl Recorder {
    /// Times one call. `items` is how many records, vectors or rows the call carried, so a
    /// batch commit reports its records per second, not its commits per second.
    pub fn time<T, E>(&mut self, items: u64, call: impl FnOnce() -> Result<T, E>) -> Result<T, E> {
        let phase = *self.started.get_or_insert_with(Instant::now);
        let started = Instant::now();
        let outcome = call();
        let took = started.elapsed();
        if outcome.is_ok() {
            self.samples_us
                .push(took.as_micros().min(u128::from(u64::MAX)) as u64);
            self.items += items;
        }
        self.elapsed = phase.elapsed();
        outcome
    }

    /// Adds a time measured elsewhere, such as the engine's own execution time for a query.
    /// It counts toward the percentiles but not the phase's wall time, so a recorder fed
    /// only this way reports no throughput.
    pub fn add(&mut self, micros: u64) {
        self.samples_us.push(micros);
    }

    pub fn finish(mut self, name: &str) -> Measurement {
        self.samples_us.sort_unstable();
        let count = self.samples_us.len() as u64;
        let seconds = self.elapsed.as_secs_f64();
        let sum: u64 = self.samples_us.iter().sum();
        Measurement {
            name: name.to_string(),
            count,
            items: self.items,
            mean_us: sum.checked_div(count).unwrap_or(0),
            min_us: self.samples_us.first().copied().unwrap_or(0),
            p50_us: percentile(&self.samples_us, 50),
            p95_us: percentile(&self.samples_us, 95),
            p99_us: percentile(&self.samples_us, 99),
            max_us: self.samples_us.last().copied().unwrap_or(0),
            ops_per_s: if seconds > 0.0 {
                count as f64 / seconds
            } else {
                0.0
            },
            items_per_s: if seconds > 0.0 {
                self.items as f64 / seconds
            } else {
                0.0
            },
        }
    }
}

/// Nearest-rank percentile over sorted samples.
pub fn percentile(sorted: &[u64], percent: u64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    let rank = (percent * sorted.len() as u64).div_ceil(100).max(1);
    sorted[(rank - 1) as usize]
}

/// One operation kind's result, as a run saves it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Measurement {
    pub name: String,
    pub count: u64,
    pub items: u64,
    pub mean_us: u64,
    pub min_us: u64,
    pub p50_us: u64,
    pub p95_us: u64,
    pub p99_us: u64,
    pub max_us: u64,
    /// Calls per second over the phase, one caller at a time.
    pub ops_per_s: f64,
    /// Records, vectors or rows per second over the phase.
    pub items_per_s: f64,
}

#[cfg(test)]
mod tests;
