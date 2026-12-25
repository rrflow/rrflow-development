//! What one step of a case observed on the wire.

use serde::{Deserialize, Serialize};

/// The answer to one step. Two servers agree on a step when their
/// observations are equal; an error's message is kept for the reader and is
/// not part of that comparison.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Observation {
    /// The result sets, in the order the server sent them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub results: Vec<ResultSet>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorSeen>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResultSet {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// The type of each column as the server named it; only the extended
    /// protocol reports it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<String>,
    /// Text values from the simple protocol, or the hexadecimal of each binary
    /// value from the extended protocol. `None` is SQL NULL.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<Vec<Option<String>>>,
    /// Rows the command reported as affected or returned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub affected: Option<u64>,
    /// How many rows each fetch from a suspended portal returned.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fetches: Vec<usize>,
    /// What a `COPY ... TO STDOUT` sent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub copied_out: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ErrorSeen {
    pub sqlstate: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub schema: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub table: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub constraint: Option<String>,
    /// For the reader only.
    #[serde(default)]
    pub message: String,
}

impl PartialEq for ErrorSeen {
    fn eq(&self, other: &Self) -> bool {
        self.sqlstate == other.sqlstate
            && self.position == other.position
            && self.schema == other.schema
            && self.table == other.table
            && self.column == other.column
            && self.constraint == other.constraint
    }
}

impl PartialEq for Observation {
    fn eq(&self, other: &Self) -> bool {
        self.results == other.results && self.error == other.error
    }
}

impl Observation {
    pub fn failed(error: ErrorSeen) -> Self {
        Self {
            results: Vec::new(),
            error: Some(error),
        }
    }

    /// The same observation with every result's rows in one fixed order, for
    /// a step whose statement promises no order.
    pub fn as_multiset(mut self) -> Self {
        for result in &mut self.results {
            result.rows.sort();
        }
        self
    }

    /// Only what a statement's shape fixes: its columns, their types and how
    /// many rows came back. For values that differ from run to run.
    pub fn shape(mut self) -> Self {
        for result in &mut self.results {
            let count = result.rows.len();
            result.rows = vec![vec![Some(format!("{count} rows"))]];
            result.copied_out = None;
        }
        self
    }
}
