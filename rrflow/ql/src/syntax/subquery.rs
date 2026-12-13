//! What a query holds beyond its own clauses: computed columns, HAVING and
//! subqueries, and the rules each must meet.
//!
//! A subquery is a whole query in parentheses that does not read the outer
//! row. It returns one column: every value of it after `IN`, or its one value
//! where a value stands.

use super::*;

impl Query {
    /// Every source field this query reads outside its plain projection: in
    /// WHERE, ORDER BY, a computed column, a total, and a hybrid ranking. A
    /// computed column's name and a total's name are not source fields. A
    /// subquery's fields belong to the subquery.
    pub fn fields_read(&self) -> std::collections::BTreeSet<&str> {
        let computed = |name: &str| self.computed.iter().any(|column| column.name == name);
        let total = |name: &str| match &self.projection {
            Projection::Aggregate(aggregation) => aggregation.output(name).is_some(),
            _ => false,
        };
        let mut fields = std::collections::BTreeSet::new();
        fields.extend(self.filters.iter().map(|filter| filter.field.as_str()));
        fields.extend(self.conditions.iter().flat_map(Condition::fields));
        fields.extend(
            self.nearest
                .iter()
                .filter_map(|nearest| nearest.fuse.as_ref())
                .map(|fuse| fuse.text.field.as_str()),
        );
        fields.extend(
            self.order
                .iter()
                .map(|key| key.field.as_str())
                .filter(|field| !total(field)),
        );
        fields.extend(
            self.computed
                .iter()
                .flat_map(|column| column.expression.fields()),
        );
        if let Projection::Aggregate(aggregation) = &self.projection {
            fields.extend(aggregation.reads());
        }
        fields.retain(|field| !computed(field));
        fields
    }

    /// Whether this query, not its subqueries, calls a stored function.
    pub fn calls_stored(&self) -> bool {
        self.conditions.iter().any(Condition::calls_stored)
            || self.having.as_ref().is_some_and(Condition::calls_stored)
            || self
                .computed
                .iter()
                .any(|column| column.expression.calls_stored())
            || matches!(&self.projection, Projection::Aggregate(aggregation)
            if aggregation.outputs.iter().any(|output| {
                output.expression.as_ref().is_some_and(Expression::calls_stored)
            }))
    }

    /// Calls `visit` on each subquery this query holds directly.
    pub fn subqueries<'a>(&'a self, visit: &mut dyn FnMut(&'a Query)) {
        for condition in self.conditions.iter().chain(&self.having) {
            condition.subqueries(visit);
        }
        for column in &self.computed {
            column.expression.subqueries(visit);
        }
        if let Projection::Aggregate(aggregation) = &self.projection {
            for expression in aggregation
                .outputs
                .iter()
                .filter_map(|output| output.expression.as_ref())
            {
                expression.subqueries(visit);
            }
        }
    }

    /// As `subqueries`, with each subquery open to change.
    pub fn subqueries_mut(&mut self, visit: &mut dyn FnMut(&mut Query)) {
        for condition in self.conditions.iter_mut().chain(&mut self.having) {
            condition.subqueries_mut(visit);
        }
        for column in &mut self.computed {
            column.expression.subqueries_mut(visit);
        }
        if let Projection::Aggregate(aggregation) = &mut self.projection {
            for expression in aggregation
                .outputs
                .iter_mut()
                .filter_map(|output| output.expression.as_mut())
            {
                expression.subqueries_mut(visit);
            }
        }
    }

    /// Whether `test` holds for this query or any query nested in it.
    pub fn any_query(&self, test: &dyn Fn(&Query) -> bool) -> bool {
        if test(self) {
            return true;
        }
        let mut found = false;
        self.subqueries(&mut |query| found |= query.any_query(test));
        found
    }

    /// The one column a subquery returns, by its name in the result.
    pub fn single_column(&self) -> Option<&str> {
        match &self.projection {
            Projection::Fields(fields) => match fields.as_slice() {
                [field] => Some(field),
                _ => None,
            },
            Projection::Aggregate(aggregation) => {
                match (
                    aggregation.group_by.as_slice(),
                    aggregation.outputs.as_slice(),
                ) {
                    ([key], []) => Some(key),
                    ([], [output]) => Some(&output.alias),
                    _ => None,
                }
            }
            Projection::All => None,
        }
    }

