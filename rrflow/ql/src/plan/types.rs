//! Bound queries, logical and physical operators, candidates and explanations.

use super::*;

pub type Parameters = BTreeMap<String, RuntimeValue>;
pub use rrflow_arrow::QueryFieldTypes;
pub(super) type FieldCatalog = QueryFieldTypes;
pub(super) type BuiltinFields = &'static [(&'static str, &'static [RuntimeValueType])];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundFilter {
    pub field: String,
    #[serde(default, skip_serializing_if = "ComparisonOperator::is_equal")]
    pub comparison: ComparisonOperator,
    pub value: RuntimeValue,
}

/// A WHERE condition beyond plain comparisons, with every value bound and
/// type-checked. Its meaning is two-valued, as `Condition`'s is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "condition", rename_all = "snake_case")]
pub enum BoundCondition {
    Compare(BoundFilter),
    In {
        field: String,
        values: Vec<RuntimeValue>,
    },
    Any {
        members: Vec<BoundCondition>,
    },
    All {
        members: Vec<BoundCondition>,
    },
    Not {
        member: Box<BoundCondition>,
    },
}

impl BoundCondition {
    /// Names every field the condition reads.
    pub(crate) fn fields(&self, read: &mut dyn FnMut(&str)) {
        match self {
            Self::Compare(filter) => read(&filter.field),
            Self::In { field, .. } => read(field),
            Self::Any { members } | Self::All { members } => {
                for member in members {
                    member.fields(read);
                }
            }
            Self::Not { member } => member.fields(read),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundQuery {
    pub contract_version: u16,
    pub read: ReadStamp,
    pub source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<Join>,
    pub valid_at: u64,
    pub known_at_cursor: u64,
    pub source_cursor: u64,
    pub version_sources: Vec<RuntimeVersionedSource>,
    pub field_types: QueryFieldTypes,
    pub filters: Vec<BoundFilter>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<BoundCondition>,
    pub projection: Projection,
    /// Every column computed per row before WHERE: the query's computed
    /// columns, then the hidden ones its totals and comparisons need.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub computed: Vec<BoundComputed>,
    /// Which groups are kept, over the grouped result's keys and totals.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub having: Option<BoundExpression>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<OrderKey>,
    pub limit: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    pub explain_contract: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub explain_analyze: bool,
    pub schema_revision: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearest: Option<BoundNearest>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub index_candidates: Vec<BoundIndexCandidate>,
    /// Scalar and BM25 indexes over this record source. Each has a commit
    /// binding from the moment it is defined, so its entries or postings are
    /// current at the head without a built artifact.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub commit_indexes: Vec<BoundCommitIndex>,
    /// Set when the newest state decides the statement at its known cursor
    /// and valid time and the catalogue did not read the table's versions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current: Option<BoundCurrentRows>,
}

/// A NEAREST ranking with its query vector resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundNearest {
    pub target: BoundNearestTarget,
    pub metric: crate::VectorMetric,
    /// The text ranking fused with the distance ranking, when FUSE is used.
    /// Absent, the plan and its digest are those of a plain NEAREST.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuse: Option<BoundFuse>,
}

/// A FUSE text ranking with its words bound and type-checked.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundFuse {
    pub text: BoundFilter,
    pub rank_constant: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BoundNearestTarget {
    /// A dense query vector, each component kept as its `f32` bits so the
    /// plan digest is exact.
    Dense { bits: Vec<u32> },
    /// A vector of the source kind, read at the query's stamp.
    Vector { reference: rrflow_core::RuntimeRef },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundCommitIndex {
    pub id: ProjectionId,
    pub kind: IndexKind,
    pub fields: Vec<String>,
    pub model: rrflow_core::RuntimeLogicalModel,
    /// Whether its entries decide at the statement's known cursor and valid
    /// time.
    pub holds: bool,
}

/// What a commit-bound index is asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "probe", rename_all = "snake_case")]
pub enum CommitIndexProbe {
    /// Equality on the index's leading fields.
    Scalar { values: Vec<RuntimeValue> },
    /// The query's only predicate, a MATCH on the index's field, ranked over
    /// every current document and cut at `top_k`.
    Bm25 {
        query: String,
        /// Whether a document needs any of the query's terms or every one.
        terms: crate::TermMatch,
        config: crate::Bm25Config,
        top_k: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundIndexCandidate {
    pub id: ProjectionId,
    pub generation: u64,
    pub source_cursor: u64,
    pub state: ProjectionState,
    pub config_digest: String,
    pub artifact_digest: String,
    pub built_valid_at: Option<u64>,
    /// Whether what was visible when it was built is what is visible at the
    /// statement's valid time.
    pub holds: bool,
    pub artifact_rows: Option<u64>,
    pub fields: Vec<String>,
    pub matched_prefix: usize,
    pub kind: IndexKind,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub predicates: Vec<BoundFilter>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "operator", rename_all = "snake_case")]
pub enum LogicalOperator {
    Scan {
        source: Source,
    },
    Join {
        source: Source,
        left_field: String,
        right_field: String,
        #[serde(default, skip_serializing_if = "crate::JoinKind::is_inner")]
        kind: crate::JoinKind,
    },
    /// Columns computed for every row after the join and before WHERE.
    Compute {
        columns: Vec<BoundComputed>,
    },
    /// The groups a grouped result keeps, before ORDER BY, OFFSET and LIMIT.
    Having {
        predicate: BoundExpression,
    },
    Temporal {
        valid_at: u64,
        known_at_cursor: u64,
    },
    Filter {
        predicates: Vec<BoundFilter>,
    },
    /// WHERE conjuncts beyond plain comparisons, evaluated with them.
    Condition {
        conditions: Vec<BoundCondition>,
    },
    /// Orders rows by the keys, then by identity.
    Sort {
        keys: Vec<OrderKey>,
    },
    Project {
        projection: Projection,
    },
    Limit {
        rows: usize,
    },
    /// Skips rows after ordering and before the limit.
    Offset {
        rows: usize,
    },
    /// Ranks admitted vectors by distance to a query vector; the ranking
    /// owns order, OFFSET and LIMIT.
    Nearest {
        nearest: BoundNearest,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogicalPlan {
    pub contract_version: u16,
    pub result_identity_version: u16,
    pub read: ReadStamp,
    pub schema_revision: u64,
    pub source_cursor: u64,
    pub version_sources: Vec<RuntimeVersionedSource>,
    pub field_types: QueryFieldTypes,
    pub operators: Vec<LogicalOperator>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub explain_analyze: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "operator", rename_all = "snake_case")]
pub enum PhysicalOperator {
    VersionedRead {
        sources: Vec<RuntimeVersionedSource>,
        exact: bool,
        stable_order: String,
    },
    /// Reads `sources` (each traversal's start identity plus any joined
    /// family), then expands every bounded traversal one breadth-first level
    /// at a time through temporal adjacency ranges and the identity
    /// histories of the relations they name.
    AdjacencyTraversal {
        sources: Vec<RuntimeVersionedSource>,
        exact: bool,
        stable_order: String,
    },
    MaterializedIndex {
        id: ProjectionId,
        kind: IndexKind,
        generation: u64,
        source_cursor: u64,
        schema_revision: u64,
        valid_at: u64,
        config_digest: String,
        artifact_digest: String,
        artifact_rows: u64,
        exact: bool,
        stable_order: String,
    },
    /// Narrows the read to the identities a commit-bound index selects at the
    /// head, then reads those identities' authenticated versions; every
    /// predicate is still evaluated.
    CommitIndexRead {
        id: ProjectionId,
        probe: CommitIndexProbe,
        model: rrflow_core::RuntimeLogicalModel,
        exact: bool,
        stable_order: String,
    },
    /// Reads the current copies of one table, or of a range of its
    /// identities, in pages while the statement is evaluated, and then the
    /// authenticated version of each row it returns.
    CurrentRowsRead {
        model: rrflow_core::RuntimeLogicalModel,
        sources: Vec<RuntimeVersionedSource>,
        exact: bool,
        stable_order: String,
    },
    /// Answers from the number of rows commits keep for the table. Nothing is
    /// evaluated after it.
    TableStatisticsRead {
        sources: Vec<RuntimeVersionedSource>,
        exact: bool,
        stable_order: String,
    },
    DataFusionEvaluate,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidatePath {
    pub name: String,
    pub selected: bool,
    pub exact: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutionContract {
    pub read_manifest: String,
    pub scope: String,
    pub valid_at: u64,
    pub known_at_cursor: u64,
    pub source_cursor: u64,
    pub schema_revision: u64,
    pub exact: bool,
    pub deterministic_order: String,
    pub read_authentication: String,
    pub read_budget_unit: String,
    pub network_required: bool,
    pub gpu_required: bool,
    pub authorization_boundary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanExplanation {
    pub contract: ExecutionContract,
    pub candidates: Vec<CandidatePath>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PhysicalPlan {
    pub logical: LogicalPlan,
    pub operators: Vec<PhysicalOperator>,
    pub explanation: PlanExplanation,
    pub digest: String,
}
