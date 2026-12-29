//! EntityLink's tunables.

/// A name joins only when this many files of its language define it: one.
/// Measured on this repository with four allowed, one file "used" 41 others.
pub(super) const MAX_DEFINERS: usize = 1;
/// Names kept on a relation as a sample of what is used.
pub(super) const SAMPLE_NAMES: usize = 8;
/// Relations written or retired by one Step. The writer is held for the
/// commit: at 2,000 a Step held it up to 15 seconds on a debug build.
pub(super) const MAX_LINKS_PER_STEP: usize = 500;
