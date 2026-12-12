//! The recursive-descent parser and its helpers.

use super::*;

pub(super) struct Parser {
    pub(super) tokens: Vec<Token>,
    pub(super) cursor: usize,
}

impl Parser {
    pub(super) fn query(&mut self) -> Result<Query, ParseError> {
        // SELECT is a second spelling of the existing relational projection,
        // not a separate binder, executor, or PostgreSQL compatibility claim.
        let selected_projection = if self.peek().is_some_and(|token| token.is_keyword("SELECT")) {
            self.cursor += 1;
            Some(self.projection()?)
        } else {
            None
        };
        self.keyword("FROM")?;
        let source = self.source()?;
        let join = if self.peek().is_some_and(|token| token.is_keyword("JOIN")) {
            self.cursor += 1;
            let source = self.source()?;
            self.keyword("ON")?;
            let left_field = self.word("left join field")?;
            validate_field(&left_field, self.previous_offset())?;
            self.punctuation(TokenKind::Equals, "'=' in join condition")?;
            let right_field = self.word("right join field")?;
            validate_field(&right_field, self.previous_offset())?;
            Some(Join {
                source,
                left_field,
                right_field,
            })
        } else {
            None
        };
        if selected_projection.is_some()
            && (source.walks_graph() || join.as_ref().is_some_and(|join| join.source.walks_graph()))
        {
            return Err(ParseError::new(
                0,
                "SELECT requires relational sources; a traversal or pattern is not a table source",
            ));
        }
        self.keyword("AT")?;
        self.keyword("VALID")?;
        let valid_at = self.time_expr()?;
        self.keyword("KNOWN")?;
        let known_at = self.cursor_expr()?;
        let mut query = Query::new(source, TemporalSelector { valid_at, known_at });
        query.join = join;
        let mut saw_where = false;
        let mut saw_project = selected_projection.is_some();
        let mut projection = selected_projection.unwrap_or(ProjectionList::All);
        let mut group_by = None;
        let mut saw_limit = false;
        let mut saw_order = false;
        let mut saw_offset = false;
        let mut saw_explain = false;
        while let Some(token) = self.peek() {
            if token.is_keyword("WHERE") {
                if saw_where {
                    return Err(ParseError::new(token.offset, "duplicate WHERE clause"));
                }
                saw_where = true;
                self.cursor += 1;
                (query.filters, query.conditions) = self.where_clause()?;
            } else if token.is_keyword("NEAREST") {
                if query.nearest.is_some() {
                    return Err(ParseError::new(token.offset, "duplicate NEAREST clause"));
                }
                self.cursor += 1;
                query.nearest = Some(self.nearest()?);
            } else if token.is_keyword("ORDER") {
                if saw_order {
                    return Err(ParseError::new(token.offset, "duplicate ORDER BY clause"));
                }
                saw_order = true;
                self.cursor += 1;
                self.keyword("BY")?;
                query.order = self.order_keys()?;
            } else if token.is_keyword("OFFSET") {
                if saw_offset {
                    return Err(ParseError::new(token.offset, "duplicate OFFSET clause"));
                }
                saw_offset = true;
                let clause_offset = token.offset;
                self.cursor += 1;
                let value = self.number("row offset")?;
                query.offset = Some(usize::try_from(value).map_err(|_| {
                    ParseError::new(clause_offset, "row offset exceeds this platform's capacity")
                })?);
            } else if token.is_keyword("PROJECT") {
                if saw_project {
                    return Err(ParseError::new(token.offset, "duplicate PROJECT clause"));
                }
                saw_project = true;
                self.cursor += 1;
                projection = self.projection()?;
            } else if token.is_keyword("GROUP") {
                if group_by.is_some() {
                    return Err(ParseError::new(token.offset, "duplicate GROUP BY clause"));
                }
                let clause_offset = token.offset;
                self.cursor += 1;
                self.keyword("BY")?;
                group_by = Some((clause_offset, self.group_keys()?));
            } else if token.is_keyword("LIMIT") {
                if saw_limit {
                    return Err(ParseError::new(token.offset, "duplicate LIMIT clause"));
                }
                saw_limit = true;
                let clause_offset = token.offset;
                self.cursor += 1;
                let value = self.number("row limit")?;
                query.limit = Some(usize::try_from(value).map_err(|_| {
                    ParseError::new(clause_offset, "row limit exceeds this platform's capacity")
                })?);
            } else if token.is_keyword("EXPLAIN") {
                if saw_explain {
                    return Err(ParseError::new(token.offset, "duplicate EXPLAIN clause"));
                }
                saw_explain = true;
                self.cursor += 1;
                if self
                    .peek()
                    .is_some_and(|token| token.is_keyword("CONTRACT"))
                {
                    self.cursor += 1;
                    query.explain_contract = true;
                } else if self.peek().is_some_and(|token| token.is_keyword("ANALYZE")) {
                    self.cursor += 1;
                    query.explain_analyze = true;
                } else {
                    return Err(ParseError::new(
                        self.peek().map_or_else(
                            || self.tokens.last().map_or(0, |token| token.offset + 1),
                            |token| token.offset,
                        ),
                        "EXPLAIN requires CONTRACT or ANALYZE",
                    ));
                }
            } else {
                break;
            }
        }
        query.projection = projection.finish(group_by)?;
        Ok(query)
    }

