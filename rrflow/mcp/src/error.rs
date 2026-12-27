//! Why a tool call was refused, as the assistant is told it.

use std::fmt;

#[derive(Debug)]
pub(crate) enum ToolError {
    /// The arguments are not what the tool's schema says.
    Arguments(serde_json::Error),
    /// A name or key is not a valid identifier.
    Identifier(rrd_contract::ContractError),
    /// The installed engine refused the call.
    Engine(rrd_engine::ServiceError),
    /// The running engine refused the call, or could not be reached.
    Client(rrd_client::Error),
    /// A new session could not be opened after the old one ended.
    Session(String),
}

impl fmt::Display for ToolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Arguments(error) => write!(f, "{error}"),
            Self::Identifier(error) => write!(f, "{error}"),
            Self::Engine(error) => write!(f, "{error}"),
            Self::Client(error) => write!(f, "{error}"),
            Self::Session(error) => f.write_str(error),
        }
    }
}

impl std::error::Error for ToolError {}

impl From<serde_json::Error> for ToolError {
    fn from(error: serde_json::Error) -> Self {
        Self::Arguments(error)
    }
}

impl From<rrd_contract::ContractError> for ToolError {
    fn from(error: rrd_contract::ContractError) -> Self {
        Self::Identifier(error)
    }
}

impl From<rrd_engine::ServiceError> for ToolError {
    fn from(error: rrd_engine::ServiceError) -> Self {
        Self::Engine(error)
    }
}

impl From<rrd_client::Error> for ToolError {
    fn from(error: rrd_client::Error) -> Self {
        Self::Client(error)
    }
}
