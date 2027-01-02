//! Binding expressions: every field resolved, every value typed, every
//! function known, before a row is read.

use super::*;
use crate::{ArithmeticOperator, Expression};

/// Columns the binder adds for its own use begin with this. No query can name
/// one, and they are removed from every result.
pub const HIDDEN_PREFIX: &str = "__ql.";

/// The engine's function catalogue, as a query sees it. The language crate
/// cannot read the catalogue itself; the engine passes this in.
pub trait StoredFunctions {
    /// The function's identity and what it returns, or why a query cannot call it.
    fn signature(&self, function: &str) -> Result<StoredFunctionSignature>;
    /// Runs the function on one input.
    fn call(&self, function: &str, input: &RuntimeValue) -> Result<RuntimeValue>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredFunctionSignature {
    pub revision: u64,
    pub definition_sha256: String,
    pub returns: Vec<RuntimeValueType>,
}

/// The functions the language defines. A null argument gives null, except in
/// `concat`, which skips it, and `coalesce`, which looks for the first value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScalarFunction {
    Lower,
    Upper,
    Trim,
    /// Characters of a string, or entries of a list or map.
    Length,
    Concat,
    /// `substring(text, start[, length])`, counted in characters from 1.
    Substring,
    Replace,
    StartsWith,
    EndsWith,
    Contains,
    Abs,
    Coalesce,
}

impl ScalarFunction {
    pub const ALL: [Self; 12] = [
        Self::Lower,
        Self::Upper,
        Self::Trim,
        Self::Length,
        Self::Concat,
        Self::Substring,
        Self::Replace,
        Self::StartsWith,
        Self::EndsWith,
        Self::Contains,
        Self::Abs,
        Self::Coalesce,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Lower => "lower",
            Self::Upper => "upper",
            Self::Trim => "trim",
            Self::Length => "length",
            Self::Concat => "concat",
            Self::Substring => "substring",
            Self::Replace => "replace",
            Self::StartsWith => "starts_with",
            Self::EndsWith => "ends_with",
            Self::Contains => "contains",
            Self::Abs => "abs",
            Self::Coalesce => "coalesce",
        }
    }

    /// The fewest and the most arguments the function takes.
    fn arity(self) -> (usize, usize) {
        match self {
            Self::Lower | Self::Upper | Self::Trim | Self::Length | Self::Abs => (1, 1),
            Self::StartsWith | Self::EndsWith | Self::Contains => (2, 2),
            Self::Replace => (3, 3),
            Self::Substring => (2, 3),
            Self::Concat | Self::Coalesce => (1, crate::MAX_CALL_ARGUMENTS),
        }
    }
}

/// An expression with nothing left to resolve. Arithmetic and calls give a
/// value; the rest give true, false or unknown (null).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "expression", rename_all = "snake_case")]
pub enum BoundExpression {
    Field {
        name: String,
    },
    Value {
        value: RuntimeValue,
    },
    Negate {
        operand: Box<BoundExpression>,
    },
    Arithmetic {
        operator: ArithmeticOperator,
        /// The result is unsigned; otherwise it is an integer.
        #[serde(default, skip_serializing_if = "is_false")]
        unsigned: bool,
        left: Box<BoundExpression>,
        right: Box<BoundExpression>,
    },
    Call {
        function: ScalarFunction,
        #[serde(default, skip_serializing_if = "is_false")]
        unsigned: bool,
        arguments: Vec<BoundExpression>,
    },
    /// A stored function, bound to the exact definition the plan was made with.
    Stored {
        function: String,
        revision: u64,
        definition_sha256: String,
        arguments: Vec<BoundExpression>,
    },
    /// Unknown when either side is null.
    Compare {
        left: Box<BoundExpression>,
        comparison: ComparisonOperator,
        right: Box<BoundExpression>,
    },
    /// True when the operand equals a value; a null operand equals only null.
    In {
        operand: Box<BoundExpression>,
        values: Vec<RuntimeValue>,
    },
    /// True when the member is true; false when it is false or unknown.
    Holds {
        member: Box<BoundExpression>,
    },
    Any {
        members: Vec<BoundExpression>,
    },
    All {
        members: Vec<BoundExpression>,
    },
    Not {
        member: Box<BoundExpression>,
    },
}

