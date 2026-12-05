//! What a query returns: every field, named fields, or totals over groups.
//!
//! ```text
//! FROM record:task AT VALID 9 KNOWN HEAD PROJECT team, COUNT(*), SUM(points) AS total GROUP BY team ORDER BY total DESC
//! ```
//!
//! WHERE narrows the rows before they are grouped. A query with totals and no
//! GROUP BY returns exactly one row, even when no row is admitted.

use super::*;

/// At most this many GROUP BY keys.
pub const MAX_GROUP_KEYS: usize = 8;
/// At most this many totals in one PROJECT.
pub const MAX_AGGREGATES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "fields", rename_all = "snake_case")]
pub enum Projection {
    All,
    Fields(Vec<String>),
    /// Rows grouped by their keys, one row per group holding its keys and
    /// its totals. With no keys, one row over every admitted row.
    Aggregate(Aggregation),
}

impl Projection {
    /// `COUNT(*)` alone: one row holding how many rows every predicate admits.
    pub fn count() -> Self {
        Self::Aggregate(Aggregation {
            group_by: Vec::new(),
            outputs: vec![Aggregate::new(AggregateFunction::Count, None)],
        })
    }

    pub fn is_aggregate(&self) -> bool {
        matches!(self, Self::Aggregate(_))
    }