    fn source(&mut self) -> Result<Source, ParseError> {
        let token = self.next("source family")?;
        let TokenKind::Word(family) = &token.kind else {
            return Err(ParseError::new(token.offset, "expected source family"));
        };
        let family = family.to_ascii_lowercase();
        if family == "claim" && !self.peek_is(TokenKind::Colon) {
            return Ok(Source::Claim { predicate: None });
        }
        if family == "pattern" {
            return self.pattern_source(token.offset);
        }
        self.punctuation(TokenKind::Colon, "':' after source family")?;
        let name = self.word("source type")?;
        match family.as_str() {
            "record" => RuntimeType::new(name)
                .map(|kind| Source::Record { kind })
                .map_err(|error| ParseError::new(token.offset, error.to_string())),
            "relation" => RuntimeType::new(name)
                .map(|kind| Source::Relation { kind })
                .map_err(|error| ParseError::new(token.offset, error.to_string())),
            "event" => RuntimeType::new(name)
                .map(|kind| Source::Event { kind })
                .map_err(|error| ParseError::new(token.offset, error.to_string())),
            "series" => RuntimeType::new(name)
                .map(|kind| Source::Series { kind })
                .map_err(|error| ParseError::new(token.offset, error.to_string())),
            "geo" => RuntimeType::new(name)
                .map(|kind| Source::Geo { kind })
                .map_err(|error| ParseError::new(token.offset, error.to_string())),
            "vector" => RuntimeType::new(name)
                .map(|kind| Source::Vector { kind })
                .map_err(|error| ParseError::new(token.offset, error.to_string())),
            "traverse" => self.traversal_source(name, token.offset),
            "schema" => SchemaSection::parse(&name)
                .map(|section| Source::Schema { section })
                .ok_or_else(|| {
                    ParseError::new(
                        token.offset,
                        format!(
                            "unknown schema section {name:?}; expected table, domain or category"
                        ),
                    )
                }),
            "claim" => Predicate::new(name)
                .map(|predicate| Source::Claim {
                    predicate: Some(predicate),
                })
                .map_err(|error| ParseError::new(token.offset, error.to_string())),
            _ => Err(ParseError::new(
                token.offset,
                format!("unknown source family {family:?}"),
            )),
        }
    }

