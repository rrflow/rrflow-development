//! Binding a parsed query to the schema and its index candidates.

use super::*;
use rrflow_kv::TableStatistics;

pub fn bind(query: &Query, parameters: &Parameters, catalog: &Catalog) -> Result<BoundQuery> {
    let (bound, required) = prepare_binding(query, parameters, catalog, None)?;
    catalog.require_version_sources(&required)?;
    Ok(bound)
}

/// Resolve the one canonical binding and its catalogue requirements before
/// admitting source acquisition. The caller must satisfy `required` before
/// exposing or executing this binding.
pub(crate) fn prepare_binding(
    query: &Query,
    parameters: &Parameters,
    catalog: &Catalog,
    functions: Option<&dyn StoredFunctions>,
) -> Result<(BoundQuery, Vec<RuntimeVersionedSource>)> {
    query
        .validate()
        .map_err(|error| Error::Binding(error.to_string()))?;
    let known_at_cursor = match &query.temporal.known_at {
        CursorExpr::Head => catalog.read.commit_cursor,
        CursorExpr::Literal(value) => *value,
        CursorExpr::Parameter(name) => parameter_u64(parameters, name, "known cursor")?,
    };
    if known_at_cursor > catalog.read.commit_cursor {
        return Err(Error::Binding(format!(
            "known cursor {known_at_cursor} exceeds captured head {}",
            catalog.read.commit_cursor
        )));
    }
    let schema = catalog.schema_at(known_at_cursor).ok_or_else(|| {
        Error::Binding(format!(
            "no schema was visible at known cursor {known_at_cursor}"
        ))
    })?;
    // A `$name` the caller gives no value for is the stored parameter of
    // that name, as the schema in force at the known cursor defines it. The
    // known cursor itself is the caller's, since it chooses that schema.
    let stored;
    let parameters = if schema
        .parameters
        .keys()
        .all(|name| parameters.contains_key(name))
    {
        parameters
    } else {
        let mut merged = parameters.clone();
        for (name, parameter) in &schema.parameters {
            merged
                .entry(name.clone())
                .or_insert_with(|| parameter.value.clone());
        }
        stored = merged;
        &stored
    };
    let valid_at = resolve_u64_time(&query.temporal.valid_at, parameters, "valid time")?;
    // What commits kept about the one table the statement reads, when its
    // newest state is what the statement asks about.
    let newest = catalog
        .table
        .as_ref()
        .filter(|table| {
            query.join.is_none()
                && known_at_cursor == catalog.read.commit_cursor
                && table.source == query.source
        })
        .map(|table| table.statistics);
    let coverage = newest.and_then(|kept| CurrentCoverage::at(&kept, valid_at));
    // A catalogue that captured the table's versions answers from them.
    let reads_versions = catalog.covers_version_sources(&version_sources_for_sources(
        std::slice::from_ref(&query.source),
    ));
    let source_fields = fields_for_source(&query.source, schema)?;
    let mut fields = if let Some(join) = &query.join {
        let right_fields = fields_for_source(&join.source, schema)?;
        let left_types = ensure_field(&join.left_field, &source_fields)?;
        let right_types = ensure_field(&join.right_field, &right_fields)?;
        if !left_types.iter().any(|left| {
            *left != RuntimeValueType::Null && right_types.iter().any(|right| left == right)
        }) {
            return Err(Error::Binding(format!(
                "join fields {:?} and {:?} have incompatible types",
                join.left_field, join.right_field
            )));
        }
        joined_field_catalog(&source_fields, &right_fields, join.kind)
    } else {
        source_fields
    };
    // Computed columns are typed first: a filter, a sort key, a group key and
    // a total may each name one. They and the totals may read a schemaless
    // property, as a plain projection may; a predicate may not. A group key or
    // a total that names a computed column means that column, also in a table
    // that allows undeclared properties.
    let mut projection = query.projection.clone();
    let mut projected = fields.clone();
    let read = query
        .computed
        .iter()
        .flat_map(|column| column.expression.fields())
        .chain(match &query.projection {
            Projection::Aggregate(aggregation) => aggregation
                .reads()
                .filter(|name| !query.computed.iter().any(|column| column.name == *name))
                .collect(),
            _ => Vec::new(),
        });
    for field in read {
        if !projected.contains_key(field) && is_schemaless_record_projection(field, query, schema) {
            projected.insert(field.to_owned(), Vec::new());
        }
    }
    let mut computed = Vec::new();
    for column in &query.computed {
        if projected.contains_key(&column.name) {
            return Err(Error::Binding(format!(
                "computed column {:?} takes the name of a field of the source; give it another name",
                column.name
            )));
        }
        let (expression, types) = ExpressionBinder {
            parameters,
            fields: &projected,
            functions,
        }
        .value(&column.expression)?;
        projected.insert(column.name.clone(), types.clone());
        fields.insert(column.name.clone(), types);
        computed.push(BoundComputed {
            name: column.name.clone(),
            expression,
        });
    }
    // A total over an expression reads a hidden column that holds it.
    if let Projection::Aggregate(aggregation) = &mut projection {
        for output in &mut aggregation.outputs {
            let Some(expression) = output.expression.take() else {
                continue;
            };
            let name = hidden_name("total", computed.len(), &fields)?;
            let (expression, types) = ExpressionBinder {
                parameters,
                fields: &projected,
                functions,
            }
            .value(&expression)
            .map_err(|error| total_error(output, error, &name))?;
            fields.insert(name.clone(), types);
            computed.push(BoundComputed {
                name: name.clone(),
                expression,
            });
            output.field = Some(name.clone());
            // Checked here, where the total still has its own words.
            bind_aggregation(
                &crate::Aggregation {
                    group_by: Vec::new(),
                    outputs: vec![output.clone()],
                },
                &fields,
            )
            .map_err(|error| total_error(output, error, &name))?;
        }
    }
    let filters = query
        .filters
        .iter()
        .map(|filter| bind_filter(filter, parameters, &fields))
        .collect::<Result<Vec<_>>>()?;
    // A condition that compares computed values is evaluated whole, row by
    // row, into a hidden boolean column that WHERE then reads like any field.
    // Inside it a comparison of computed values is unknown on null; a plain
    // comparison keeps its two-valued meaning.
    let mut tests = Vec::new();
    let conditions = {
        let binder = ExpressionBinder {
            parameters,
            fields: &fields,
            functions,
        };
        query
            .conditions
            .iter()
            .map(|condition| {
                if !condition.has_test() {
                    return bind_condition(condition, parameters, &fields);
                }
                let name = format!("{HIDDEN_PREFIX}test.{}", tests.len());
                tests.push(BoundComputed {
                    name: name.clone(),
                    expression: binder.condition(condition)?,
                });
                Ok(BoundCondition::Compare(BoundFilter {
                    field: name,
                    comparison: ComparisonOperator::Equal,
                    value: RuntimeValue::Bool(true),
                }))
            })
            .collect::<Result<Vec<_>>>()?
    };
    for test in tests {
        if fields.contains_key(&test.name) {
            return Err(Error::Binding(format!(
                "field {:?} takes a name the query engine keeps for itself",
                test.name
            )));
        }
        fields.insert(
            test.name.clone(),
            vec![RuntimeValueType::Null, RuntimeValueType::Bool],
        );
        computed.push(test);
    }
    // An index holds stored fields; a query that computes values reads its
    // source, where every field an expression names is present.
    let reads_source = !computed.is_empty();
    // A grouped query orders by its keys and totals; a total's type is its
    // function's, checked with the totals below.
    for key in &query.order {
        if let Projection::Aggregate(aggregation) = &projection {
            if aggregation.output(&key.field).is_some() {
                continue;
            }
        }
        ensure_orderable(&key.field, &fields)?;
    }
    // Dynamic projections have no durable declared type. Admit them only
    // after filter binding so projection cannot authorize an untyped predicate.
    // Arrow materialization derives a lossless representation from this
    // request's bounded rows, without changing the authoritative schema.
    if let Projection::Fields(projected) = &query.projection {
        for field in projected {
            // The ranking adds these to every row it keeps.
            if query.nearest.is_some() && matches!(field.as_str(), "_distance" | "_rank") {
                continue;
            }
            if query
                .nearest
                .as_ref()
                .is_some_and(|nearest| nearest.fuse.is_some())
                && crate::HYBRID_FIELDS.contains(&field.as_str())
            {
                continue;
            }
            if !fields.contains_key(field) && is_schemaless_record_projection(field, query, schema)
            {
                fields.insert(field.clone(), Vec::new());
            }
            let _ = ensure_field(field, &fields)?;
        }
    }
    if let Projection::Aggregate(aggregation) = &projection {
        let read = aggregation.reads().map(str::to_owned).collect::<Vec<_>>();
        for field in read {
            if !fields.contains_key(&field)
                && is_schemaless_record_projection(&field, query, schema)
            {
                fields.insert(field, Vec::new());
            }
        }
        bind_aggregation(aggregation, &fields)?;
    }
    let having = match (&query.having, &projection) {
        (Some(having), Projection::Aggregate(aggregation)) => Some(
            ExpressionBinder {
                parameters,
                fields: &grouped_fields(aggregation, &fields)?,
                functions,
            }
            .condition(having)?,
        ),
        (Some(_), _) => {
            return Err(Error::Binding(
                "HAVING keeps groups; it needs GROUP BY or a total in PROJECT".into(),
            ))
        }
        (None, _) => None,
    };
    if query.join.is_some()
        && query
            .filters
            .iter()
            .any(|filter| filter.comparison.is_match())
    {
        return Err(Error::Binding(
            "MATCH scoring is not defined over joined row identities".into(),
        ));
    }
    let filter_fields = query
        .filters
        .iter()
        .map(|filter| filter.field.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let index_candidates = if query.join.is_none() && !reads_source {
        catalog
            .indexes
            .entries
            .values()
            .filter(|entry| entry.definition.source == query.source)
            .filter(|entry| entry.maintenance.is_some())
            .filter(|entry| {
                entry.result_identity_version
                    == Some(rrflow_core::result_identity::RESULT_IDENTITY_VERSION)
            })
            .filter_map(|entry| {
                let matched_prefix = entry
                    .definition
                    .fields
                    .iter()
                    .take_while(|field| filter_fields.contains(field.as_str()))
                    .count();
                let predicates = entry
                    .definition
                    .filters
                    .iter()
                    .map(|filter| match &filter.value {
                        // Typed as the query's own filters are, so a view's
                        // filter equals the same filter written in a query.
                        ValueExpr::Literal(value) => Some(BoundFilter {
                            field: filter.field.clone(),
                            comparison: filter.comparison,
                            value: literal_for(
                                value.clone(),
                                fields.get(&filter.field).map_or(&[], Vec::as_slice),
                            ),
                        }),
                        ValueExpr::Parameter(_) => None,
                    })
                    .collect::<Option<Vec<_>>>()?;
                (matched_prefix > 0).then(|| BoundIndexCandidate {
                    id: entry.definition.id.clone(),
                    generation: entry.stamp.generation,
                    source_cursor: entry.stamp.source_cursor,
                    state: entry.stamp.state,
                    config_digest: entry.stamp.config_digest.clone(),
                    artifact_digest: entry.stamp.artifact_digest.clone(),
                    built_valid_at: entry.built_valid_at,
                    holds: entry
                        .built_valid_at
                        .is_some_and(|built| built_holds(built, valid_at, newest.as_ref())),
                    artifact_rows: entry.artifact_rows,
                    fields: entry.definition.fields.clone(),
                    matched_prefix,
                    kind: entry.definition.kind.clone(),
                    predicates,
                })
            })
            .collect()
    } else {
        Vec::new()
    };
    let version_sources = bound_version_sources(
        query,
        &filters,
        schema,
        (newest.is_some() && !reads_versions).then_some(valid_at),
    )?;
    let commit_indexes = match (&query.source, &query.join) {
        (Source::Record { kind }, None) if !reads_source => {
            let model = schema
                .logical_model(kind)
                .map_err(|error| Error::Binding(error.to_string()))?;
            catalog
                .indexes
                .entries
                .values()
                .filter(|entry| {
                    entry.definition.source == query.source
                        && entry.definition.filters.is_empty()
                        && matches!(
                            entry.definition.kind,
                            IndexKind::Scalar | IndexKind::Bm25 { .. }
                        )
                })
                .map(|entry| BoundCommitIndex {
                    id: entry.definition.id.clone(),
                    kind: entry.definition.kind.clone(),
                    fields: entry.definition.fields.clone(),
                    model,
                    holds: coverage.is_some_and(|coverage| {
                        coverage >= CurrentCoverage::of_index(&entry.definition.kind)
                    }),
                })
                .collect()
        }
        _ => Vec::new(),
    };
    // A query a commit-bound index can serve at the head is addressed like an
    // identity read: its catalogue needs only the schema, because the index
    // names the identities to read.
    let commit_served = query.join.is_none()
        && known_at_cursor == catalog.read.commit_cursor
        && select_commit_index(
            &commit_indexes,
            &filters,
            ranked_rows(query.limit, query.offset),
            filters
                .iter()
                .find(|filter| filter.comparison.is_match())
                .map(|filter| filter.field.as_str()),
            ranked_cut_allowed(&conditions, &projection),
        )
        .is_some();
    let addressed = query.join.is_none()
        && (commit_served
            || matches!(
                version_sources.as_slice(),
                [RuntimeVersionedSource::Identity { .. }
                    | RuntimeVersionedSource::Current { .. }
                    | RuntimeVersionedSource::IdentityRange { .. }
                    | RuntimeVersionedSource::Adjacency { .. }]
            ));
    // A total over a range of identities has no kept number to be compared
    // with, so it is read from authenticated versions.
    let current = match (coverage, version_sources.as_slice()) {
        _ if reads_versions || query.nearest.is_some() => None,
        (
            Some(coverage),
            [RuntimeVersionedSource::Records { kind: Some(kind) }
            | RuntimeVersionedSource::Relations { kind: Some(kind) }],
        ) => Some((coverage, kind)),
        (Some(coverage), [RuntimeVersionedSource::IdentityRange { kind, .. }])
            if !projection.is_aggregate() =>
        {
            Some((coverage, kind))
        }
        _ => None,
    }
    .map(|(coverage, kind)| {
        let model = schema
            .logical_model(kind)
            .map_err(|error| Error::Binding(error.to_string()))?;
        Ok::<_, Error>(BoundCurrentRows { coverage, model })
    })
    .transpose()?;
    let source_cursor = catalog
        .source_watermarks
        .for_source_at(&query.source, known_at_cursor);
    let source_cursor = query.join.as_ref().map_or(source_cursor, |join| {
        source_cursor.max(
            catalog
                .source_watermarks
                .for_source_at(&join.source, known_at_cursor),
        )
    });
    let mut queried_sources = vec![query.source.clone()];
    if let Some(join) = &query.join {
        queried_sources.push(join.source.clone());
    }
    let required_catalogue_sources = if addressed || current.is_some() {
        vec![RuntimeVersionedSource::Schema]
    } else {
        version_sources_for_sources(&queried_sources)
    };
    // Addressed direct paths do not consume a family index generation. Like
    // traversal, their freshness coordinate is the requested known prefix;
    // exact family index candidates still require actual source watermarks.
    let source_cursor = if addressed {
        known_at_cursor
    } else {
        source_cursor
    };
    let nearest = query
        .nearest
        .as_ref()
        .map(|nearest| bind_nearest(nearest, parameters, &fields))
        .transpose()?;
    Ok((
        BoundQuery {
            contract_version: QUERY_CONTRACT_VERSION,
            read: catalog.read.clone(),
            source: query.source.clone(),
            join: query.join.clone(),
            valid_at,
            known_at_cursor,
            source_cursor,
            version_sources,
            field_types: fields,
            filters,
            conditions,
            projection,
            computed,
            having,
            order: query.order.clone(),
            limit: query.limit,
            offset: query.offset,
            explain_contract: query.explain_contract,
            explain_analyze: query.explain_analyze,
            schema_revision: schema.revision,
            nearest,
            index_candidates,
            commit_indexes,
            current,
        },
        required_catalogue_sources,
    ))
}

/// Whether an index built at one valid time shows what is visible at another:
/// from the last moment anything in its table starts or ends, nothing differs.
pub(crate) fn built_holds(built: u64, valid_at: u64, kept: Option<&TableStatistics>) -> bool {
    built == valid_at || kept.is_some_and(|kept| built.min(valid_at) >= kept.exact_from())
}

/// Resolves the query vector: a parameter becomes its `f32` components; a
/// named vector is read with the source at execution.
fn bind_nearest(
    nearest: &crate::Nearest,
    parameters: &Parameters,
    fields: &FieldCatalog,
) -> Result<BoundNearest> {
    let target = match &nearest.to {
        crate::NearestTarget::Vector(reference) => BoundNearestTarget::Vector {
            reference: reference.clone(),
        },
        crate::NearestTarget::Parameter(name) => {
            let Some(RuntimeValue::List(values)) = parameters.get(name) else {
                return Err(Error::Binding(format!(
                    "NEAREST parameter ${name} must be a list of numbers"
                )));
            };
            if values.is_empty() || values.len() > MAX_NEAREST_DIMENSIONS {
                return Err(Error::Binding(format!(
                    "NEAREST parameter ${name} must hold 1 to {MAX_NEAREST_DIMENSIONS} numbers"
                )));
            }
            let bits = values
                .iter()
                .map(|value| {
                    let component = match value {
                        RuntimeValue::Integer(value) => *value as f32,
                        RuntimeValue::Unsigned(value) => *value as f32,
                        RuntimeValue::Decimal(value) => value.parse::<f32>().map_err(|_| {
                            Error::Binding(format!(
                                "NEAREST parameter ${name} holds {value:?}, not a number"
                            ))
                        })?,
                        _ => {
                            return Err(Error::Binding(format!(
                                "NEAREST parameter ${name} must be a list of numbers"
                            )))
                        }
                    };
                    if !component.is_finite() {
                        return Err(Error::Binding(format!(
                            "NEAREST parameter ${name} holds a number outside f32"
                        )));
                    }
                    Ok(component.to_bits())
                })
                .collect::<Result<Vec<_>>>()?;
            BoundNearestTarget::Dense { bits }
        }
    };
    let fuse = nearest
        .fuse
        .as_ref()
        .map(|fuse| -> Result<BoundFuse> {
            Ok(BoundFuse {
                text: bind_filter(&fuse.text, parameters, fields)?,
                rank_constant: fuse.rank_constant,
            })
        })
        .transpose()?;
    Ok(BoundNearest {
        target,
        metric: nearest.metric,
        fuse,
    })
}

/// The most components a NEAREST query vector takes, as a stored vector.
const MAX_NEAREST_DIMENSIONS: usize = 1_048_576;

/// The value a filter compares with. A literal takes the field's number type
/// (`literal_for`); a parameter is already typed by its caller and is not
/// changed.
fn bind_value(
    value: &ValueExpr,
    parameters: &Parameters,
    accepted: &[RuntimeValueType],
) -> Result<RuntimeValue> {
    match value {
        ValueExpr::Literal(value) => Ok(literal_for(value.clone(), accepted)),
        ValueExpr::Parameter(name) => parameters
            .get(name)
            .cloned()
            .ok_or_else(|| Error::Binding(format!("missing query parameter ${name}"))),
    }
}

fn bind_filter(
    filter: &Filter,
    parameters: &Parameters,
    fields: &FieldCatalog,
) -> Result<BoundFilter> {
    let accepted = ensure_field(&filter.field, fields)?;
    let value = bind_value(&filter.value, parameters, accepted)?;
    ensure_value_type(&filter.field, &value, accepted)?;
    ensure_comparison(&filter.field, filter.comparison, &value)?;
    Ok(BoundFilter {
        field: filter.field.clone(),
        comparison: filter.comparison,
        value,
    })
}

/// The name of the hidden column a total or a comparison is computed into.
fn hidden_name(purpose: &str, ordinal: usize, fields: &FieldCatalog) -> Result<String> {
    let name = format!("{HIDDEN_PREFIX}{purpose}.{ordinal}");
    if fields.contains_key(&name) {
        return Err(Error::Binding(format!(
            "field {name:?} takes a name the query engine keeps for itself"
        )));
    }
    Ok(name)
}

/// Names the total a failed expression belongs to, not its hidden column.
fn total_error(output: &crate::Aggregate, error: Error, hidden: &str) -> Error {
    match error {
        Error::Binding(message) => Error::Binding(format!(
            "{} AS {}: {}",
            output.function.keyword(),
            output.alias,
            message.replace(hidden, "its expression")
        )),
        other => other,
    }
}

fn bind_condition(
    condition: &Condition,
    parameters: &Parameters,
    fields: &FieldCatalog,
) -> Result<BoundCondition> {
    let members = |members: &[Condition]| {
        members
            .iter()
            .map(|member| bind_condition(member, parameters, fields))
            .collect::<Result<Vec<_>>>()
    };
    Ok(match condition {
        Condition::Test { .. } => {
            return Err(Error::Integrity(
                "a comparison of computed values reached the plain condition binder".into(),
            ))
        }
        Condition::InQuery { .. } => return Err(Error::Binding(
            "a subquery is run by the query pipeline before binding; this path does not take one"
                .into(),
        )),
        Condition::Compare(filter) => {
            BoundCondition::Compare(bind_filter(filter, parameters, fields)?)
        }
        Condition::In { field, values } => {
            let accepted = ensure_field(field, fields)?;
            BoundCondition::In {
                field: field.clone(),
                values: {
                    let mut bound = Vec::new();
                    for value in values {
                        // A parameter that holds a list gives its members.
                        let members = match bind_value(value, parameters, accepted)? {
                            RuntimeValue::List(members)
                                if matches!(value, ValueExpr::Parameter(_)) =>
                            {
                                members
                            }
                            value => vec![value],
                        };
                        for value in members {
                            // A null in the list matches a null field; a field
                            // that is never null simply never matches it.
                            if value != RuntimeValue::Null {
                                ensure_value_type(field, &value, accepted)?;
                            }
                            bound.push(value);
                        }
                    }
                    if bound.is_empty() || bound.len() > crate::MAX_IN_VALUES {
                        return Err(Error::Binding(format!(
                            "IN takes 1..={} values; a list parameter gave {}",
                            crate::MAX_IN_VALUES,
                            bound.len()
                        )));
                    }
                    bound
                },
            }
        }
        Condition::Any { members: any } => BoundCondition::Any {
            members: members(any)?,
        },
        Condition::All { members: all } => BoundCondition::All {
            members: members(all)?,
        },
        Condition::Not { member } => BoundCondition::Not {
            member: Box::new(bind_condition(member, parameters, fields)?),
        },
    })
}

/// The rows a ranked index read must name for LIMIT after OFFSET.
pub(super) fn ranked_rows(limit: Option<usize>, offset: Option<usize>) -> Option<usize> {
    limit.map(|limit| limit.saturating_add(offset.unwrap_or(0)))
}

/// A ranked index read cuts at its top rows, which is exact only when
/// nothing after the ranking removes or counts rows.
pub(super) fn ranked_cut_allowed(conditions: &[BoundCondition], projection: &Projection) -> bool {
    conditions.is_empty() && !projection.is_aggregate()
}