    pub(super) fn canonical_into(&self, out: &mut String) {
        match self {
            Self::All => out.push('*'),
            Self::Fields(fields) => out.push_str(&fields.join(", ")),
            Self::Aggregate(aggregation) => {
                let mut items = aggregation.group_by.clone();
                items.extend(aggregation.outputs.iter().map(Aggregate::canonical));
                out.push_str(&items.join(", "));
                if !aggregation.group_by.is_empty() {
                    out.push_str(" GROUP BY ");
                    out.push_str(&aggregation.group_by.join(", "));
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aggregation {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub group_by: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<Aggregate>,
}

impl Aggregation {
    /// The source fields the groups and totals read.
    pub fn reads(&self) -> impl Iterator<Item = &str> {
        self.group_by.iter().map(String::as_str).chain(
            self.outputs
                .iter()
                .filter_map(|output| output.field.as_deref()),
        )
    }

    /// The total named `name` in the result, if one is.
    pub fn output(&self, name: &str) -> Option<&Aggregate> {
        self.outputs.iter().find(|output| output.alias == name)
    }

    /// `COUNT(*)` alone or beside other `COUNT(*)`s, with no groups: the only
    /// totals a MATCH ranking answers.
    pub fn counts_rows_only(&self) -> bool {
        self.group_by.is_empty()
            && self
                .outputs
                .iter()
                .all(|output| output.function == AggregateFunction::Count && output.field.is_none())
    }

    pub(super) fn validate(&self, query: &Query) -> Result<(), ParseError> {
        if self.group_by.is_empty() && self.outputs.is_empty() {
            return Err(ParseError::new(0, "an aggregation needs a key or a total"));
        }
        if self.group_by.len() > MAX_GROUP_KEYS {
            return Err(ParseError::new(
                0,
                format!("GROUP BY takes at most {MAX_GROUP_KEYS} keys"),
            ));
        }
        if self.outputs.len() > MAX_AGGREGATES {
            return Err(ParseError::new(
                0,
                format!("PROJECT takes at most {MAX_AGGREGATES} totals"),
            ));
        }
        let mut names = std::collections::BTreeSet::new();
        for key in &self.group_by {
            validate_field(key, 0)?;
            if !names.insert(key.as_str()) {
                return Err(ParseError::new(0, format!("GROUP BY names {key:?} twice")));
            }
        }
        for output in &self.outputs {
            match (&output.field, output.function) {
                (None, AggregateFunction::Count) => {}
                (None, function) => {
                    return Err(ParseError::new(
                        0,
                        format!("{}(*) is not defined; name a field", function.keyword()),
                    ))
                }
                (Some(field), _) => validate_field(field, 0)?,
            }
            validate_field(&output.alias, 0)?;
            if !names.insert(output.alias.as_str()) {
                return Err(ParseError::new(
                    0,
                    format!(
                        "the result names {:?} twice; give a total its own AS name",
                        output.alias
                    ),
                ));
            }
        }
        if query
            .filters
            .iter()
            .any(|filter| filter.comparison.is_match())
            && !self.counts_rows_only()
        {
            return Err(ParseError::new(
                0,
                "a MATCH ranking takes COUNT(*) alone; GROUP BY and other totals over MATCH are not built",
            ));
        }
        if self.group_by.is_empty() {
            if !query.order.is_empty() || query.limit.is_some() || query.offset.is_some() {
                return Err(ParseError::new(
                    0,
                    "totals without GROUP BY return one row; ORDER BY, LIMIT and OFFSET do not apply to it",
                ));
            }
            return Ok(());
        }
        for key in &query.order {
            let total = self.output(&key.field);
            if !self.group_by.contains(&key.field) && total.is_none() {
                return Err(ParseError::new(
                    0,
                    format!(
                        "ORDER BY {:?} names neither a GROUP BY key nor a total",
                        key.field
                    ),
                ));
            }
            if total.is_some_and(|total| total.function == AggregateFunction::Avg) {
                return Err(ParseError::new(
                    0,
                    "ORDER BY an AVG is not built; order by its SUM or COUNT",
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AggregateFunction {
    /// Rows, or with a field, the rows where it is not null.
    Count,
    /// The exact sum of an integer or unsigned field; null when no value is.
    Sum,
    Min,
    Max,
    /// The sum divided by the count of values, as a decimal rounded half away
    /// from zero to [`AVG_SCALE`] places; null when no value is.
    Avg,
}

/// Fractional digits an AVG carries.
pub const AVG_SCALE: u32 = 12;

impl AggregateFunction {
    const ALL: [Self; 5] = [Self::Count, Self::Sum, Self::Min, Self::Max, Self::Avg];

    pub fn keyword(self) -> &'static str {
        match self {
            Self::Count => "COUNT",
            Self::Sum => "SUM",
            Self::Min => "MIN",
            Self::Max => "MAX",
            Self::Avg => "AVG",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Count => "count",
            Self::Sum => "sum",
            Self::Min => "min",
            Self::Max => "max",
            Self::Avg => "avg",
        }
    }
}

/// One total: `function` over `field` (`None` only for `COUNT(*)`), named
/// `alias` in the result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aggregate {
    pub function: AggregateFunction,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    pub alias: String,
}

impl Aggregate {
    /// A total under its default name: `count` for `COUNT(*)`, otherwise the
    /// function and the field, as in `sum_points`.
    pub fn new(function: AggregateFunction, field: Option<String>) -> Self {
        let alias = default_alias(function, field.as_deref());
        Self {
            function,
            field,
            alias,
        }
    }

    fn canonical(&self) -> String {
        let mut out = format!(
            "{}({})",
            self.function.keyword(),
            self.field.as_deref().unwrap_or("*")
        );
        if self.alias != default_alias(self.function, self.field.as_deref()) {
            out.push_str(" AS ");
            out.push_str(&self.alias);
        }
        out
    }
}

fn default_alias(function: AggregateFunction, field: Option<&str>) -> String {
    match field {
        None => function.label().into(),
        Some(field) => format!("{}_{field}", function.label()),
    }
}

/// A PROJECT list as written, before GROUP BY decides what its plain fields
/// mean.
pub(super) enum ProjectionList {
    All,
    Items {
        fields: Vec<String>,
        totals: Vec<Aggregate>,
    },
}

impl ProjectionList {
    /// The projection this list and an optional GROUP BY ask for. Every
    /// plain field beside a total must be a GROUP BY key, and every key must
    /// be projected.
    pub(super) fn finish(
        self,
        group_by: Option<(usize, Vec<String>)>,
    ) -> Result<Projection, ParseError> {
        match (self, group_by) {
            (Self::All, None) => Ok(Projection::All),
            (Self::All, Some((offset, _))) => Err(ParseError::new(
                offset,
                "GROUP BY needs a PROJECT that names its keys",
            )),
            (Self::Items { fields, totals }, None) if totals.is_empty() => {
                Ok(Projection::Fields(fields))
            }
            (Self::Items { fields, totals }, None) => {
                if let Some(field) = fields.first() {
                    return Err(ParseError::new(
                        0,
                        format!("{field:?} beside a total must be a GROUP BY key"),
                    ));
                }
                Ok(Projection::Aggregate(Aggregation {
                    group_by: Vec::new(),
                    outputs: totals,
                }))
            }
            (Self::Items { fields, totals }, Some((offset, group_by))) => {
                let projected = fields.iter().collect::<std::collections::BTreeSet<_>>();
                let keys = group_by.iter().collect::<std::collections::BTreeSet<_>>();
                if projected != keys || projected.len() != fields.len() {
                    return Err(ParseError::new(
                        offset,
                        "PROJECT must name every GROUP BY key once and no other plain field",
                    ));
                }
                Ok(Projection::Aggregate(Aggregation {
                    group_by,
                    outputs: totals,
                }))
            }
        }
    }
}

impl Parser {
    pub(super) fn projection(&mut self) -> Result<ProjectionList, ParseError> {
        if self.peek_is(TokenKind::Star) {
            self.cursor += 1;
            return Ok(ProjectionList::All);
        }
        let mut fields = Vec::new();
        let mut totals = Vec::new();
        loop {
            // `sum` alone is a field; `SUM(` begins a total.
            let function = AggregateFunction::ALL.into_iter().find(|function| {
                self.peek()
                    .is_some_and(|token| token.is_keyword(function.keyword()))
                    && self
                        .tokens
                        .get(self.cursor + 1)
                        .is_some_and(|token| token.kind == TokenKind::LeftParenthesis)
            });
            if let Some(function) = function {
                self.cursor += 2;
                let field = if self.peek_is(TokenKind::Star) {
                    self.cursor += 1;
                    None
                } else {
                    let field = self.word("field in a total")?;
                    validate_field(&field, self.previous_offset())?;
                    Some(field)
                };
                self.punctuation(TokenKind::RightParenthesis, "')' closing a total")?;
                let mut total = Aggregate::new(function, field);
                if self.peek().is_some_and(|token| token.is_keyword("AS")) {
                    self.cursor += 1;
                    total.alias = self.word("name after AS")?;
                    validate_field(&total.alias, self.previous_offset())?;
                }
                totals.push(total);
            } else {
                let field = self.word("projection field")?;
                validate_field(&field, self.previous_offset())?;
                fields.push(field);
            }
            if self.peek_is(TokenKind::Comma) {
                self.cursor += 1;
            } else {
                break;
            }
        }
        Ok(ProjectionList::Items { fields, totals })
    }

    pub(super) fn group_keys(&mut self) -> Result<Vec<String>, ParseError> {
        let mut keys = Vec::new();
        loop {
            let key = self.word("GROUP BY key")?;
            validate_field(&key, self.previous_offset())?;
            keys.push(key);
            if self.peek_is(TokenKind::Comma) {
                self.cursor += 1;
            } else {
                return Ok(keys);
            }
        }
    }
}
