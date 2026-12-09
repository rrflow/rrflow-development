use crate::contract::invalid;
use rrflow_core::{Result, RuntimeProperties, RuntimeValue};
use rrflow_kv::value_order::{compare_values, is_orderable};
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

const MAX_FILTER_DEPTH: usize = 32;
const MAX_FILTER_NODES: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "operator", rename_all = "snake_case")]
pub enum FilterOperator {
    Equals {
        value: RuntimeValue,
    },
    NotEquals {
        value: RuntimeValue,
    },
    In {
        values: Vec<RuntimeValue>,
    },
    Range {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gt: Option<RuntimeValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gte: Option<RuntimeValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lt: Option<RuntimeValue>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lte: Option<RuntimeValue>,
    },
    Exists {
        value: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FilterCondition {
    pub property: String,
    #[serde(flatten)]
    pub operator: FilterOperator,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FilterExpression {
    Condition { condition: FilterCondition },
    All { filters: Vec<FilterExpression> },
    Any { filters: Vec<FilterExpression> },
    Not { filter: Box<FilterExpression> },
}

impl FilterExpression {
    pub fn validate(&self) -> Result<()> {
        let mut nodes = 0;
        self.validate_at(0, &mut nodes)
    }

    pub fn matches(&self, properties: &RuntimeProperties) -> bool {
        match self {
            Self::Condition { condition } => condition.matches(properties),
            Self::All { filters } => filters.iter().all(|filter| filter.matches(properties)),
            Self::Any { filters } => filters.iter().any(|filter| filter.matches(properties)),
            Self::Not { filter } => !filter.matches(properties),
        }
    }

    pub fn referenced_properties(&self) -> Vec<String> {
        let mut values = Vec::new();
        self.collect_properties(&mut values);
        values.sort();
        values.dedup();
        values
    }

    fn validate_at(&self, depth: usize, nodes: &mut usize) -> Result<()> {
        *nodes += 1;
        if depth > MAX_FILTER_DEPTH || *nodes > MAX_FILTER_NODES {
            return invalid("vector filter exceeds depth or node limit");
        }
        match self {
            Self::Condition { condition } => condition.validate(),
            Self::All { filters } | Self::Any { filters } => {
                if filters.is_empty() {
                    return invalid("vector all/any filter must contain at least one child");
                }
                for filter in filters {
                    filter.validate_at(depth + 1, nodes)?;
                }
                Ok(())
            }
            Self::Not { filter } => filter.validate_at(depth + 1, nodes),
        }
    }

    fn collect_properties(&self, values: &mut Vec<String>) {
        match self {
            Self::Condition { condition } => values.push(condition.property.clone()),
            Self::All { filters } | Self::Any { filters } => {
                for filter in filters {
                    filter.collect_properties(values);
                }
            }
            Self::Not { filter } => filter.collect_properties(values),
        }
    }
}

impl FilterCondition {
    fn validate(&self) -> Result<()> {
        if self.property.trim().is_empty() || self.property.as_bytes().contains(&0) {
            return invalid("vector filter property must be non-empty and contain no NUL bytes");
        }
        match &self.operator {
            FilterOperator::In { values } if values.is_empty() => {
                invalid("vector in filter must contain at least one value")
            }
            FilterOperator::Range { gt, gte, lt, lte } => {
                if gt.is_some() && gte.is_some() {
                    return invalid("vector range filter cannot set both gt and gte");
                }
                if lt.is_some() && lte.is_some() {
                    return invalid("vector range filter cannot set both lt and lte");
                }
                if gt.is_none() && gte.is_none() && lt.is_none() && lte.is_none() {
                    return invalid("vector range filter must declare a bound");
                }
                for value in [gt, gte, lt, lte].into_iter().flatten() {
                    if !is_orderable(value) {
                        return invalid(
                            "vector range bounds must be integer, unsigned, decimal, or string",
                        );
                    }
                }
                let lower = gt.as_ref().or(gte.as_ref());
                let upper = lt.as_ref().or(lte.as_ref());
                if let (Some(lower), Some(upper)) = (lower, upper) {
                    let ordering = compare_values(lower, upper).ok_or_else(|| {
                        rrflow_core::Error::InvalidRuntime {
                            reason: "vector range bounds use incompatible value types".into(),
                        }
                    })?;
                    if ordering == Ordering::Greater
                        || (ordering == Ordering::Equal && (gt.is_some() || lt.is_some()))
                    {
                        return invalid("vector range lower bound must precede its upper bound");
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn matches(&self, properties: &RuntimeProperties) -> bool {
        let actual = properties.get(&self.property);
        match &self.operator {
            FilterOperator::Equals { value } => actual == Some(value),
            FilterOperator::NotEquals { value } => actual.is_some_and(|actual| actual != value),
            FilterOperator::In { values } => {
                actual.is_some_and(|actual| values.iter().any(|value| value == actual))
            }
            FilterOperator::Exists { value } => actual.is_some() == *value,
            FilterOperator::Range { gt, gte, lt, lte } => actual.is_some_and(|actual| {
                gt.as_ref()
                    .is_none_or(|bound| compare_values(actual, bound) == Some(Ordering::Greater))
                    && gte.as_ref().is_none_or(|bound| {
                        compare_values(actual, bound)
                            .is_some_and(|ordering| ordering != Ordering::Less)
                    })
                    && lt
                        .as_ref()
                        .is_none_or(|bound| compare_values(actual, bound) == Some(Ordering::Less))
                    && lte.as_ref().is_none_or(|bound| {
                        compare_values(actual, bound)
                            .is_some_and(|ordering| ordering != Ordering::Greater)
                    })
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_properties_have_explicit_boolean_semantics() {
        let properties = RuntimeProperties::new();
        let exists = FilterExpression::Condition {
            condition: FilterCondition {
                property: "missing".into(),
                operator: FilterOperator::Exists { value: false },
            },
        };
        assert!(exists.matches(&properties));
    }
}
