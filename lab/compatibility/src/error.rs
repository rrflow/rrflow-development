//! Why a profile cannot be read, run or reported.

use std::fmt;
use std::path::PathBuf;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// A file of the profile could not be read or written.
    File { path: PathBuf, reason: String },
    /// A definition file does not say what its format requires.
    Definition { path: PathBuf, reason: String },
    /// The profile's definitions disagree with each other.
    Profile(Vec<String>),
    /// The command line cannot be understood.
    Usage(String),
    /// The reference server could not be started, reached or stopped.
    Reference(String),
    /// The harness itself failed while talking to a server that does speak the protocol.
    Harness(String),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File { path, reason } => write!(formatter, "{}: {reason}", path.display()),
            Self::Definition { path, reason } => {
                write!(
                    formatter,
                    "{} is not a valid definition: {reason}",
                    path.display()
                )
            }
            Self::Profile(problems) => {
                writeln!(formatter, "the profile has {} problems:", problems.len())?;
                for problem in problems {
                    writeln!(formatter, "  - {problem}")?;
                }
                Ok(())
            }
            Self::Usage(reason) => write!(formatter, "usage: {reason}"),
            Self::Reference(reason) => write!(formatter, "reference server: {reason}"),
            Self::Harness(reason) => write!(formatter, "harness: {reason}"),
        }
    }
}

impl std::error::Error for Error {}