impl BoundExpression {
    fn members(&self) -> Vec<&Self> {
        match self {
            Self::Field { .. } | Self::Value { .. } => Vec::new(),
            Self::Negate { operand } | Self::In { operand, .. } => vec![operand],
            Self::Arithmetic { left, right, .. } | Self::Compare { left, right, .. } => {
                vec![left, right]
            }
            Self::Holds { member } | Self::Not { member } => vec![member],
            Self::Call {
                arguments: members, ..
            }
            | Self::Stored {
                arguments: members, ..
            }
            | Self::Any { members }
            | Self::All { members } => members.iter().collect(),
        }
    }

    /// Names every field the expression reads.
    pub(crate) fn fields(&self, read: &mut dyn FnMut(&str)) {
        if let Self::Field { name } = self {
            read(name);
        }
        for member in self.members() {
            member.fields(read);
        }
    }

    /// Whether evaluating it runs a stored function.
    pub(crate) fn calls_stored(&self) -> bool {
        matches!(self, Self::Stored { .. }) || self.members().into_iter().any(Self::calls_stored)
    }
}

/// One column the executor computes for every row before WHERE.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoundComputed {
    pub name: String,
    pub expression: BoundExpression,
}

type Types = Vec<RuntimeValueType>;

/// What two values must share to be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Class {
    Number,
    Text,
    Digest,
    Bool,
    Structure,
}

fn class(value_type: RuntimeValueType) -> Option<Class> {
    match value_type {
        RuntimeValueType::Null => None,
        RuntimeValueType::Integer | RuntimeValueType::Unsigned | RuntimeValueType::Decimal => {
            Some(Class::Number)
        }
        RuntimeValueType::String => Some(Class::Text),
        RuntimeValueType::Digest => Some(Class::Digest),
        RuntimeValueType::Bool => Some(Class::Bool),
        RuntimeValueType::List | RuntimeValueType::Map => Some(Class::Structure),
    }
}

fn value_types(value: &RuntimeValue) -> Types {
    vec![match value {
        RuntimeValue::Null => RuntimeValueType::Null,
        RuntimeValue::Bool(_) => RuntimeValueType::Bool,
        RuntimeValue::Integer(_) => RuntimeValueType::Integer,
        RuntimeValue::Unsigned(_) => RuntimeValueType::Unsigned,
        RuntimeValue::Decimal(_) => RuntimeValueType::Decimal,
        RuntimeValue::String(_) => RuntimeValueType::String,
        RuntimeValue::Digest(_) => RuntimeValueType::Digest,
        RuntimeValue::List(_) => RuntimeValueType::List,
        RuntimeValue::Map(_) => RuntimeValueType::Map,
    }]
}

/// The value types other than null. Empty for a field with no declared type,
/// whose values are checked when they are read.
fn present(types: &[RuntimeValueType]) -> impl Iterator<Item = RuntimeValueType> + '_ {
    types
        .iter()
        .copied()
        .filter(|value_type| *value_type != RuntimeValueType::Null)
}

fn nullable(value_type: RuntimeValueType) -> Types {
    vec![RuntimeValueType::Null, value_type]
}

/// Binds expressions against one catalogue of fields.
pub(super) struct ExpressionBinder<'a> {
    pub(super) parameters: &'a Parameters,
    pub(super) fields: &'a FieldCatalog,
    pub(super) functions: Option<&'a dyn StoredFunctions>,
}