    pub(super) fn validate_computed(&self) -> Result<(), ParseError> {
        if self.computed.len() > MAX_COMPUTED_COLUMNS {
            return Err(ParseError::new(
                0,
                format!("PROJECT takes at most {MAX_COMPUTED_COLUMNS} computed columns"),
            ));
        }
        let mut names = std::collections::BTreeSet::new();
        for column in &self.computed {
            validate_field(&column.name, 0)?;
            column.expression.validate()?;
            if !names.insert(column.name.as_str()) {
                return Err(ParseError::new(
                    0,
                    format!("two computed columns are named {:?}", column.name),
                ));
            }
            let placed = match &self.projection {
                Projection::All => true,
                Projection::Fields(fields) => fields.contains(&column.name),
                Projection::Aggregate(aggregation) => {
                    if aggregation.output(&column.name).is_some() {
                        return Err(ParseError::new(
                            0,
                            format!("{:?} names both a computed column and a total", column.name),
                        ));
                    }
                    aggregation.group_by.contains(&column.name)
                }
            };
            if !placed {
                return Err(ParseError::new(
                    0,
                    format!(
                        "computed column {:?} is neither projected nor a GROUP BY key",
                        column.name
                    ),
                ));
            }
        }
        if self.computed.is_empty() {
            return Ok(());
        }
        if self
            .filters
            .iter()
            .any(|filter| filter.comparison.is_match() && names.contains(filter.field.as_str()))
        {
            return Err(ParseError::new(
                0,
                "MATCH ranks a stored field, not a computed column",
            ));
        }
        Ok(())
    }

    pub(super) fn validate_having(&self) -> Result<(), ParseError> {
        let Some(having) = &self.having else {
            return Ok(());
        };
        let Projection::Aggregate(aggregation) = &self.projection else {
            return Err(ParseError::new(
                0,
                "HAVING keeps groups; it needs GROUP BY or a total in PROJECT",
            ));
        };
        if self
            .filters
            .iter()
            .any(|filter| filter.comparison.is_match())
        {
            return Err(ParseError::new(
                0,
                "HAVING over a MATCH ranking is not built",
            ));
        }
        let mut nodes = 0;
        having.validate(1, &mut nodes)?;
        for field in having.fields() {
            if !aggregation.group_by.iter().any(|key| key == field)
                && aggregation.output(field).is_none()
            {
                return Err(ParseError::new(
                    0,
                    format!("HAVING {field:?} names neither a GROUP BY key nor a total"),
                ));
            }
        }
        Ok(())
    }

    pub(super) fn validate_subqueries(&self) -> Result<(), ParseError> {
        let mut count = 0;
        self.validate_nested(0, &mut count)
    }

    fn validate_nested(&self, depth: usize, count: &mut usize) -> Result<(), ParseError> {
        let mut result = Ok(());
        self.subqueries(&mut |query| {
            if result.is_err() {
                return;
            }
            *count += 1;
            result = if *count > MAX_SUBQUERIES {
                Err(ParseError::new(
                    0,
                    format!("a query holds at most {MAX_SUBQUERIES} subqueries"),
                ))
            } else if depth + 1 > MAX_SUBQUERY_DEPTH {
                Err(ParseError::new(
                    0,
                    format!("subqueries nest deeper than {MAX_SUBQUERY_DEPTH}"),
                ))
            } else if query.explain_contract || query.explain_analyze {
                Err(ParseError::new(0, "a subquery does not take EXPLAIN"))
            } else if query.single_column().is_none() {
                Err(ParseError::new(
                    0,
                    "a subquery returns one column: PROJECT one field, one total, or one GROUP BY key",
                ))
            } else {
                query
                    .validate_own()
                    .and_then(|()| query.validate_nested(depth + 1, count))
            };
        });
        result
    }
}