    fn traversal_source(&mut self, relation: String, offset: usize) -> Result<Source, ParseError> {
        let relation = RuntimeType::new(relation)
            .map_err(|error| ParseError::new(offset, error.to_string()))?;
        let start = self.walk_start(offset)?;
        let target = if self.peek().is_some_and(|token| token.is_keyword("TO")) {
            self.cursor += 1;
            let target_offset = self.peek().map_or(offset, |token| token.offset);
            let target_kind = self.word("traversal target kind")?;
            self.punctuation(TokenKind::Colon, "':' in traversal target")?;
            let target_id = self.traversal_id()?;
            let target = RuntimeRef::parse(target_kind, target_id)
                .map_err(|error| ParseError::new(target_offset, error.to_string()))?;
            if start == WalkStart::One(target.clone()) {
                return Err(ParseError::new(
                    target_offset,
                    "traversal target must differ from its start",
                ));
            }
            Some(target)
        } else {
            None
        };
        self.keyword("DIRECTION")?;
        let direction = self.direction()?;
        self.keyword("DEPTH")?;
        let depth_offset = self.peek().map_or(offset, |token| token.offset);
        let depth = self.number("traversal depth")?;
        let max_depth = u16::try_from(depth).map_err(|_| {
            ParseError::new(
                depth_offset,
                format!("traversal depth must be in 1..={MAX_TRAVERSAL_DEPTH}"),
            )
        })?;
        if !(1..=MAX_TRAVERSAL_DEPTH).contains(&max_depth) {
            return Err(ParseError::new(
                depth_offset,
                format!("traversal depth must be in 1..={MAX_TRAVERSAL_DEPTH}"),
            ));
        }
        let edge_filters = self.edge_filters()?;
        Ok(Source::Traversal {
            relation,
            start,
            target,
            direction,
            max_depth,
            edge_filters,
        })
    }

    /// `pattern START kind:id STEP relation direction [EDGE WHERE ...] ...`
    fn pattern_source(&mut self, offset: usize) -> Result<Source, ParseError> {
        let start = self.walk_start(offset)?;
        let mut steps = Vec::new();
        while self.peek().is_some_and(|token| token.is_keyword("STEP")) {
            self.cursor += 1;
            let relation_offset = self.peek().map_or(offset, |token| token.offset);
            let relation = RuntimeType::new(self.word("pattern step relation")?)
                .map_err(|error| ParseError::new(relation_offset, error.to_string()))?;
            let direction = self.direction()?;
            let edge_filters = self.edge_filters()?;
            steps.push(PatternStep {
                relation,
                direction,
                edge_filters,
            });
        }
        if !(1..=MAX_PATTERN_STEPS).contains(&steps.len()) {
            return Err(ParseError::new(
                offset,
                format!("a pattern takes 1 to {MAX_PATTERN_STEPS} steps"),
            ));
        }
        Ok(Source::Pattern { start, steps })
    }

    /// `START kind:id` or `START EACH kind`, where a traversal or pattern walks from.
    fn walk_start(&mut self, offset: usize) -> Result<WalkStart, ParseError> {
        self.keyword("START")?;
        // `START EACH kind`: a record type named `each` is still spelled
        // `START each:id`, which the colon tells apart.
        if self.peek().is_some_and(|token| token.is_keyword("EACH"))
            && self
                .tokens
                .get(self.cursor + 1)
                .is_some_and(|token| !matches!(token.kind, TokenKind::Colon))
        {
            self.cursor += 1;
            let kind_offset = self.peek().map_or(offset, |token| token.offset);
            let each = RuntimeType::new(self.word("walk start kind")?)
                .map_err(|error| ParseError::new(kind_offset, error.to_string()))?;
            return Ok(WalkStart::Each { each });
        }
        let start_kind = self.word("traversal start kind")?;
        self.punctuation(TokenKind::Colon, "':' in traversal start")?;
        let start_id = self.traversal_id()?;
        RuntimeRef::parse(start_kind, start_id)
            .map(WalkStart::One)
            .map_err(|error| ParseError::new(offset, error.to_string()))
    }

    fn direction(&mut self) -> Result<TraversalDirection, ParseError> {
        let token = self.next("traversal direction")?;
        let direction = match &token.kind {
            TokenKind::Word(word) => match word.to_ascii_lowercase().as_str() {
                "outgoing" => Some(TraversalDirection::Outgoing),
                "incoming" => Some(TraversalDirection::Incoming),
                "both" => Some(TraversalDirection::Both),
                _ => None,
            },
            _ => None,
        };
        direction
            .ok_or_else(|| ParseError::new(token.offset, "expected OUTGOING, INCOMING, or BOTH"))
    }

