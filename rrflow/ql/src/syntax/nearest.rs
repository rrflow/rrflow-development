//! Nearest-neighbour ranking: the vectors of one kind closest to a query
//! vector, by an exact distance, after WHERE has admitted them.
//!
//! ```text
//! FROM vector chunk_embedding AT VALID 10 KNOWN 4 WHERE lang = "en" NEAREST TO $query METRIC COSINE LIMIT 5
//! ```
//!
//! The ranking owns order, OFFSET and LIMIT, as a MATCH ranking does: LIMIT
//! is the number of neighbours.

use super::*;

/// How the distance between two vectors is measured. Smaller is nearer for
/// every metric; for `Dot` the distance is the negated dot product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VectorMetric {
    #[default]
    Cosine,
    Dot,
    Euclidean,
    Manhattan,
}

impl VectorMetric {
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Cosine => "COSINE",
            Self::Dot => "DOT",
            Self::Euclidean => "EUCLIDEAN",
            Self::Manhattan => "MANHATTAN",
        }
    }
}

/// The vector a NEAREST ranking measures from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum NearestTarget {
    /// A parameter bound to a list of numbers.
    Parameter(String),
    /// A vector of the source kind, current at the query's read.
    Vector(RuntimeRef),
}

/// `NEAREST TO target [METRIC metric]`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nearest {
    pub to: NearestTarget,
    #[serde(default)]
    pub metric: VectorMetric,
}

impl Nearest {
    pub(super) fn validate(&self, query: &Query) -> Result<(), ParseError> {
        let Source::Vector { kind } = &query.source else {
            return Err(ParseError::new(0, "NEAREST ranks a vector source"));
        };
        if let NearestTarget::Vector(reference) = &self.to {
            if &reference.kind != kind {
                return Err(ParseError::new(
                    0,
                    "NEAREST TO names a vector of the source kind",
                ));
            }
        }
        if query.limit.is_none() {
            return Err(ParseError::new(
                0,
                "NEAREST requires LIMIT, the number of neighbours",
            ));
        }
        if query.join.is_some() {
            return Err(ParseError::new(0, "NEAREST does not rank a join"));
        }
        if !query.order.is_empty() {
            return Err(ParseError::new(
                0,
                "ORDER BY cannot reorder a NEAREST ranking; the distance orders it",
            ));
        }
        if query.projection.is_aggregate() {
            return Err(ParseError::new(0, "NEAREST does not take totals"));
        }
        if query
            .filters
            .iter()
            .any(|filter| filter.comparison.is_match())
        {
            return Err(ParseError::new(0, "NEAREST and MATCH are not combined yet"));
        }
        Ok(())
    }

    pub(super) fn canonical_into(&self, out: &mut String) {
        out.push_str(" NEAREST TO ");
        match &self.to {
            NearestTarget::Parameter(name) => {
                out.push('$');
                out.push_str(name);
            }
            NearestTarget::Vector(reference) => {
                out.push_str(reference.kind.as_str());
                out.push(':');
                out.push_str(&traversal_id(reference.id.as_str()));
            }
        }
        out.push_str(" METRIC ");
        out.push_str(self.metric.keyword());
    }
}

impl Parser {
    /// After the NEAREST keyword: `TO ($param | kind:id) [METRIC metric]`.
    pub(super) fn nearest(&mut self) -> Result<Nearest, ParseError> {
        self.keyword("TO")?;
        let offset = self.peek().map_or(0, |token| token.offset);
        let first = self.word("NEAREST target")?;
        let to = if first.starts_with('$') {
            NearestTarget::Parameter(parameter(&first, offset)?)
        } else {
            self.punctuation(TokenKind::Colon, "':' in NEAREST target")?;
            let id = self.traversal_id()?;
            NearestTarget::Vector(
                RuntimeRef::parse(first, id)
                    .map_err(|error| ParseError::new(offset, error.to_string()))?,
            )
        };
        let metric = if self.peek().is_some_and(|token| token.is_keyword("METRIC")) {
            self.cursor += 1;
            let token = self.next("vector metric")?;
            let metric = match &token.kind {
                TokenKind::Word(word) => match word.to_ascii_uppercase().as_str() {
                    "COSINE" => Some(VectorMetric::Cosine),
                    "DOT" => Some(VectorMetric::Dot),
                    "EUCLIDEAN" => Some(VectorMetric::Euclidean),
                    "MANHATTAN" => Some(VectorMetric::Manhattan),
                    _ => None,
                },
                _ => None,
            };
            metric.ok_or_else(|| {
                ParseError::new(token.offset, "expected COSINE, DOT, EUCLIDEAN or MANHATTAN")
            })?
        } else {
            VectorMetric::Cosine
        };
        Ok(Nearest { to, metric })
    }
}
