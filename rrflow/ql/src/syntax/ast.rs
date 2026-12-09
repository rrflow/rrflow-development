//! The rrflowQL syntax tree: queries, joins, sources, selectors, filters, projections and transaction programs.

use super::*;

pub const QUERY_CONTRACT_VERSION: u16 = 1;
pub const MAX_TRAVERSAL_DEPTH: u16 = 32;
pub const MAX_TRANSACTION_STATEMENTS: usize = 256;
pub const MAX_TRANSACTION_PROGRAM_BYTES: usize = 64 * 1024;
/// Bounds on one WHERE clause: its condition nodes, how deeply they nest, and
/// the values one IN lists. They bound parse recursion and plan size.
pub const MAX_CONDITION_NODES: usize = 256;
pub const MAX_CONDITION_DEPTH: usize = 32;
pub const MAX_IN_VALUES: usize = 1024;
pub const MAX_ORDER_KEYS: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    pub contract_version: u16,
    pub source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub join: Option<Join>,
    pub temporal: TemporalSelector,
    /// The plain comparisons WHERE requires, joined by AND. Index, identity
    /// and commit-index planning read only these.
    #[serde(default)]
    pub filters: Vec<Filter>,
    /// The other conjuncts of WHERE: OR, NOT and IN. They only narrow what
    /// `filters` admits and are evaluated with them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<Condition>,
    /// Ranks the admitted vectors by distance to a query vector.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nearest: Option<Nearest>,
    pub projection: Projection,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub order: Vec<OrderKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    #[serde(default)]
    pub explain_contract: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub explain_analyze: bool,
}

impl Query {
    pub fn new(source: Source, temporal: TemporalSelector) -> Self {
        Self {
            contract_version: QUERY_CONTRACT_VERSION,
            source,
            join: None,
            temporal,
            filters: Vec::new(),
            conditions: Vec::new(),
            nearest: None,
            projection: Projection::All,
            order: Vec::new(),
            limit: None,
            offset: None,
            explain_contract: false,
            explain_analyze: false,
        }
    }

    pub fn validate(&self) -> Result<(), ParseError> {
        if self.contract_version != QUERY_CONTRACT_VERSION {
            return Err(ParseError::new(
                0,
                format!(
                    "unsupported query contract version {}",
                    self.contract_version
                ),
            ));
        }
        if self.limit == Some(0) {
            return Err(ParseError::new(0, "LIMIT must be greater than zero"));
        }
        if self.explain_contract && self.explain_analyze {
            return Err(ParseError::new(
                0,
                "EXPLAIN CONTRACT and EXPLAIN ANALYZE are mutually exclusive",
            ));
        }
        if matches!(
            &self.source,
            Source::Traversal { max_depth, .. }
                if !(1..=MAX_TRAVERSAL_DEPTH).contains(max_depth)
        ) {
            return Err(ParseError::new(
                0,
                format!("traversal depth must be in 1..={MAX_TRAVERSAL_DEPTH}"),
            ));
        }
        for source in std::iter::once(&self.source).chain(self.join.iter().map(|join| &join.source))
        {
            match source {
                Source::Traversal { edge_filters, .. } => validate_edge_filters(edge_filters)?,
                Source::Pattern { steps, .. } => validate_pattern(steps)?,
                _ => {}
            }
        }
        if let Some(join) = &self.join {
            validate_field(&join.left_field, 0)?;
            validate_field(&join.right_field, 0)?;
        }
        validate_walk_starts(&self.source, self.join.as_ref())?;
        if let Projection::Fields(fields) = &self.projection {
            if fields.is_empty() {
                return Err(ParseError::new(0, "PROJECT requires at least one field"));
            }
            for field in fields {
                validate_field(field, 0)?;
            }
        }
        for filter in &self.filters {
            filter.validate()?;
        }
        let mut nodes = 0;
        for condition in &self.conditions {
            // The parser keeps plain comparisons in `filters` and splits a
            // top-level AND; any other shape has two spellings.
            if matches!(condition, Condition::Compare(_) | Condition::All { .. }) {
                return Err(ParseError::new(
                    0,
                    "a plain comparison or AND at the top of WHERE belongs in filters",
                ));
            }
            condition.validate(1, &mut nodes)?;
        }
        if self.order.len() > MAX_ORDER_KEYS {
            return Err(ParseError::new(
                0,
                format!("ORDER BY takes at most {MAX_ORDER_KEYS} keys"),
            ));
        }
        let mut ordered = std::collections::BTreeSet::new();
        for key in &self.order {
            validate_field(&key.field, 0)?;
            if !ordered.insert(&key.field) {
                return Err(ParseError::new(
                    0,
                    format!("ORDER BY names {:?} twice", key.field),
                ));
            }
        }
        if !self.order.is_empty()
            && self
                .filters
                .iter()
                .any(|filter| filter.comparison.is_match())
        {
            return Err(ParseError::new(
                0,
                "ORDER BY cannot reorder a MATCH ranking; the BM25 score orders it",
            ));
        }
        if let Projection::Aggregate(aggregation) = &self.projection {
            aggregation.validate(self)?;
        }
        if let Some(nearest) = &self.nearest {
            nearest.validate(self)?;
        }
        Ok(())
    }