    /// An optional `EDGE WHERE field op value [AND ...]`.
    fn edge_filters(&mut self) -> Result<Vec<Filter>, ParseError> {
        let mut edge_filters = Vec::new();
        if !self.peek().is_some_and(|token| token.is_keyword("EDGE")) {
            return Ok(edge_filters);
        }
        self.cursor += 1;
        self.keyword("WHERE")?;
        loop {
            let field = self.word("edge filter field")?;
            validate_field(&field, self.previous_offset())?;
            let comparison = self.comparison()?;
            let value = self.value_expr()?;
            edge_filters.push(Filter {
                field,
                comparison,
                value,
            });
            if self.peek().is_some_and(|token| token.is_keyword("AND")) {
                self.cursor += 1;
            } else {
                return Ok(edge_filters);
            }
        }
    }

    fn time_expr(&mut self) -> Result<TimeExpr, ParseError> {
        let token = self.next("valid-time literal or parameter")?;
        match &token.kind {
            TokenKind::Number(value) => Ok(TimeExpr::Literal(*value)),
            TokenKind::Word(value) => parameter(value, token.offset).map(TimeExpr::Parameter),
            _ => Err(ParseError::new(
                token.offset,
                "expected valid-time literal or $parameter",
            )),
        }
    }

    fn cursor_expr(&mut self) -> Result<CursorExpr, ParseError> {
        let token = self.next("known cursor")?;
        match &token.kind {
            TokenKind::Number(value) => Ok(CursorExpr::Literal(*value)),
            TokenKind::Word(value) if value.eq_ignore_ascii_case("HEAD") => Ok(CursorExpr::Head),
            TokenKind::Word(value) => parameter(value, token.offset).map(CursorExpr::Parameter),
            _ => Err(ParseError::new(
                token.offset,
                "expected cursor, HEAD, or $parameter",
            )),
        }
    }

