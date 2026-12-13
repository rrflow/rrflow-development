//! Value expressions: arithmetic, function calls, computed columns, and a
//! subquery used as a value.
//!
//! ```text
//! PROJECT title, points * 2 AS doubled, upper(title) AS shout
//! WHERE points + bonus > 10
//! WHERE points > (FROM record:task AT VALID 1 KNOWN HEAD PROJECT MIN(points))
//! PROJECT title, fn:slugify(title) AS slug
//! ```
//!
//! `+`, `-`, `/` and `%` are legal inside the identifiers a query names
//! elsewhere (`task-1`), so the tokenizer leaves them in words; they are
//! split out only where an expression is read.

use super::*;

/// Bounds on one expression: its nodes, how deeply it nests, and the
/// arguments one call takes.
pub const MAX_EXPRESSION_NODES: usize = 64;
pub const MAX_EXPRESSION_DEPTH: usize = 16;
pub const MAX_CALL_ARGUMENTS: usize = 8;
/// The computed columns one query names.
pub const MAX_COMPUTED_COLUMNS: usize = 32;
/// The subqueries one query holds at every depth, and how deep they nest.
pub const MAX_SUBQUERIES: usize = 8;
pub const MAX_SUBQUERY_DEPTH: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArithmeticOperator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
}

impl ArithmeticOperator {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "-",
            Self::Multiply => "*",
            Self::Divide => "/",
            Self::Remainder => "%",
        }
    }

    /// `*`, `/` and `%` bind tighter than `+` and `-`.
    fn multiplicative(self) -> bool {
        matches!(self, Self::Multiply | Self::Divide | Self::Remainder)
    }

    fn of_word(word: &str) -> Option<Self> {
        match word {
            "+" => Some(Self::Add),
            "-" => Some(Self::Subtract),
            "/" => Some(Self::Divide),
            "%" => Some(Self::Remainder),
            _ => None,
        }
    }
}

/// A value computed for each row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "expression", rename_all = "snake_case")]
pub enum Expression {
    Field {
        name: String,
    },
    Value {
        value: ValueExpr,
    },
    Negate {
        operand: Box<Expression>,
    },
    Arithmetic {
        operator: ArithmeticOperator,
        left: Box<Expression>,
        right: Box<Expression>,
    },
    /// A function the language defines, such as `lower(title)`.
    Call {
        function: String,
        arguments: Vec<Expression>,
    },
    /// A function kept in the engine's function catalogue: `fn:id(argument)`.
    Stored {
        function: String,
        arguments: Vec<Expression>,
    },
    /// A query in parentheses that returns one column and at most one row.
    Subquery {
        query: Box<Query>,
    },
}

/// One computed column: `expression AS name`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComputedColumn {
    pub name: String,
    pub expression: Expression,
}

impl Expression {
    pub fn field(name: impl Into<String>) -> Self {
        Self::Field { name: name.into() }
    }

    pub fn literal(value: RuntimeValue) -> Self {
        Self::Value {
            value: ValueExpr::Literal(value),
        }
    }

    /// The field this expression is, when it is nothing more.
    pub fn as_field(&self) -> Option<&str> {
        match self {
            Self::Field { name } => Some(name),
            _ => None,
        }
    }

    /// Every field this expression reads, not a subquery's own.
    pub fn fields(&self) -> Vec<&str> {
        let mut fields = Vec::new();
        self.walk(&mut |expression| {
            if let Self::Field { name } = expression {
                fields.push(name.as_str());
            }
        });
        fields
    }

    /// Whether a stored function is called anywhere in this expression.
    pub fn calls_stored(&self) -> bool {
        let mut stored = false;
        self.walk(&mut |expression| stored |= matches!(expression, Self::Stored { .. }));
        stored
    }

    /// Calls `visit` on every subquery this expression holds, not on theirs.
    pub fn subqueries<'a>(&'a self, visit: &mut dyn FnMut(&'a Query)) {
        self.walk(&mut |expression| {
            if let Self::Subquery { query } = expression {
                visit(query);
            }
        });
    }

    /// As `subqueries`, with each subquery open to change.
    pub fn subqueries_mut(&mut self, visit: &mut dyn FnMut(&mut Query)) {
        match self {
            Self::Field { .. } | Self::Value { .. } => {}
            Self::Negate { operand } => operand.subqueries_mut(visit),
            Self::Arithmetic { left, right, .. } => {
                left.subqueries_mut(visit);
                right.subqueries_mut(visit);
            }
            Self::Call { arguments, .. } | Self::Stored { arguments, .. } => arguments
                .iter_mut()
                .for_each(|argument| argument.subqueries_mut(visit)),
            Self::Subquery { query } => visit(query),
        }
    }

