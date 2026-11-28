//! Why a publish to rrflowMX is refused.

use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// A key in the write set was changed at `conflicting_sequence`, after the
    /// writer read at `snapshot_sequence`.
    Conflict {
        snapshot_sequence: u64,
        conflicting_sequence: u64,
    },
    /// The store sequence cannot advance by the size of the write set.
    SequenceOverflow,
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict {
                snapshot_sequence,
                conflicting_sequence,
            } => write!(
                formatter,
                "a key read at sequence {snapshot_sequence} was changed at sequence {conflicting_sequence}"
            ),
            Self::SequenceOverflow => formatter.write_str("the store sequence overflowed"),
        }
    }
}

impl std::error::Error for Error {}