    /// WHERE, split into its plain comparisons and its other conjuncts. A
    /// WHERE of plain comparisons joined by AND has no conditions at all.
    fn where_clause(&mut self) -> Result<(Vec<Filter>, Vec<Condition>), ParseError> {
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
    fn disjunction(&mut self, depth: usize) -> Result<Condition, ParseError> {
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
        if self.peek_is(TokenKind::LeftParenthesis) {
            self.cursor += 1;
            let condition = self.disjunction(depth + 1)?;
            self.punctuation(TokenKind::RightParenthesis, "')' closing a condition")?;
            return Ok(condition);
        }
        let field = self.word("filter field")?;
        validate_field(&field, self.previous_offset())?;
        if self.peek().is_some_and(|token| token.is_keyword("NOT")) {
            self.cursor += 1;
            self.keyword("IN")?;
            let values = self.in_values()?;
            return Ok(Condition::Not {
                member: Box::new(Condition::In { field, values }),
            });
        }
        if self.peek().is_some_and(|token| token.is_keyword("IN")) {
            self.cursor += 1;
            let values = self.in_values()?;
            return Ok(Condition::In { field, values });
        }
        let comparison = self.comparison()?;
        let value = self.value_expr()?;
        Ok(Condition::Compare(Filter {
            field,
            comparison,
            value,
        }))
    }

    fn in_values(&mut self) -> Result<Vec<ValueExpr>, ParseError> {
        self.punctuation(TokenKind::LeftParenthesis, "'(' opening IN values")?;
        let mut values = vec![self.value_expr()?];
        while self.peek_is(TokenKind::Comma) {
            self.cursor += 1;
            values.push(self.value_expr()?);
        }
        self.punctuation(TokenKind::RightParenthesis, "')' closing IN values")?;
        Ok(values)
    }

    fn order_keys(&mut self) -> Result<Vec<OrderKey>, ParseError> {
        let mut keys = Vec::new();
        loop {
            let field = self.word("ORDER BY field")?;
            validate_field(&field, self.previous_offset())?;
            let descending = if self.peek().is_some_and(|token| token.is_keyword("DESC")) {
                self.cursor += 1;
                true
            } else {
                if self.peek().is_some_and(|token| token.is_keyword("ASC")) {
                    self.cursor += 1;
                }
                false
            };
            let mut key = OrderKey::new(field, descending);
            if self.peek().is_some_and(|token| token.is_keyword("NULLS")) {
                self.cursor += 1;
                let token = self.next("FIRST or LAST")?;
                key.nulls_first = if token.is_keyword("FIRST") {
                    true
                } else if token.is_keyword("LAST") {
                    false
                } else {
                    return Err(ParseError::new(
                        token.offset,
                        format!(
                            "expected FIRST or LAST after NULLS, found {}",
                            token.describe()
                        ),
                    ));
                };
            }
            keys.push(key);
            if self.peek_is(TokenKind::Comma) {
                self.cursor += 1;
            } else {
                break;
            }
        }
        Ok(keys)
    }

    pub(super) fn comparison(&mut self) -> Result<ComparisonOperator, ParseError> {
        let token = self.next("comparison operator")?;
        match token.kind {
            TokenKind::Equals => Ok(ComparisonOperator::Equal),
            TokenKind::NotEquals => Ok(ComparisonOperator::NotEqual),
            TokenKind::LessThan => Ok(ComparisonOperator::LessThan),
            TokenKind::LessThanOrEqual => Ok(ComparisonOperator::LessThanOrEqual),
            TokenKind::GreaterThan => Ok(ComparisonOperator::GreaterThan),
            TokenKind::GreaterThanOrEqual => Ok(ComparisonOperator::GreaterThanOrEqual),
            TokenKind::Word(value) if value.eq_ignore_ascii_case("MATCH") => {
                // `MATCH ANY` is the plain `MATCH`; `MATCH ALL` needs every term.
                let every = self.peek().is_some_and(|next| next.is_keyword("ALL"));
                if every || self.peek().is_some_and(|next| next.is_keyword("ANY")) {
                    self.cursor += 1;
                }
                Ok(if every {
                    ComparisonOperator::MatchAll
                } else {
                    ComparisonOperator::Match
                })
            }
            _ => Err(ParseError::new(
                token.offset,
                format!("expected comparison operator, found {}", token.describe()),
            )),
        }
    }

    pub(super) fn value_expr(&mut self) -> Result<ValueExpr, ParseError> {
        let token = self.next("filter value")?;
        match &token.kind {
            TokenKind::String(value) => Ok(ValueExpr::Literal(RuntimeValue::String(value.clone()))),
            TokenKind::Number(value) => Ok(ValueExpr::Literal(RuntimeValue::Unsigned(*value))),
            // A leading minus makes a whole number negative: `-5`.
            TokenKind::Word(value)
                if value.len() > 1
                    && value.starts_with('-')
                    && value[1..].bytes().all(|byte| byte.is_ascii_digit()) =>
            {
                value
                    .parse()
                    .map(|whole| ValueExpr::Literal(RuntimeValue::Integer(whole)))
                    .map_err(|_| ParseError::new(token.offset, "integer is outside i64 range"))
            }
            TokenKind::Word(value) if value.starts_with('$') => {
                parameter(value, token.offset).map(ValueExpr::Parameter)
            }
            TokenKind::Word(value) if value.eq_ignore_ascii_case("true") => {
                Ok(ValueExpr::Literal(RuntimeValue::Bool(true)))
            }
            TokenKind::Word(value) if value.eq_ignore_ascii_case("false") => {
                Ok(ValueExpr::Literal(RuntimeValue::Bool(false)))
            }
            TokenKind::Word(value) if value.eq_ignore_ascii_case("null") => {
                Ok(ValueExpr::Literal(RuntimeValue::Null))
            }
            _ => Err(ParseError::new(
                token.offset,
                "expected string, unsigned integer, boolean, null, or $parameter",
            )),
        }
    }

    pub(super) fn keyword(&mut self, expected: &str) -> Result<(), ParseError> {
        let token = self.next(expected)?;
        if token.is_keyword(expected) {
            Ok(())
        } else {
            Err(ParseError::new(
                token.offset,
                format!("expected {expected}, found {}", token.describe()),
            ))
        }
    }

    pub(super) fn punctuation(
        &mut self,
        expected: TokenKind,
        description: &str,
    ) -> Result<(), ParseError> {
        let token = self.next(description)?;
        if token.kind == expected {
            Ok(())
        } else {
            Err(ParseError::new(
                token.offset,
                format!("expected {description}, found {}", token.describe()),
            ))
        }
    }

    pub(super) fn word(&mut self, description: &str) -> Result<String, ParseError> {
        let token = self.next(description)?;
        match &token.kind {
            TokenKind::Word(value) => Ok(value.clone()),
            _ => Err(ParseError::new(
                token.offset,
                format!("expected {description}, found {}", token.describe()),
            )),
        }
    }

    pub(super) fn traversal_id(&mut self) -> Result<String, ParseError> {
        let token = self.next("traversal node ID")?;
        match &token.kind {
            TokenKind::Word(value) | TokenKind::String(value) => Ok(value.clone()),
            _ => Err(ParseError::new(
                token.offset,
                format!("expected traversal node ID, found {}", token.describe()),
            )),
        }
    }

    fn number(&mut self, description: &str) -> Result<u64, ParseError> {
        let token = self.next(description)?;
        match token.kind {
            TokenKind::Number(value) => Ok(value),
            _ => Err(ParseError::new(
                token.offset,
                format!("expected {description}, found {}", token.describe()),
            )),
        }
    }

    pub(super) fn next(&mut self, expected: &str) -> Result<Token, ParseError> {
        let token = self.tokens.get(self.cursor).cloned().ok_or_else(|| {
            ParseError::new(
                self.tokens.last().map_or(0, |token| token.offset + 1),
                format!("expected {expected}, found end of query"),
            )
        })?;
        self.cursor += 1;
        Ok(token)
    }

    pub(super) fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.cursor)
    }

    pub(super) fn peek_is(&self, expected: TokenKind) -> bool {
        self.peek().is_some_and(|token| token.kind == expected)
    }

    pub(super) fn previous_offset(&self) -> usize {
        self.tokens
            .get(self.cursor.saturating_sub(1))
            .map_or(0, |token| token.offset)
    }
}