    fn walk<'a>(&'a self, visit: &mut dyn FnMut(&'a Self)) {
        visit(self);
        match self {
            Self::Field { .. } | Self::Value { .. } | Self::Subquery { .. } => {}
            Self::Negate { operand } => operand.walk(visit),
            Self::Arithmetic { left, right, .. } => {
                left.walk(visit);
                right.walk(visit);
            }
            Self::Call { arguments, .. } | Self::Stored { arguments, .. } => {
                arguments.iter().for_each(|argument| argument.walk(visit))
            }
        }
    }

    pub(super) fn validate(&self) -> Result<(), ParseError> {
        let mut nodes = 0;
        self.validate_at(1, &mut nodes)
    }

    fn validate_at(&self, depth: usize, nodes: &mut usize) -> Result<(), ParseError> {
        *nodes += 1;
        if *nodes > MAX_EXPRESSION_NODES {
            return Err(ParseError::new(
                0,
                format!("an expression holds more than {MAX_EXPRESSION_NODES} parts"),
            ));
        }
        if depth > MAX_EXPRESSION_DEPTH {
            return Err(ParseError::new(
                0,
                format!("an expression nests deeper than {MAX_EXPRESSION_DEPTH}"),
            ));
        }
        match self {
            Self::Field { name } => validate_field(name, 0),
            Self::Value { value } => value.validate(),
            Self::Negate { operand } => operand.validate_at(depth + 1, nodes),
            Self::Arithmetic { left, right, .. } => {
                left.validate_at(depth + 1, nodes)?;
                right.validate_at(depth + 1, nodes)
            }
            Self::Call {
                function,
                arguments,
            }
            | Self::Stored {
                function,
                arguments,
            } => {
                let stored = matches!(self, Self::Stored { .. });
                if !function_name(function, stored) {
                    return Err(ParseError::new(
                        0,
                        format!("invalid function name {function:?}"),
                    ));
                }
                if arguments.len() > MAX_CALL_ARGUMENTS {
                    return Err(ParseError::new(
                        0,
                        format!("{function} takes at most {MAX_CALL_ARGUMENTS} arguments"),
                    ));
                }
                arguments
                    .iter()
                    .try_for_each(|argument| argument.validate_at(depth + 1, nodes))
            }
            // The query that holds it validates the subquery, with its depth.
            Self::Subquery { .. } => Ok(()),
        }
    }

    pub fn canonical(&self) -> String {
        let mut out = String::new();
        self.canonical_into(&mut out);
        out
    }

    fn canonical_into(&self, out: &mut String) {
        match self {
            Self::Field { name } => out.push_str(name),
            Self::Value { value } => out.push_str(&value.canonical()),
            Self::Negate { operand } => {
                out.push('-');
                // `-5` is read back as the number, so a negated value keeps
                // its parentheses.
                if matches!(**operand, Self::Field { .. } | Self::Call { .. }) {
                    operand.canonical_into(out);
                } else {
                    out.push('(');
                    operand.canonical_into(out);
                    out.push(')');
                }
            }
            Self::Arithmetic {
                operator,
                left,
                right,
            } => {
                let additive = |side: &Self| matches!(side, Self::Arithmetic { operator, .. } if !operator.multiplicative());
                let nested = |side: &Self| matches!(side, Self::Arithmetic { .. });
                // Left to right: the left side keeps its place unless it
                // binds looser; the right side also when it binds the same.
                let wrap_left = operator.multiplicative() && additive(left);
                let wrap_right = if operator.multiplicative() {
                    nested(right)
                } else {
                    additive(right)
                };
                for (side, wrap, lead) in [(left, wrap_left, ""), (right, wrap_right, " ")] {
                    if !lead.is_empty() {
                        out.push(' ');
                        out.push_str(operator.symbol());
                        out.push(' ');
                    }
                    if wrap {
                        out.push('(');
                    }
                    side.canonical_into(out);
                    if wrap {
                        out.push(')');
                    }
                }
            }
            Self::Call {
                function,
                arguments,
            }
            | Self::Stored {
                function,
                arguments,
            } => {
                if matches!(self, Self::Stored { .. }) {
                    out.push_str("fn:");
                }
                out.push_str(function);
                out.push('(');
                for (index, argument) in arguments.iter().enumerate() {
                    if index > 0 {
                        out.push_str(", ");
                    }
                    argument.canonical_into(out);
                }
                out.push(')');
            }
            Self::Subquery { query } => {
                out.push('(');
                out.push_str(&query.canonical());
                out.push(')');
            }
        }
    }
}

