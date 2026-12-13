//! Conditions: what WHERE and HAVING hold beyond one plain comparison.
//!
//! ```text
//! WHERE (status = "open" OR rank IN (1, 2)) AND points * 2 > bonus
//! WHERE owner IN (FROM record:person AT VALID 1 KNOWN HEAD PROJECT id)
//! ```

use super::*;

/// A WHERE condition other than one plain comparison joined by AND. A plain
/// comparison and IN are two-valued, like `!=`: a null field is unequal to
/// every value, so NOT inverts them exactly. A `Test` compares two computed
/// values and is three-valued: a null on either side leaves it unknown, and
/// an unknown row is not kept, also under NOT.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "condition", rename_all = "snake_case")]
pub enum Condition {
    Compare(Filter),
    /// The field equals one of the values; `null` among them matches a null field.
    In {
        field: String,
        values: Vec<ValueExpr>,
    },
    /// The field equals one of the values a subquery's one column returns.
    InQuery {
        field: String,
        query: Box<Query>,
    },
    /// A comparison with an expression on either side.
    Test {
        left: Expression,
        comparison: ComparisonOperator,
        right: Expression,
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
    pub(super) fn validate(&self, depth: usize, nodes: &mut usize) -> Result<(), ParseError> {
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
            Self::InQuery { field, .. } => validate_field(field, 0),
            Self::Test {
                left,
                comparison,
                right,
            } => {
                if comparison.is_match() {
                    return Err(ParseError::new(
                        0,
                        "MATCH takes a field and a string, not an expression",
                    ));
                }
                left.validate()?;
                right.validate()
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

    /// Every field this condition reads. A subquery's own fields belong to
    /// the subquery and are not listed.
    pub fn fields(&self) -> Vec<&str> {
        match self {
            Self::Compare(filter) => vec![filter.field.as_str()],
            Self::In { field, .. } | Self::InQuery { field, .. } => vec![field.as_str()],
            Self::Test { left, right, .. } => {
                let mut fields = left.fields();
                fields.extend(right.fields());
                fields
            }
            Self::Any { members } | Self::All { members } => {
                members.iter().flat_map(Self::fields).collect()
            }
            Self::Not { member } => member.fields(),
        }
    }

    /// Calls `visit` on every subquery this condition holds, not on theirs.
    pub fn subqueries<'a>(&'a self, visit: &mut dyn FnMut(&'a Query)) {
        match self {
            Self::Compare(_) | Self::In { .. } => {}
            Self::InQuery { query, .. } => visit(query),
            Self::Test { left, right, .. } => {
                left.subqueries(visit);
                right.subqueries(visit);
            }
            Self::Any { members } | Self::All { members } => {
                members.iter().for_each(|member| member.subqueries(visit))
            }
            Self::Not { member } => member.subqueries(visit),
        }
    }

    /// As `subqueries`, with each subquery open to change.
    pub fn subqueries_mut(&mut self, visit: &mut dyn FnMut(&mut Query)) {
        match self {
            Self::Compare(_) | Self::In { .. } => {}
            Self::InQuery { query, .. } => visit(query),
            Self::Test { left, right, .. } => {
                left.subqueries_mut(visit);
                right.subqueries_mut(visit);
            }
            Self::Any { members } | Self::All { members } => members
                .iter_mut()
                .for_each(|member| member.subqueries_mut(visit)),
            Self::Not { member } => member.subqueries_mut(visit),
        }
    }

    /// Whether a comparison of computed values stands anywhere in this
    /// condition. One that does is evaluated whole, row by row.
    pub fn has_test(&self) -> bool {
        match self {
            Self::Compare(_) | Self::In { .. } | Self::InQuery { .. } => false,
            Self::Test { .. } => true,
            Self::Any { members } | Self::All { members } => members.iter().any(Self::has_test),
            Self::Not { member } => member.has_test(),
        }
    }

    /// Whether any comparison here calls a stored function.
    pub fn calls_stored(&self) -> bool {
        match self {
            Self::Compare(_) | Self::In { .. } | Self::InQuery { .. } => false,
            Self::Test { left, right, .. } => left.calls_stored() || right.calls_stored(),
            Self::Any { members } | Self::All { members } => members.iter().any(Self::calls_stored),
            Self::Not { member } => member.calls_stored(),
        }
    }

    /// Writes this condition where it is joined to others by AND (`inside_or`
    /// false) or by OR (`inside_or` true); an OR is parenthesized under AND.
    pub(super) fn canonical_member(&self, out: &mut String, inside_or: bool) {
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
            Self::InQuery { field, query } => {
                out.push_str(field);
                out.push_str(" IN (");
                out.push_str(&query.canonical());
                out.push(')');
            }
            Self::Test {
                left,
                comparison,
                right,
            } => {
                out.push_str(&left.canonical());
                // A value standing alone is written alone: `done = true`
                // would read back as the plain, two-valued comparison.
                if *comparison == ComparisonOperator::Equal
                    && *right == Expression::literal(RuntimeValue::Bool(true))
                {
                    return;
                }
                out.push(' ');
                out.push_str(comparison.canonical());
                out.push(' ');
                out.push_str(&right.canonical());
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

impl Parser {
    /// WHERE, split into its plain comparisons and its other conjuncts. A
    /// WHERE of plain comparisons joined by AND has no conditions at all.
    pub(super) fn where_clause(&mut self) -> Result<(Vec<Filter>, Vec<Condition>), ParseError> {
        let conjuncts = match self.disjunction(1)? {
            Condition::All { members } => members,
            condition => vec![condition],
        };
        let mut filters = Vec::new();
        let mut conditions = Vec::new();
        for conjunct in conjuncts {
            match conjunct {
                Condition::Compare(filter) => filters.push(filter),
                condition => conditions.push(condition),
            }
        }
        Ok((filters, conditions))
    }

    /// OR binds loosest, then AND, then NOT, as in SQL.
    pub(super) fn disjunction(&mut self, depth: usize) -> Result<Condition, ParseError> {
        if depth > MAX_CONDITION_DEPTH {
            return Err(ParseError::new(
                self.peek().map_or(0, |token| token.offset),
                format!("WHERE nests deeper than {MAX_CONDITION_DEPTH}"),
            ));
        }
        let mut members = vec![self.conjunction(depth)?];
        while self.peek().is_some_and(|token| token.is_keyword("OR")) {
            self.cursor += 1;
            members.push(self.conjunction(depth)?);
        }
        Ok(joined(members, true))
    }

    fn conjunction(&mut self, depth: usize) -> Result<Condition, ParseError> {
        let mut members = vec![self.negation(depth)?];
        while self.peek().is_some_and(|token| token.is_keyword("AND")) {
            self.cursor += 1;
            members.push(self.negation(depth)?);
        }
        Ok(joined(members, false))
    }

    fn negation(&mut self, depth: usize) -> Result<Condition, ParseError> {
        let Some(token) = self.peek().filter(|token| token.is_keyword("NOT")) else {
            return self.primary(depth);
        };
        if depth >= MAX_CONDITION_DEPTH {
            return Err(ParseError::new(
                token.offset,
                format!("WHERE nests deeper than {MAX_CONDITION_DEPTH}"),
            ));
        }
        self.cursor += 1;
        Ok(Condition::Not {
            member: Box::new(self.negation(depth + 1)?),
        })
    }

    fn primary(&mut self, depth: usize) -> Result<Condition, ParseError> {
        if self.peek_is(TokenKind::LeftParenthesis) && !self.parenthesis_opens_a_value() {
            self.cursor += 1;
            let condition = self.disjunction(depth + 1)?;
            self.punctuation(TokenKind::RightParenthesis, "')' closing a condition")?;
            return Ok(condition);
        }
        let offset = self.peek().map_or(0, |token| token.offset);
        let left = self.expression()?;
        let negated = self.peek().is_some_and(|token| token.is_keyword("NOT"));
        if negated || self.peek().is_some_and(|token| token.is_keyword("IN")) {
            self.cursor += usize::from(negated);
            self.keyword("IN")?;
            let Expression::Field { name: field } = left else {
                return Err(ParseError::new(
                    offset,
                    "IN compares a field; give a computed value an AS name in PROJECT and use the name",
                ));
            };
            let member = self.membership(field)?;
            return Ok(if negated {
                Condition::Not {
                    member: Box::new(member),
                }
            } else {
                member
            });
        }
        // A value standing alone is a condition when it is true: a boolean
        // field, or a function that answers yes or no.
        if self.ends_a_condition() {
            return Ok(Condition::Test {
                left,
                comparison: ComparisonOperator::Equal,
                right: Expression::literal(RuntimeValue::Bool(true)),
            });
        }
        let comparison = self.comparison()?;
        let right = self.expression()?;
        Ok(match (left, right) {
            (Expression::Field { name: field }, Expression::Value { value }) => {
                Condition::Compare(Filter {
                    field,
                    comparison,
                    value,
                })
            }
            (left, right) => {
                if comparison.is_match() {
                    return Err(ParseError::new(
                        offset,
                        "MATCH takes a field and a string, not an expression",
                    ));
                }
                Condition::Test {
                    left,
                    comparison,
                    right,
                }
            }
        })
    }

    /// Whether the condition being read is over: the query ends, a `)`
    /// closes it, `AND` or `OR` joins the next, or another clause begins.
    fn ends_a_condition(&self) -> bool {
        const NEXT: [&str; 11] = [
            "AND", "OR", "PROJECT", "GROUP", "HAVING", "ORDER", "LIMIT", "OFFSET", "NEAREST",
            "EXPLAIN", "WHERE",
        ];
        match self.peek() {
            None => true,
            Some(token) => {
                token.kind == TokenKind::RightParenthesis
                    || NEXT.iter().any(|keyword| token.is_keyword(keyword))
            }
        }
    }

    /// What follows `IN`: a list of values, or a subquery of one column.
    fn membership(&mut self, field: String) -> Result<Condition, ParseError> {
        let offset = self.peek().map_or(0, |token| token.offset);
        self.punctuation(TokenKind::LeftParenthesis, "'(' opening IN values")?;
        if self.at_query() {
            let query = Box::new(self.subquery(offset)?);
            self.punctuation(TokenKind::RightParenthesis, "')' closing a subquery")?;
            return Ok(Condition::InQuery { field, query });
        }
        let mut values = vec![self.value_expr()?];
        while self.peek_is(TokenKind::Comma) {
            self.cursor += 1;
            values.push(self.value_expr()?);
        }
        self.punctuation(TokenKind::RightParenthesis, "')' closing IN values")?;
        Ok(Condition::In { field, values })
    }

    /// At a `(` that begins a condition: whether it opens a value (an
    /// expression or a subquery) and not a group of conditions. It opens a
    /// value when a query begins inside it, or when what follows its closing
    /// mark continues an expression or compares it.
    fn parenthesis_opens_a_value(&self) -> bool {
        let inside = self.tokens.get(self.cursor + 1);
        if inside.is_some_and(|token| token.is_keyword("FROM") || token.is_keyword("SELECT")) {
            return true;
        }
        let mut open = 0_usize;
        for (index, token) in self.tokens.iter().enumerate().skip(self.cursor) {
            match token.kind {
                TokenKind::LeftParenthesis => open += 1,
                TokenKind::RightParenthesis => open -= 1,
                _ => {}
            }
            if open == 0 {
                return self
                    .tokens
                    .get(index + 1)
                    .is_some_and(|next| match &next.kind {
                        TokenKind::Equals
                        | TokenKind::NotEquals
                        | TokenKind::LessThan
                        | TokenKind::LessThanOrEqual
                        | TokenKind::GreaterThan
                        | TokenKind::GreaterThanOrEqual
                        | TokenKind::Star => true,
                        TokenKind::Word(word) => {
                            word.starts_with(['+', '-', '/', '%'])
                                || next.is_keyword("IN")
                                || next.is_keyword("MATCH")
                        }
                        _ => false,
                    });
            }
        }
        false
    }
}

/// One member stands alone; several join under OR (`any`) or AND. A
/// parenthesized OR inside an OR, or AND inside an AND, joins the outer one.
fn joined(members: Vec<Condition>, any: bool) -> Condition {
    if members.len() == 1 {
        return members.into_iter().next().expect("one member");
    }
    let mut flat = Vec::with_capacity(members.len());
    for member in members {
        match member {
            Condition::Any { members } if any => flat.extend(members),
            Condition::All { members } if !any => flat.extend(members),
            member => flat.push(member),
        }
    }
    if any {
        Condition::Any { members: flat }
    } else {
        Condition::All { members: flat }
    }
}
