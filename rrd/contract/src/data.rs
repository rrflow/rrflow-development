//! Data values, schemas, organisation and snapshots.

use crate::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type DataValue = QueryValue;
pub type DataProperties = BTreeMap<String, DataValue>;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataReference {
    pub kind: CanonicalId,
    pub id: CanonicalId,
}

/// Stable target identity for CRUD and retirement. Append-only events are
/// addressed by their authenticated-log cursor instead of a fabricated user
/// identifier.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "identity", rename_all = "snake_case", deny_unknown_fields)]
pub enum DataTarget {
    Reference { reference: DataReference },
    Event { kind: CanonicalId, cursor: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DataLogicalModel {
    Document,
    Relational,
    GraphNode,
    GraphRelation,
    KeyValue,
    Vector,
    Event,
    TimeSeries,
    Geo,
    Object,
    ReasoningClaim,
    ReasoningRecord,
    ReasoningEvent,
    LifecycleRecord,
    LifecycleEvent,
}

/// Largest catalogue a client may send or read, in bytes of rrflowQL text.
pub const MAX_DATA_SCHEMA_BYTES: usize = 1024 * 1024;

/// One engram's table catalogue, written as rrflowQL schema statements
/// (`TABLE`, `DOMAIN`, `CATEGORY`, `TAG`, `KIND`, `COLLECTION`). rrflowQL
/// parses, validates and prints it; the contract only bounds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataSchema {
    pub revision: u64,
    pub migration: String,
    pub statements: String,
}

impl DataSchema {
    pub fn validate(&self) -> Result<()> {
        if self.revision == 0 || self.migration.trim().is_empty() {
            return invalid("data schema requires a positive revision and migration description");
        }
        if self.statements.trim().is_empty() {
            return invalid("data schema requires rrflowQL schema statements");
        }
        if self.statements.len() > MAX_DATA_SCHEMA_BYTES
            || self.migration.len() > MAX_DATA_SCHEMA_BYTES
        {
            return invalid(format!(
                "data schema text may hold at most {MAX_DATA_SCHEMA_BYTES} bytes"
            ));
        }
        if self.statements.contains('\0') || self.migration.contains('\0') {
            return invalid("data schema text cannot contain NUL");
        }
        Ok(())
    }
}

/// Bounded, authenticated catalogue discovery for database administration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadDataSchema {
    pub scope: String,
    pub max_storage_keys: u32,
}

impl ReadDataSchema {
    pub fn validate(&self) -> Result<()> {
        if self.scope.is_empty() || self.scope.len() > MAX_ID_BYTES || self.scope.contains('\0') {
            return invalid("data schema scope is invalid");
        }
        if self.max_storage_keys == 0 || self.max_storage_keys > MAX_DATA_SNAPSHOT_STORAGE_KEYS {
            return invalid("data schema storage key budget is out of bounds");
        }
        Ok(())
    }
}

/// The two families of which every commit counts the rows.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DataTableFamily {
    Record,
    Relation,
}

/// What commits kept about one table, as of the cursor of its snapshot. A
/// statement names the table as `family:kind`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataTable {
    pub family: DataTableFamily,
    pub kind: String,
    /// Rows that have no end.
    pub rows: u64,
    /// Bytes stored for the newest version of every row.
    pub bytes: u64,
    /// The valid time from which on `rows` is what a statement finds.
    pub exact_from: u64,
    /// The cursor of the table's last change.
    pub changed_at_cursor: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataSchemaSnapshot {
    pub scope: String,
    pub known_at_cursor: u64,
    pub read_manifest_sha256: String,
    pub schema: Option<DataSchema>,
    /// Every table anything was ever written to, by family and kind.
    pub tables: Vec<DataTable>,
    pub read_evidence: ReadEvidence,
}

impl DataSchemaSnapshot {
    pub fn validate(&self) -> Result<()> {
        ReadDataSchema {
            scope: self.scope.clone(),
            max_storage_keys: 1,
        }
        .validate()?;
        validate_sha256(&self.read_manifest_sha256, "schema read manifest")?;
        self.read_evidence.validate()?;
        if let Some(schema) = &self.schema {
            schema.validate()?;
        }
        if self
            .tables
            .iter()
            .any(|table| table.kind.is_empty() || table.changed_at_cursor > self.known_at_cursor)
        {
            return invalid("a table of the data schema has no name or changed after the snapshot");
        }
        if !self
            .tables
            .is_sorted_by(|left, right| (left.family, &left.kind) < (right.family, &right.kind))
        {
            return invalid(
                "the tables of a data schema are ordered by family and kind, each once",
            );
        }
        Ok(())
    }
}

/// Bounded request for one all-model snapshot at the engine's current
/// authenticated transaction cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReadDataSnapshot {
    pub valid_at: u64,
    pub max_storage_keys: u32,
}

impl ReadDataSnapshot {
    pub fn validate(&self) -> Result<()> {
        if self.valid_at == 0 {
            return invalid("data snapshot valid_at must be greater than zero");
        }
        if self.max_storage_keys == 0 || self.max_storage_keys > MAX_DATA_SNAPSHOT_STORAGE_KEYS {
            return invalid(format!(
                "data snapshot max_storage_keys must be in 1..={MAX_DATA_SNAPSHOT_STORAGE_KEYS}"
            ));
        }
        Ok(())
    }
}

/// One current value in an all-model snapshot. `value` uses the same exact
/// typed vocabulary as writes; the wrapper supplies the catalogue model and
/// stable reference (including cursor-derived event identities).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataSnapshotEntry {
    pub model: DataLogicalModel,
    pub target: DataTarget,
    pub value: TransactionMutation,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataSnapshot {
    pub scope: String,
    pub valid_at: u64,
    pub known_at_cursor: u64,
    pub schema_revision: u64,
    pub read_manifest_sha256: String,
    pub selected_versions: u64,
    pub read_evidence: ReadEvidence,
    pub entries: Vec<DataSnapshotEntry>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DataVectorValue {
    Dense {
        values: Vec<f32>,
    },
    Sparse {
        dimensions: u32,
        indices: Vec<u32>,
        values: Vec<f32>,
    },
    MultiDense {
        dimensions: u32,
        vectors: Vec<Vec<f32>>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DataVectorNormalization {
    None,
    UnitL2,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataEmbeddingProvenance {
    pub source_sha256: String,
    pub model: String,
    pub model_sha256: String,
    pub dimensions: u32,
    pub normalization: DataVectorNormalization,
    #[serde(default)]
    pub generation_parameters: DataProperties,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum DataSeriesValue {
    Integer(i64),
    Unsigned(u64),
    Decimal(String),
    Bool(bool),
    String(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataGeoPoint {
    pub longitude: f64,
    pub latitude: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum DataGeoValue {
    Point {
        point: DataGeoPoint,
    },
    BoundingBox {
        southwest: DataGeoPoint,
        northeast: DataGeoPoint,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DataObjectReceipt {
    pub backend: String,
    pub key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub etag: Option<String>,
}