impl ExpressionBinder<'_> {
    /// The bound expression and the value types it can give.
    pub(super) fn value(&self, expression: &Expression) -> Result<(BoundExpression, Types)> {
        Ok(match expression {
            Expression::Field { name } => (
                BoundExpression::Field { name: name.clone() },
                ensure_field(name, self.fields)?.to_vec(),
            ),
            Expression::Value { value } => {
                let value = match value {
                    ValueExpr::Literal(value) => value.clone(),
                    ValueExpr::Parameter(name) => {
                        self.parameters.get(name).cloned().ok_or_else(|| {
                            Error::Binding(format!("missing query parameter ${name}"))
                        })?
                    }
                };
                let types = value_types(&value);
                (BoundExpression::Value { value }, types)
            }
            Expression::Negate { operand } => {
                let (operand, types) = self.value(operand)?;
                whole_numbers(&types, &format!("-{}", expression.canonical()))?;
                (
                    BoundExpression::Negate {
                        operand: Box::new(operand),
                    },
                    nullable(RuntimeValueType::Integer),
                )
            }
            Expression::Arithmetic {
                operator,
                left,
                right,
            } => {
                let text = expression.canonical();
                let (left, left_types) = self.value(left)?;
                let (right, right_types) = self.value(right)?;
                let left_unsigned = whole_numbers(&left_types, &text)?;
                let right_unsigned = whole_numbers(&right_types, &text)?;
                let unsigned =
                    left_unsigned && right_unsigned && *operator != ArithmeticOperator::Subtract;
                (
                    BoundExpression::Arithmetic {
                        operator: *operator,
                        unsigned,
                        left: Box::new(left),
                        right: Box::new(right),
                    },
                    nullable(if unsigned {
                        RuntimeValueType::Unsigned
                    } else {
                        RuntimeValueType::Integer
                    }),
                )
            }
            Expression::Call {
                function,
                arguments,
            } => self.call(function, arguments)?,
            Expression::Stored {
                function,
                arguments,
            } => {
                let functions = self.functions.ok_or_else(|| {
                    Error::Binding(format!(
                        "fn:{function} is a stored function; it is called through the engine's query operation, which this path does not use"
                    ))
                })?;
                let signature = functions.signature(function)?;
                let arguments = arguments
                    .iter()
                    .map(|argument| self.value(argument).map(|(bound, _)| bound))
                    .collect::<Result<Vec<_>>>()?;
                let mut returns = signature.returns;
                if !returns.is_empty() && !returns.contains(&RuntimeValueType::Null) {
                    returns.insert(0, RuntimeValueType::Null);
                }
                (
                    BoundExpression::Stored {
                        function: function.clone(),
                        revision: signature.revision,
                        definition_sha256: signature.definition_sha256,
                        arguments,
                    },
                    returns,
                )
            }
            Expression::Subquery { .. } => {
                return Err(Error::Binding(
                    "a subquery is run by the query pipeline before binding; this path does not take one".into(),
                ))
            }
        })
    }

    fn call(&self, name: &str, arguments: &[Expression]) -> Result<(BoundExpression, Types)> {
        let Some(function) = ScalarFunction::ALL
            .into_iter()
            .find(|function| function.name() == name)
        else {
            return Err(Error::Binding(format!(
                "unknown function {name:?}; rrflowQL has {}, and a stored function is called as fn:name(...)",
                ScalarFunction::ALL.map(ScalarFunction::name).join(", ")
            )));
        };
        let (fewest, most) = function.arity();
        if !(fewest..=most).contains(&arguments.len()) {
            return Err(Error::Binding(if fewest == most {
                format!("{name} takes {fewest} argument(s), not {}", arguments.len())
            } else {
                format!(
                    "{name} takes {fewest} to {most} arguments, not {}",
                    arguments.len()
                )
            }));
        }
        let (bound, types): (Vec<_>, Vec<_>) = arguments
            .iter()
            .map(|argument| self.value(argument))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .unzip();
        let need = |index: usize, accepted: &[RuntimeValueType], what: &str| -> Result<()> {
            match present(&types[index]).find(|value_type| !accepted.contains(value_type)) {
                None => Ok(()),
                Some(_) => Err(Error::Binding(format!(
                    "{name} needs {what} as argument {}; {} holds {:?}",
                    index + 1,
                    arguments[index].canonical(),
                    types[index]
                ))),
            }
        };
        const TEXT: &[RuntimeValueType] = &[RuntimeValueType::String];
        const WHOLE: &[RuntimeValueType] = &[RuntimeValueType::Integer, RuntimeValueType::Unsigned];
        let mut unsigned = false;
        let returns = match function {
            ScalarFunction::Lower | ScalarFunction::Upper | ScalarFunction::Trim => {
                need(0, TEXT, "a string")?;
                nullable(RuntimeValueType::String)
            }
            ScalarFunction::Length => {
                need(
                    0,
                    &[
                        RuntimeValueType::String,
                        RuntimeValueType::List,
                        RuntimeValueType::Map,
                    ],
                    "a string, a list or a map",
                )?;
                nullable(RuntimeValueType::Unsigned)
            }
            ScalarFunction::Concat => {
                for index in 0..types.len() {
                    need(
                        index,
                        &[
                            RuntimeValueType::String,
                            RuntimeValueType::Integer,
                            RuntimeValueType::Unsigned,
                            RuntimeValueType::Decimal,
                            RuntimeValueType::Digest,
                            RuntimeValueType::Bool,
                        ],
                        "a string, a number or a boolean",
                    )?;
                }
                vec![RuntimeValueType::String]
            }
            ScalarFunction::Substring => {
                need(0, TEXT, "a string")?;
                for index in 1..types.len() {
                    need(index, WHOLE, "a whole number")?;
                }
                nullable(RuntimeValueType::String)
            }
            ScalarFunction::Replace => {
                for index in 0..3 {
                    need(index, TEXT, "a string")?;
                }
                nullable(RuntimeValueType::String)
            }
            ScalarFunction::StartsWith | ScalarFunction::EndsWith | ScalarFunction::Contains => {
                need(0, TEXT, "a string")?;
                need(1, TEXT, "a string")?;
                nullable(RuntimeValueType::Bool)
            }
            ScalarFunction::Abs => {
                unsigned = whole_numbers(&types[0], &format!("abs({})", arguments[0].canonical()))?;
                nullable(if unsigned {
                    RuntimeValueType::Unsigned
                } else {
                    RuntimeValueType::Integer
                })
            }
            ScalarFunction::Coalesce => {
                let mut held = Vec::new();
                for value_type in types.iter().flat_map(|types| present(types)) {
                    if !held.contains(&value_type) {
                        held.push(value_type);
                    }
                }
                match held.as_slice() {
                    // Nothing is declared: the values are read as they are.
                    [] => Vec::new(),
                    [only] => nullable(*only),
                    // Integer and unsigned values meet as integers, so
                    // `coalesce(discount, 0)` needs no cast.
                    [RuntimeValueType::Integer | RuntimeValueType::Unsigned, RuntimeValueType::Integer | RuntimeValueType::Unsigned] =>
                    {
                        let first = BoundExpression::Call {
                            function,
                            unsigned,
                            arguments: bound,
                        };
                        return Ok((
                            BoundExpression::Arithmetic {
                                operator: ArithmeticOperator::Add,
                                unsigned: false,
                                left: Box::new(first),
                                right: Box::new(BoundExpression::Value {
                                    value: RuntimeValue::Integer(0),
                                }),
                            },
                            nullable(RuntimeValueType::Integer),
                        ));
                    }
                    _ => {
                        return Err(Error::Binding(format!(
                            "coalesce needs arguments of one type; they hold {held:?}"
                        )))
                    }
                }
            }
        };
        Ok((
            BoundExpression::Call {
                function,
                unsigned,
                arguments: bound,
            },
            returns,
        ))
    }

    /// A comparison of two values, unknown when either is null.
    pub(super) fn test(
        &self,
        left: &Expression,
        comparison: ComparisonOperator,
        right: &Expression,
    ) -> Result<BoundExpression> {
        let text = || {
            format!(
                "{} {} {}",
                left.canonical(),
                comparison_label(comparison),
                right.canonical()
            )
        };
        if comparison.is_match() {
            return Err(Error::Binding(format!(
                "{}: MATCH takes a field and a string",
                text()
            )));
        }
        let (left_bound, left_types) = self.value(left)?;
        let (right_bound, right_types) = self.value(right)?;
        let classes = |types: &[RuntimeValueType]| {
            present(types)
                .filter_map(class)
                .collect::<std::collections::BTreeSet<_>>()
        };
        let (left_classes, right_classes) = (classes(&left_types), classes(&right_types));
        if left_classes.contains(&Class::Structure) || right_classes.contains(&Class::Structure) {
            return Err(Error::Binding(format!(
                "{}: lists and maps are not compared",
                text()
            )));
        }
        if !left_classes.is_empty()
            && !right_classes.is_empty()
            && left_classes.is_disjoint(&right_classes)
        {
            return Err(Error::Binding(format!(
                "{}: {left_types:?} is not compared with {right_types:?}",
                text()
            )));
        }
        if comparison.is_ordering()
            && left_classes
                .iter()
                .chain(&right_classes)
                .any(|class| !matches!(class, Class::Number | Class::Text))
        {
            return Err(Error::Binding(format!(
                "{}: only numbers and strings are ordered",
                text()
            )));
        }
        Ok(BoundExpression::Compare {
            left: Box::new(left_bound),
            comparison,
            right: Box::new(right_bound),
        })
    }

    /// A whole condition as one predicate, for HAVING. A plain comparison
    /// and IN keep WHERE's two-valued meaning; a test is three-valued.
    pub(super) fn condition(&self, condition: &Condition) -> Result<BoundExpression> {
        let members = |members: &[Condition]| {
            members
                .iter()
                .map(|member| self.condition(member))
                .collect::<Result<Vec<_>>>()
        };
        Ok(match condition {
            // As WHERE means it: `= null` asks whether the field is null, a
            // null field is unequal to every value, and it is never ordered.
            Condition::Compare(filter) => {
                let field = Expression::field(filter.field.clone());
                let value = Expression::Value {
                    value: filter.value.clone(),
                };
                let (_, types) = self.value(&value)?;
                let null = types == [RuntimeValueType::Null];
                if null && filter.comparison.is_ordering() {
                    return Err(Error::Binding(format!(
                        "ordering comparison against null is not supported for {:?}",
                        filter.field
                    )));
                }
                let compared = self.test(&field, filter.comparison, &value)?;
                let BoundExpression::Compare { left, right, .. } = compared.clone() else {
                    unreachable!("a test binds to a comparison");
                };
                let BoundExpression::Value { value } = *right else {
                    unreachable!("the right side was a value");
                };
                let listed = BoundExpression::In {
                    operand: left,
                    values: vec![value],
                };
                match filter.comparison {
                    ComparisonOperator::Equal => listed,
                    ComparisonOperator::NotEqual => BoundExpression::Not {
                        member: Box::new(listed),
                    },
                    _ => BoundExpression::Holds {
                        member: Box::new(compared),
                    },
                }
            }
            Condition::In { field, values } => {
                let accepted = ensure_field(field, self.fields)?;
                BoundExpression::In {
                    operand: Box::new(BoundExpression::Field {
                        name: field.clone(),
                    }),
                    values: values
                        .iter()
                        .map(|value| match value {
                            ValueExpr::Literal(value) => Ok(literal_for(value.clone(), accepted)),
                            ValueExpr::Parameter(name) => {
                                self.parameters.get(name).cloned().ok_or_else(|| {
                                    Error::Binding(format!("missing query parameter ${name}"))
                                })
                            }
                        })
                        .collect::<Result<_>>()?,
                }
            }
            Condition::InQuery { .. } => {
                return Err(Error::Binding(
                    "a subquery is run by the query pipeline before binding; this path does not take one".into(),
                ))
            }
            Condition::Test {
                left,
                comparison,
                right,
            } => self.test(left, *comparison, right)?,
            Condition::Any { members: any } => BoundExpression::Any {
                members: members(any)?,
            },
            Condition::All { members: all } => BoundExpression::All {
                members: members(all)?,
            },
            Condition::Not { member } => BoundExpression::Not {
                member: Box::new(self.condition(member)?),
            },
        })
    }
}