pub(super) fn is_false(value: &bool) -> bool {
    !*value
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

impl Token {
    pub(super) fn is_keyword(&self, expected: &str) -> bool {
        matches!(&self.kind, TokenKind::Word(value) if value.eq_ignore_ascii_case(expected))
    }
}

pub(super) fn parameter(value: &str, offset: usize) -> Result<String, ParseError> {
    let Some(name) = value.strip_prefix('$') else {
        return Err(ParseError::new(offset, "parameter must begin with '$'"));
    };
    validate_field(name, offset)?;
    Ok(name.to_owned())
}

pub(super) fn validate_field(value: &str, offset: usize) -> Result<(), ParseError> {
    if value.is_empty()
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '.'))
    {
        return Err(ParseError::new(
            offset,
            format!("invalid field or parameter name {value:?}"),
        ));
    }
    Ok(())
}

pub(super) fn traversal_id(value: &str) -> String {
    let bytes = value.as_bytes();
    if bytes.first().is_none_or(u8::is_ascii_digit)
        || bytes.iter().any(|byte| {
            byte.is_ascii_whitespace()
                || matches!(
                    byte,
                    b':' | b',' | b'=' | b'!' | b'<' | b'>' | b'*' | b'"' | b'(' | b')'
                )
        })
    {
        quote(value)
    } else {
        value.to_owned()
    }
}

pub(super) fn quote(value: &str) -> String {
    let mut out = String::from("\"");
    for character in value.chars() {
        match character {
            '\"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            value => out.push(value),
        }
    }
    out.push('\"');
    out
}