/// A language function is named like a field without dots; a stored function
/// by its catalogue identifier, which may hold `-`.
fn function_name(name: &str, stored: bool) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && name.chars().all(|character| {
            character.is_ascii_lowercase()
                || character.is_ascii_digit()
                || character == '_'
                || (stored && matches!(character, '-' | '.'))
        })
}

impl Parser {
    /// `term (('+' | '-') term)*`
    pub(super) fn expression(&mut self) -> Result<Expression, ParseError> {
        let mut left = self.term()?;
        loop {
            self.split_operators();
            let operator = match self.peek().map(|token| &token.kind) {
                Some(TokenKind::Word(word)) if matches!(word.as_str(), "+" | "-") => {
                    ArithmeticOperator::of_word(word).expect("matched above")
                }
                _ => return Ok(left),
            };
            self.cursor += 1;
            left = Expression::Arithmetic {
                operator,
                left: Box::new(left),
                right: Box::new(self.term()?),
            };
        }
    }

    /// `factor (('*' | '/' | '%') factor)*`
    fn term(&mut self) -> Result<Expression, ParseError> {
        let mut left = self.factor()?;
        loop {
            self.split_operators();
            let operator = match self.peek().map(|token| &token.kind) {
                Some(TokenKind::Star) => ArithmeticOperator::Multiply,
                Some(TokenKind::Word(word)) if matches!(word.as_str(), "/" | "%") => {
                    ArithmeticOperator::of_word(word).expect("matched above")
                }
                _ => return Ok(left),
            };
            self.cursor += 1;
            left = Expression::Arithmetic {
                operator,
                left: Box::new(left),
                right: Box::new(self.factor()?),
            };
        }
    }

    /// `'-' factor | operand`
    fn factor(&mut self) -> Result<Expression, ParseError> {
        self.split_operators();
        let Some(token) = self.peek().filter(|token| token.is_keyword("-")) else {
            return self.operand();
        };
        let offset = token.offset;
        self.cursor += 1;
        self.nesting(offset, |parser| {
            Ok(match parser.factor()? {
                // `-5` is the whole number minus five.
                Expression::Value {
                    value: ValueExpr::Literal(RuntimeValue::Unsigned(value)),
                } => {
                    let whole = 0_i128 - i128::from(value);
                    Expression::literal(RuntimeValue::Integer(
                        i64::try_from(whole)
                            .map_err(|_| ParseError::new(offset, "integer is outside i64 range"))?,
                    ))
                }
                operand => Expression::Negate {
                    operand: Box::new(operand),
                },
            })
        })
    }

    fn operand(&mut self) -> Result<Expression, ParseError> {
        let token = self.next("a value, a field or a function call")?;
        match &token.kind {
            TokenKind::LeftParenthesis => self.nesting(token.offset, |parser| {
                let inner = if parser.at_query() {
                    Expression::Subquery {
                        query: Box::new(parser.subquery(token.offset)?),
                    }
                } else {
                    parser.expression()?
                };
                parser.punctuation(TokenKind::RightParenthesis, "')' closing an expression")?;
                Ok(inner)
            }),
            TokenKind::String(value) => {
                Ok(Expression::literal(RuntimeValue::String(value.clone())))
            }
            TokenKind::Number(value) => Ok(Expression::literal(RuntimeValue::Unsigned(*value))),
            TokenKind::Word(word) => {
                let called = self.peek_is(TokenKind::LeftParenthesis);
                if word.eq_ignore_ascii_case("fn") && self.peek_is(TokenKind::Colon) {
                    self.cursor += 1;
                    let function = self.word("stored function name")?;
                    let arguments = self.arguments(token.offset)?;
                    return Ok(Expression::Stored {
                        function,
                        arguments,
                    });
                }
                if called {
                    let function = word.to_ascii_lowercase();
                    if AggregateFunction::ALL
                        .into_iter()
                        .any(|total| total.keyword().eq_ignore_ascii_case(&function))
                    {
                        return Err(ParseError::new(
                            token.offset,
                            format!(
                                "{} is a total and stands alone in PROJECT; name it with AS and use the name",
                                function.to_ascii_uppercase()
                            ),
                        ));
                    }
                    let arguments = self.arguments(token.offset)?;
                    return Ok(Expression::Call {
                        function,
                        arguments,
                    });
                }
                if word.starts_with('$') {
                    return parameter(word, token.offset).map(|name| Expression::Value {
                        value: ValueExpr::Parameter(name),
                    });
                }
                for (text, value) in [
                    ("true", RuntimeValue::Bool(true)),
                    ("false", RuntimeValue::Bool(false)),
                    ("null", RuntimeValue::Null),
                ] {
                    if word.eq_ignore_ascii_case(text) {
                        return Ok(Expression::literal(value));
                    }
                }
                validate_field(word, token.offset)?;
                Ok(Expression::field(word.clone()))
            }
            _ => Err(ParseError::new(
                token.offset,
                format!(
                    "expected a value, a field or a function call, found {}",
                    token.describe()
                ),
            )),
        }
    }