/// Checks that `types` can enter arithmetic and reports whether they are all
/// unsigned. A field with no declared type passes and is checked per row.
fn whole_numbers(types: &[RuntimeValueType], text: &str) -> Result<bool> {
    let mut unsigned = true;
    let mut any = false;
    for value_type in present(types) {
        any = true;
        match value_type {
            RuntimeValueType::Unsigned => {}
            RuntimeValueType::Integer => unsigned = false,
            RuntimeValueType::Decimal => {
                return Err(Error::Binding(format!(
                    "{text}: arithmetic on decimal values is not built; it takes integer and unsigned values"
                )))
            }
            _ => {
                return Err(Error::Binding(format!(
                    "{text}: arithmetic takes integer and unsigned values, not {types:?}"
                )))
            }
        }
    }
    Ok(any && unsigned)
}

/// The value types each column of a grouped result holds, for HAVING.
pub(super) fn grouped_fields(
    aggregation: &crate::Aggregation,
    fields: &FieldCatalog,
) -> Result<FieldCatalog> {
    let mut grouped = FieldCatalog::new();
    for key in &aggregation.group_by {
        grouped.insert(key.clone(), ensure_field(key, fields)?.to_vec());
    }
    for output in &aggregation.outputs {
        let source = match &output.field {
            Some(field) => ensure_field(field, fields)?.to_vec(),
            None => Vec::new(),
        };
        let types = match output.function {
            crate::AggregateFunction::Count => vec![RuntimeValueType::Unsigned],
            // A sum that leaves its field's range is a decimal; a row that
            // holds one is read as it is.
            crate::AggregateFunction::Sum => {
                let mut types = vec![RuntimeValueType::Null];
                types.extend(present(&source));
                types
            }
            crate::AggregateFunction::Avg => nullable(RuntimeValueType::Decimal),
            crate::AggregateFunction::Min | crate::AggregateFunction::Max => {
                let mut types = vec![RuntimeValueType::Null];
                types.extend(present(&source));
                types
            }
        };
        grouped.insert(output.alias.clone(), types);
    }
    Ok(grouped)
}
