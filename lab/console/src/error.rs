//! The console's one error type.

use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// The command line or an input file is wrong; the message says how to fix it.
    Usage(String),
    /// A file or process on this machine failed.
    Io(String),
    /// The running RRD refused or failed a request; its own message is kept.
    Engine(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Usage(message) => write!(formatter, "{message}"),
            Self::Io(message) => write!(formatter, "io: {message}"),
            Self::Engine(message) => write!(formatter, "engine: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl Error {
    pub fn io(context: impl fmt::Display, error: impl fmt::Display) -> Self {
        Self::Io(format!("{context}: {error}"))
    }

    pub fn engine(error: impl fmt::Display) -> Self {
        Self::Engine(error.to_string())
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Io(format!("json: {error}"))
    }
}