    /// `'(' [expression (',' expression)*] ')'`
    fn arguments(&mut self, offset: usize) -> Result<Vec<Expression>, ParseError> {
        self.punctuation(TokenKind::LeftParenthesis, "'(' opening a call")?;
        self.nesting(offset, |parser| {
            let mut arguments = Vec::new();
            if !parser.peek_is(TokenKind::RightParenthesis) {
                loop {
                    arguments.push(parser.expression()?);
                    if parser.peek_is(TokenKind::Comma) {
                        parser.cursor += 1;
                    } else {
                        break;
                    }
                }
            }
            parser.punctuation(TokenKind::RightParenthesis, "')' closing a call")?;
            Ok(arguments)
        })
    }

    /// Runs `inner` one level deeper, so a long run of parentheses or minus
    /// signs is refused before it exhausts the stack.
    fn nesting<T>(
        &mut self,
        offset: usize,
        inner: impl FnOnce(&mut Self) -> Result<T, ParseError>,
    ) -> Result<T, ParseError> {
        if self.expression_depth >= MAX_EXPRESSION_DEPTH {
            return Err(ParseError::new(
                offset,
                format!("an expression nests deeper than {MAX_EXPRESSION_DEPTH}"),
            ));
        }
        self.expression_depth += 1;
        let result = inner(self);
        self.expression_depth -= 1;
        result
    }

    /// Whether a query begins here: `FROM` or `SELECT`.
    pub(super) fn at_query(&self) -> bool {
        self.peek()
            .is_some_and(|token| token.is_keyword("FROM") || token.is_keyword("SELECT"))
    }

    /// The query inside a parenthesis already opened; the caller closes it.
    pub(super) fn subquery(&mut self, offset: usize) -> Result<Query, ParseError> {
        if self.subquery_depth >= MAX_SUBQUERY_DEPTH {
            return Err(ParseError::new(
                offset,
                format!("subqueries nest deeper than {MAX_SUBQUERY_DEPTH}"),
            ));
        }
        self.subquery_depth += 1;
        let query = self.query();
        self.subquery_depth -= 1;
        query
    }

    /// Splits the arithmetic operators out of the word at the cursor:
    /// `points-1` becomes `points`, `-`, `1`.
    pub(super) fn split_operators(&mut self) {
        let Some(Token {
            offset,
            kind: TokenKind::Word(word),
        }) = self.tokens.get(self.cursor)
        else {
            return;
        };
        let operator = |byte: u8| matches!(byte, b'+' | b'-' | b'/' | b'%');
        if word.len() < 2 || !word.bytes().any(operator) {
            return;
        }
        let mut pieces = Vec::new();
        let mut start = 0;
        let piece = |from: usize, to: usize| {
            let text = &word[from..to];
            let kind = match text.parse::<u64>() {
                Ok(value) if text.bytes().all(|byte| byte.is_ascii_digit()) => {
                    TokenKind::Number(value)
                }
                _ => TokenKind::Word(text.to_owned()),
            };
            Token {
                offset: offset + from,
                kind,
            }
        };
        for (index, byte) in word.bytes().enumerate() {
            if operator(byte) {
                if start < index {
                    pieces.push(piece(start, index));
                }
                pieces.push(piece(index, index + 1));
                start = index + 1;
            }
        }
        if start < word.len() {
            pieces.push(piece(start, word.len()));
        }
        self.tokens.splice(self.cursor..=self.cursor, pieces);
    }
}
