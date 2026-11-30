//! What rrflowTX itself refuses.

use std::fmt;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// A key the transaction writes was changed at `conflicting_sequence`,
    /// after the transaction's snapshot at `snapshot_sequence`.
    Conflict {
        snapshot_sequence: u64,
        conflicting_sequence: u64,
    },
    /// The commit sequence cannot advance by the size of the write set.
    SequenceOverflow,
    /// A range whose start does not sort before its exclusive end.
    EmptyRange,
    /// A range read that asks for no rows.
    ZeroLimit,
    /// A measuring transaction was asked to commit.
    MeasuringCommit,
    /// A transaction that has staged a write was asked to become measuring.
    MeasuringAfterWrite,
    /// A key, a value or a write batch that the persistent format refuses.
    Format(rrflow_lsm::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Conflict {
                snapshot_sequence,
                conflicting_sequence,
            } => write!(
                formatter,
                "transaction conflict: a key read at sequence {snapshot_sequence} was changed at sequence {conflicting_sequence}"
            ),
            Self::SequenceOverflow => formatter.write_str("the commit sequence overflowed"),
            Self::EmptyRange => {
                formatter.write_str("transaction range start must sort before its exclusive end")
            }
            Self::ZeroLimit => {
                formatter.write_str("transaction range result limit must be greater than zero")
            }
            Self::MeasuringCommit => formatter.write_str("a measuring transaction cannot commit"),
            Self::MeasuringAfterWrite => {
                formatter.write_str("a transaction becomes measuring before it stages a write")
            }
            Self::Format(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Format(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rrflow_lsm::Error> for Error {
    fn from(error: rrflow_lsm::Error) -> Self {
        Self::Format(error)
    }
}

impl From<rrflow_mx::Error> for Error {
    fn from(error: rrflow_mx::Error) -> Self {
        match error {
            rrflow_mx::Error::Conflict {
                snapshot_sequence,
                conflicting_sequence,
            } => Self::Conflict {
                snapshot_sequence,
                conflicting_sequence,
            },
            rrflow_mx::Error::SequenceOverflow => Self::SequenceOverflow,
        }
    }
}