    pub fn canonical(&self) -> String {
        let mut out = format!("FROM {}", self.source.canonical());
        if let Some(join) = &self.join {
            out.push_str(" JOIN ");
            out.push_str(&join.source.canonical());
            out.push_str(" ON ");
            out.push_str(&join.left_field);
            out.push_str(" = ");
            out.push_str(&join.right_field);
        }
        out.push_str(" AT VALID ");
        out.push_str(&self.temporal.valid_at.canonical());
        out.push_str(" KNOWN ");
        out.push_str(&self.temporal.known_at.canonical());
        if !self.filters.is_empty() || !self.conditions.is_empty() {
            out.push_str(" WHERE ");
            let mut first = true;
            for filter in &self.filters {
                if !std::mem::take(&mut first) {
                    out.push_str(" AND ");
                }
                filter.canonical_into(&mut out);
            }
            for condition in &self.conditions {
                if !std::mem::take(&mut first) {
                    out.push_str(" AND ");
                }
                condition.canonical_member(&mut out, false);
            }
        }
        if let Some(nearest) = &self.nearest {
            nearest.canonical_into(&mut out);
        }
        out.push_str(" PROJECT ");
        self.projection.canonical_into(&mut out);
        if !self.order.is_empty() {
            out.push_str(" ORDER BY ");
            out.push_str(
                &self
                    .order
                    .iter()
                    .map(OrderKey::canonical)
                    .collect::<Vec<_>>()
                    .join(", "),
            );
        }
        if let Some(limit) = self.limit {
            out.push_str(&format!(" LIMIT {limit}"));
        }
        if let Some(offset) = self.offset {
            out.push_str(&format!(" OFFSET {offset}"));
        }
        if self.explain_contract {
            out.push_str(" EXPLAIN CONTRACT");
        } else if self.explain_analyze {
            out.push_str(" EXPLAIN ANALYZE");
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Join {
    pub source: Source,
    pub left_field: String,
    pub right_field: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "family", rename_all = "snake_case")]
pub enum Source {
    Record {
        kind: RuntimeType,
    },
    Relation {
        kind: RuntimeType,
    },
    Event {
        kind: RuntimeType,
    },
    Series {
        kind: RuntimeType,
    },
    Geo {
        kind: RuntimeType,
    },
    Vector {
        kind: RuntimeType,
    },
    Traversal {
        relation: RuntimeType,
        start: WalkStart,
        /// With a target the traversal is a shortest-path search: it stops
        /// expanding once the target is reached and yields only its row.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        target: Option<RuntimeRef>,
        direction: TraversalDirection,
        max_depth: u16,
        /// Comparisons every edge must pass to be walked, joined by AND.
        /// Values are literals; a failing edge is not followed.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        edge_filters: Vec<Filter>,
    },
    /// Every path from `start` that takes each step's edge in order, never
    /// the same edge twice.
    Pattern {
        start: WalkStart,
        steps: Vec<PatternStep>,
    },
    Claim {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        predicate: Option<Predicate>,
    },
    /// The schema in force at the known cursor, described from inside the
    /// language: one row per table, domain or category. A schema has no valid
    /// time, so `AT VALID` does not narrow these rows.
    Schema {
        section: SchemaSection,
    },
}

impl Source {
    /// A traversal or a pattern: a source read by walking edges from a start.
    pub fn walks_graph(&self) -> bool {
        matches!(self, Self::Traversal { .. } | Self::Pattern { .. })
    }

    fn canonical(&self) -> String {
        match self {
            Self::Record { kind } => format!("record:{kind}"),
            Self::Relation { kind } => format!("relation:{kind}"),
            Self::Event { kind } => format!("event:{kind}"),
            Self::Series { kind } => format!("series:{kind}"),
            Self::Geo { kind } => format!("geo:{kind}"),
            Self::Vector { kind } => format!("vector:{kind}"),
            Self::Traversal {
                relation,
                start,
                target,
                direction,
                max_depth,
                edge_filters,
            } => format!(
                "traverse:{relation} START {}{} DIRECTION {} DEPTH {max_depth}{}",
                start.canonical(),
                target
                    .as_ref()
                    .map(|target| format!(
                        " TO {}:{}",
                        target.kind,
                        traversal_id(target.id.as_str())
                    ))
                    .unwrap_or_default(),
                direction.canonical(),
                {
                    let mut out = String::new();
                    edge_filters_into(edge_filters, &mut out);
                    out
                }
            ),
            Self::Pattern { start, steps } => {
                let mut out = format!("pattern START {}", start.canonical());
                for step in steps {
                    step.canonical_into(&mut out);
                }
                out
            }
            Self::Claim {
                predicate: Some(predicate),
            } => format!("claim:{predicate}"),
            Self::Claim { predicate: None } => "claim".into(),
            Self::Schema { section } => format!("schema:{}", section.as_str()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TraversalDirection {
    Outgoing,
    Incoming,
    Both,
}

impl TraversalDirection {
    pub(super) fn canonical(self) -> &'static str {
        match self {
            Self::Outgoing => "OUTGOING",
            Self::Incoming => "INCOMING",
            Self::Both => "BOTH",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemporalSelector {
    pub valid_at: TimeExpr,
    pub known_at: CursorExpr,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum TimeExpr {
    Literal(u64),
    Parameter(String),
}

impl TimeExpr {
    fn canonical(&self) -> String {
        match self {
            Self::Literal(value) => value.to_string(),
            Self::Parameter(value) => format!("${value}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum CursorExpr {
    Head,
    Literal(u64),
    Parameter(String),
}

impl CursorExpr {
    fn canonical(&self) -> String {
        match self {
            Self::Head => "HEAD".into(),
            Self::Literal(value) => value.to_string(),
            Self::Parameter(value) => format!("${value}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Filter {
    pub field: String,
    #[serde(default, skip_serializing_if = "ComparisonOperator::is_equal")]
    pub comparison: ComparisonOperator,
    pub value: ValueExpr,
}

impl Filter {
    pub(super) fn validate(&self) -> Result<(), ParseError> {
        validate_field(&self.field, 0)?;
        self.value.validate()
    }

    pub(super) fn canonical_into(&self, out: &mut String) {
        out.push_str(&self.field);
        out.push(' ');
        out.push_str(self.comparison.canonical());
        out.push(' ');
        out.push_str(&self.value.canonical());
    }
}

/// A WHERE condition other than one plain comparison joined by AND. Its
/// meaning is two-valued, like `!=`: a null field is unequal to every value,
/// so NOT inverts exactly and never leaves a row undecided.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "condition", rename_all = "snake_case")]
pub enum Condition {
    Compare(Filter),
    /// The field equals one of the values; `null` among them matches a null field.
    In {
        field: String,
        values: Vec<ValueExpr>,
    },
    /// OR over two or more members.
    Any {
        members: Vec<Condition>,
    },
    /// AND over two or more members, inside an OR or a NOT.
    All {
        members: Vec<Condition>,
    },
    Not {
        member: Box<Condition>,
    },
}

impl Condition {
    fn validate(&self, depth: usize, nodes: &mut usize) -> Result<(), ParseError> {
        *nodes += 1;
        if *nodes > MAX_CONDITION_NODES {
            return Err(ParseError::new(
                0,
                format!("WHERE holds more than {MAX_CONDITION_NODES} conditions"),
            ));
        }
        if depth > MAX_CONDITION_DEPTH {
            return Err(ParseError::new(
                0,
                format!("WHERE nests deeper than {MAX_CONDITION_DEPTH}"),
            ));
        }
        match self {
            Self::Compare(filter) => {
                if filter.comparison.is_match() {
                    return Err(ParseError::new(
                        0,
                        "MATCH must stand alone in the AND of WHERE, not inside OR, NOT or parentheses",
                    ));
                }
                filter.validate()
            }
            Self::In { field, values } => {
                validate_field(field, 0)?;
                if values.is_empty() || values.len() > MAX_IN_VALUES {
                    return Err(ParseError::new(
                        0,
                        format!("IN takes 1..={MAX_IN_VALUES} values"),
                    ));
                }
                values.iter().try_for_each(ValueExpr::validate)
            }
            Self::Any { members } | Self::All { members } => {
                if members.len() < 2 {
                    return Err(ParseError::new(
                        0,
                        "OR and AND join at least two conditions",
                    ));
                }
                for member in members {
                    if std::mem::discriminant(member) == std::mem::discriminant(self) {
                        return Err(ParseError::new(
                            0,
                            "an OR inside an OR, or an AND inside an AND, is written as one",
                        ));
                    }
                    member.validate(depth + 1, nodes)?;
                }
                Ok(())
            }
            Self::Not { member } => member.validate(depth + 1, nodes),
        }
    }

    /// Every field this condition reads.
    pub fn fields(&self) -> Vec<&str> {
        match self {
            Self::Compare(filter) => vec![filter.field.as_str()],
            Self::In { field, .. } => vec![field.as_str()],
            Self::Any { members } | Self::All { members } => {
                members.iter().flat_map(Self::fields).collect()
            }
            Self::Not { member } => member.fields(),
        }
    }

    /// Writes this condition where it is joined to others by AND (`inside_or`
    /// false) or by OR (`inside_or` true); an OR is parenthesized under AND.
    fn canonical_member(&self, out: &mut String, inside_or: bool) {
        match self {
            Self::Compare(filter) => filter.canonical_into(out),
            Self::In { field, values } => {
                out.push_str(field);
                out.push_str(" IN (");
                out.push_str(
                    &values
                        .iter()
                        .map(ValueExpr::canonical)
                        .collect::<Vec<_>>()
                        .join(", "),
                );
                out.push(')');
            }
            Self::Any { members } => {
                if !inside_or {
                    out.push('(');
                }
                for (index, member) in members.iter().enumerate() {
                    if index > 0 {
                        out.push_str(" OR ");
                    }
                    member.canonical_member(out, true);
                }
                if !inside_or {
                    out.push(')');
                }
            }
            Self::All { members } => {
                for (index, member) in members.iter().enumerate() {
                    if index > 0 {
                        out.push_str(" AND ");
                    }
                    member.canonical_member(out, false);
                }
            }
            Self::Not { member } => {
                out.push_str("NOT ");
                if matches!(**member, Self::All { .. }) {
                    out.push('(');
                    member.canonical_member(out, false);
                    out.push(')');
                } else {
                    member.canonical_member(out, false);
                }
            }
        }
    }
}

/// One ORDER BY key. Rows tie-break on their identity after the last key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrderKey {
    pub field: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub descending: bool,
    /// PostgreSQL's default places nulls after every value ascending and
    /// before every value descending.
    pub nulls_first: bool,
}

impl OrderKey {
    pub fn new(field: impl Into<String>, descending: bool) -> Self {
        Self {
            field: field.into(),
            descending,
            nulls_first: descending,
        }
    }

    fn canonical(&self) -> String {
        let mut out = format!(
            "{} {}",
            self.field,
            if self.descending { "DESC" } else { "ASC" }
        );
        if self.nulls_first != self.descending {
            out.push_str(if self.nulls_first {
                " NULLS FIRST"
            } else {
                " NULLS LAST"
            });
        }
        out
    }

    /// The key with its null placement always stated, as plans name it.
    pub fn describe(&self) -> String {
        format!(
            "{} {} NULLS {}",
            self.field,
            if self.descending { "DESC" } else { "ASC" },
            if self.nulls_first { "FIRST" } else { "LAST" }
        )
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ComparisonOperator {
    #[default]
    Equal,
    NotEqual,
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    /// BM25 ranking of the documents holding any of the query's terms.
    Match,
    /// BM25 ranking of only the documents holding every query term.
    MatchAll,
}

impl ComparisonOperator {
    pub fn is_equal(&self) -> bool {
        *self == Self::Equal
    }

    pub fn is_ordering(self) -> bool {
        matches!(
            self,
            Self::LessThan | Self::LessThanOrEqual | Self::GreaterThan | Self::GreaterThanOrEqual
        )
    }

    pub fn is_match(self) -> bool {
        matches!(self, Self::Match | Self::MatchAll)
    }

    /// The documents a MATCH admits; `None` for every other comparison.
    pub fn term_match(self) -> Option<crate::TermMatch> {
        match self {
            Self::Match => Some(crate::TermMatch::Any),
            Self::MatchAll => Some(crate::TermMatch::All),
            _ => None,
        }
    }

    fn canonical(self) -> &'static str {
        match self {
            Self::Equal => "=",
            Self::NotEqual => "!=",
            Self::LessThan => "<",
            Self::LessThanOrEqual => "<=",
            Self::GreaterThan => ">",
            Self::GreaterThanOrEqual => ">=",
            Self::Match => "MATCH",
            Self::MatchAll => "MATCH ALL",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum ValueExpr {
    Literal(RuntimeValue),
    Parameter(String),
}

impl ValueExpr {
    fn validate(&self) -> Result<(), ParseError> {
        match self {
            Self::Literal(
                RuntimeValue::Null
                | RuntimeValue::Bool(_)
                | RuntimeValue::Integer(_)
                | RuntimeValue::Unsigned(_)
                | RuntimeValue::String(_),
            )
            | Self::Parameter(_) => Ok(()),
            Self::Literal(_) => Err(ParseError::new(
                0,
                "this query contract only supports scalar filter literals",
            )),
        }
    }

    fn canonical(&self) -> String {
        match self {
            Self::Parameter(value) => format!("${value}"),
            Self::Literal(RuntimeValue::Null) => "null".into(),
            Self::Literal(RuntimeValue::Bool(value)) => value.to_string(),
            Self::Literal(RuntimeValue::Integer(value)) => value.to_string(),
            Self::Literal(RuntimeValue::Unsigned(value)) => value.to_string(),
            Self::Literal(RuntimeValue::String(value)) => quote(value),
            Self::Literal(value) => quote(&format!("{value:?}")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransactionDisposition {
    Commit,
    Cancel,
}

/// A bounded rrflowQL transaction program. Mutation payloads remain typed
/// bindings so the language never invents a second serialization contract for
/// the canonical transaction mutation vocabulary. Schema statements come
/// first and lower into the one schema revision the program commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransactionProgram {
    pub contract_version: u16,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schema: Vec<SchemaStatement>,
    pub mutation_bindings: Vec<String>,
    pub disposition: TransactionDisposition,
}

impl TransactionProgram {
    pub fn validate(&self) -> Result<(), ParseError> {
        if self.contract_version != QUERY_CONTRACT_VERSION {
            return Err(ParseError::new(
                0,
                format!(
                    "unsupported transaction-program contract version {}",
                    self.contract_version
                ),
            ));
        }
        let statements = self.schema.len() + self.mutation_bindings.len();
        if statements == 0 || statements > MAX_TRANSACTION_STATEMENTS {
            return Err(ParseError::new(
                0,
                format!("transaction program requires 1..={MAX_TRANSACTION_STATEMENTS} statements"),
            ));
        }
        let mut unique = std::collections::BTreeSet::new();
        for binding in &self.mutation_bindings {
            validate_field(binding, 0)?;
            if !unique.insert(binding) {
                return Err(ParseError::new(
                    0,
                    format!("duplicate mutation binding ${binding}"),
                ));
            }
        }
        Ok(())
    }

    pub fn canonical(&self) -> String {
        let mut statements =
            Vec::with_capacity(self.schema.len() + self.mutation_bindings.len() + 2);
        statements.push("BEGIN".to_owned());
        statements.extend(self.schema.iter().map(SchemaStatement::canonical));
        statements.extend(
            self.mutation_bindings
                .iter()
                .map(|binding| format!("MUTATE ${binding}")),
        );
        statements.push(
            match self.disposition {
                TransactionDisposition::Commit => "COMMIT",
                TransactionDisposition::Cancel => "CANCEL",
            }
            .to_owned(),
        );
        format!("{};", statements.join("; "))
    }
}
