//! Parameters, field catalogues and type checks.

use super::*;
use crate::{AggregateFunction, Aggregation, SchemaSection};

pub(super) fn parameter_u64(parameters: &Parameters, name: &str, label: &str) -> Result<u64> {
    match parameters.get(name) {
        Some(RuntimeValue::Unsigned(value)) => Ok(*value),
        Some(_) => Err(Error::Binding(format!(
            "{label} parameter ${name} must be unsigned"
        ))),
        None => Err(Error::Binding(format!("missing query parameter ${name}"))),
    }
}

pub(super) fn ensure_field<'a>(
    field: &str,
    fields: &'a FieldCatalog,
) -> Result<&'a [RuntimeValueType]> {
    fields.get(field).map(Vec::as_slice).ok_or_else(|| {
        Error::Binding(format!(
            "field {field:?} is not present in the selected source"
        ))
    })
}

/// The fields of a join's rows. A LEFT JOIN's right fields may each be
/// null, for a left row with no pair.
pub(super) fn joined_field_catalog(
    left: &FieldCatalog,
    right: &FieldCatalog,
    kind: crate::JoinKind,
) -> FieldCatalog {
    left.iter()
        .map(|(field, types)| (format!("left.{field}"), types.clone()))
        .chain(right.iter().map(|(field, types)| {
            let mut types = types.clone();
            if kind == crate::JoinKind::Left && !types.contains(&RuntimeValueType::Null) {
                types.insert(0, RuntimeValueType::Null);
            }
            (format!("right.{field}"), types)
        }))
        .collect()
}

pub(super) fn is_schemaless_record_projection(
    field: &str,
    query: &Query,
    schema: &RuntimeSchemaRegistry,
) -> bool {
    let (source, property) = match &query.join {
        Some(join) => match field.split_once('.') {
            Some(("left", property)) => (&query.source, property),
            Some(("right", property)) => (&join.source, property),
            _ => return false,
        },
        None => (&query.source, field),
    };
    if property.is_empty() || property.contains('.') {
        return false;
    }
    let Source::Record { kind } = source else {
        return false;
    };
    schema.tables.get(kind).is_some_and(|table| {
        table.model.is_record_like() && table.mode == rrflow_core::RuntimeSchemaMode::Schemaless
    })
}

/// A whole-number literal as the field's own number type. A query writes
/// `500` or `-5` without saying which of the two whole-number types it
/// means; the field decides. A value that already fits, one the field's type
/// cannot hold, and every other kind of value are returned as written, so the
/// type check that follows still refuses what does not belong.
pub(super) fn literal_for(value: RuntimeValue, accepted: &[RuntimeValueType]) -> RuntimeValue {
    if accepted.iter().any(|expected| expected.matches(&value)) {
        return value;
    }
    let takes = |wanted| accepted.contains(&wanted);
    match value {
        RuntimeValue::Unsigned(whole) if takes(RuntimeValueType::Integer) => {
            i64::try_from(whole).map_or(RuntimeValue::Unsigned(whole), RuntimeValue::Integer)
        }
        RuntimeValue::Integer(whole) if takes(RuntimeValueType::Unsigned) => {
            u64::try_from(whole).map_or(RuntimeValue::Integer(whole), RuntimeValue::Unsigned)
        }
        other => other,
    }
}

pub(super) fn ensure_value_type(
    field: &str,
    value: &RuntimeValue,
    accepted: &[RuntimeValueType],
) -> Result<()> {
    if accepted.iter().any(|expected| expected.matches(value)) {
        Ok(())
    } else {
        Err(Error::Binding(format!(
            "filter value for {field:?} does not match accepted types {accepted:?}"
        )))
    }
}

pub(super) fn ensure_comparison(
    field: &str,
    comparison: ComparisonOperator,
    value: &RuntimeValue,
) -> Result<()> {
    if comparison.is_match() && !matches!(value, RuntimeValue::String(_)) {
        return Err(Error::Binding(format!(
            "MATCH requires a string query for {field:?}"
        )));
    }
    if !comparison.is_ordering()
        || matches!(
            value,
            RuntimeValue::Integer(_) | RuntimeValue::Unsigned(_) | RuntimeValue::String(_)
        )
    {
        Ok(())
    } else {
        Err(Error::Binding(format!(
            "ordering comparison {} is not supported for the value type of {field:?}",
            comparison_label(comparison)
        )))
    }
}

/// ORDER BY needs a field whose non-null values have one type that sorts
/// correctly in its Arrow column. A decimal is stored as text, so it would
/// sort lexicographically ("10.5" before "9.1"); several types share one
/// opaque encoding. Both are refused rather than ordered wrongly.
pub(super) fn ensure_orderable(field: &str, fields: &FieldCatalog) -> Result<()> {
    let types = ensure_field(field, fields)?;
    let mut ordered = types
        .iter()
        .filter(|value_type| **value_type != RuntimeValueType::Null);
    match (ordered.next(), ordered.next()) {
        (
            Some(
                RuntimeValueType::Bool
                | RuntimeValueType::Integer
                | RuntimeValueType::Unsigned
                | RuntimeValueType::String
                | RuntimeValueType::Digest,
            ),
            None,
        ) => Ok(()),
        _ => Err(Error::Binding(format!(
            "ORDER BY {field:?} needs one bool, integer, unsigned, string or digest type; it has {types:?}"
        ))),
    }
}

/// Every key and total names a field of the source, and a total's function
/// suits the field's declared type: SUM and AVG one integer or one unsigned
/// type, MIN and MAX one type that sorts correctly. A schemaless field
/// declares no type, so execution checks the values it holds instead.
pub(super) fn bind_aggregation(aggregation: &Aggregation, fields: &FieldCatalog) -> Result<()> {
    for key in &aggregation.group_by {
        ensure_field(key, fields)?;
    }
    for output in &aggregation.outputs {
        let Some(field) = &output.field else {
            continue;
        };
        let types = ensure_field(field, fields)?;
        let mut values = types
            .iter()
            .filter(|value_type| **value_type != RuntimeValueType::Null);
        let only = match (values.next(), values.next()) {
            (only, None) => only,
            (Some(_), Some(_)) => {
                return Err(Error::Binding(format!(
                    "{}({field}) needs one value type; it has {types:?}",
                    output.function.keyword()
                )))
            }
            (None, Some(_)) => unreachable!("a second value follows a first"),
        };
        let accepted = match (output.function, only) {
            (AggregateFunction::Count, _) | (_, None) => true,
            (AggregateFunction::Sum | AggregateFunction::Avg, Some(value_type)) => matches!(
                value_type,
                RuntimeValueType::Integer | RuntimeValueType::Unsigned
            ),
            (AggregateFunction::Min | AggregateFunction::Max, Some(value_type)) => matches!(
                value_type,
                RuntimeValueType::Bool
                    | RuntimeValueType::Integer
                    | RuntimeValueType::Unsigned
                    | RuntimeValueType::String
                    | RuntimeValueType::Digest
            ),
        };
        if !accepted {
            return Err(Error::Binding(format!(
                "{}({field}) is not defined for {types:?} values",
                output.function.keyword()
            )));
        }
    }
    Ok(())
}

pub(super) fn comparison_label(comparison: ComparisonOperator) -> &'static str {
    match comparison {
        ComparisonOperator::Equal => "=",
        ComparisonOperator::NotEqual => "!=",
        ComparisonOperator::LessThan => "<",
        ComparisonOperator::LessThanOrEqual => "<=",
        ComparisonOperator::GreaterThan => ">",
        ComparisonOperator::GreaterThanOrEqual => ">=",
        ComparisonOperator::Match => "MATCH",
        ComparisonOperator::MatchAll => "MATCH ALL",
    }
}

/// A `FROM schema:table` row: one table as the schema in force declares it.
/// `properties` maps every declared field to its rule, whichever model holds
/// it; `record`, `relation` and `event` carry the model's own definition, or
/// null.
const SCHEMA_TABLE_FIELDS: BuiltinFields = &[
    ("table", &[RuntimeValueType::String]),
    ("model", &[RuntimeValueType::String]),
    ("mode", &[RuntimeValueType::String]),
    ("open", &[RuntimeValueType::Bool]),
    ("domain", &[RuntimeValueType::String]),
    ("tags", &[RuntimeValueType::List]),
    ("properties", &[RuntimeValueType::Map]),
    ("record", &[RuntimeValueType::Null, RuntimeValueType::Map]),
    ("relation", &[RuntimeValueType::Null, RuntimeValueType::Map]),
    ("event", &[RuntimeValueType::Null, RuntimeValueType::Map]),
    ("statement", &[RuntimeValueType::String]),
    ("schema_revision", &[RuntimeValueType::Unsigned]),
];

/// A stored parameter's value is of any type; `value_text` is the value as
/// a PARAM statement writes it.
const SCHEMA_PARAMETER_FIELDS: BuiltinFields = &[
    ("parameter", &[RuntimeValueType::String]),
    (
        "value",
        &[
            RuntimeValueType::Null,
            RuntimeValueType::Bool,
            RuntimeValueType::Integer,
            RuntimeValueType::Unsigned,
            RuntimeValueType::Decimal,
            RuntimeValueType::String,
            RuntimeValueType::List,
            RuntimeValueType::Map,
        ],
    ),
    ("value_type", &[RuntimeValueType::String]),
    ("value_text", &[RuntimeValueType::String]),
    (
        "description",
        &[RuntimeValueType::Null, RuntimeValueType::String],
    ),
    ("statement", &[RuntimeValueType::String]),
    ("schema_revision", &[RuntimeValueType::Unsigned]),
];

const SCHEMA_DOMAIN_FIELDS: BuiltinFields = &[
    ("domain", &[RuntimeValueType::String]),
    ("title", &[RuntimeValueType::String]),
    (
        "description",
        &[RuntimeValueType::Null, RuntimeValueType::String],
    ),
    (
        "parent",
        &[RuntimeValueType::Null, RuntimeValueType::String],
    ),
    ("statement", &[RuntimeValueType::String]),
    ("schema_revision", &[RuntimeValueType::Unsigned]),
];

const SCHEMA_CATEGORY_FIELDS: BuiltinFields = &[
    ("category", &[RuntimeValueType::String]),
    ("title", &[RuntimeValueType::String]),
    (
        "description",
        &[RuntimeValueType::Null, RuntimeValueType::String],
    ),
    ("targets", &[RuntimeValueType::String]),
    ("cardinality", &[RuntimeValueType::String]),
    ("open", &[RuntimeValueType::Bool]),
    ("tags", &[RuntimeValueType::Map]),
    ("statement", &[RuntimeValueType::String]),
    ("schema_revision", &[RuntimeValueType::Unsigned]),
];

pub(crate) fn fields_for_source(
    source: &Source,
    schema: &RuntimeSchemaRegistry,
) -> Result<FieldCatalog> {
    let (builtins, properties): (BuiltinFields, Vec<(String, Vec<RuntimeValueType>)>) = match source
    {
        Source::Record { kind } => {
            let properties = if let Some(definition) = schema.records.get(kind) {
                definition
                    .properties
                    .iter()
                    .map(|(name, rule)| (name.clone(), property_types(rule)))
                    .collect()
            } else if schema.tables.get(kind).is_some_and(|table| {
                table.model.is_record_like()
                    && table.mode == rrflow_core::RuntimeSchemaMode::Schemaless
            }) {
                Vec::new()
            } else {
                return Err(Error::Binding(format!(
                    "record type {kind} is not registered at this cursor"
                )));
            };
            (
                &[
                    ("id", &[RuntimeValueType::String]),
                    ("kind", &[RuntimeValueType::String]),
                    ("valid_from", &[RuntimeValueType::Unsigned]),
                    (
                        "valid_to",
                        &[RuntimeValueType::Null, RuntimeValueType::Unsigned],
                    ),
                ],
                properties,
            )
        }
        Source::Relation { kind } => {
            let definition = schema.relations.get(kind).ok_or_else(|| {
                Error::Binding(format!(
                    "relation type {kind} is not registered at this cursor"
                ))
            })?;
            (
                &[
                    ("id", &[RuntimeValueType::String]),
                    ("kind", &[RuntimeValueType::String]),
                    ("from_kind", &[RuntimeValueType::String]),
                    ("from_id", &[RuntimeValueType::String]),
                    ("to_kind", &[RuntimeValueType::String]),
                    ("to_id", &[RuntimeValueType::String]),
                    ("valid_from", &[RuntimeValueType::Unsigned]),
                    (
                        "valid_to",
                        &[RuntimeValueType::Null, RuntimeValueType::Unsigned],
                    ),
                ],
                definition
                    .properties
                    .iter()
                    .map(|(name, rule)| (name.clone(), property_types(rule)))
                    .collect(),
            )
        }
        Source::Event { kind } => {
            let definition = schema.events.get(kind).ok_or_else(|| {
                Error::Binding(format!(
                    "event type {kind} is not registered at this cursor"
                ))
            })?;
            (
                &[
                    ("cursor", &[RuntimeValueType::Unsigned]),
                    ("kind", &[RuntimeValueType::String]),
                    (
                        "subject_kind",
                        &[RuntimeValueType::Null, RuntimeValueType::String],
                    ),
                    (
                        "subject_id",
                        &[RuntimeValueType::Null, RuntimeValueType::String],
                    ),
                    ("at", &[RuntimeValueType::Unsigned]),
                    ("actor", &[RuntimeValueType::String]),
                ],
                definition
                    .properties
                    .iter()
                    .map(|(name, rule)| (name.clone(), property_types(rule)))
                    .collect(),
            )
        }
        Source::Series { .. } => (
            &[
                ("id", &[RuntimeValueType::String]),
                ("kind", &[RuntimeValueType::String]),
                ("series_kind", &[RuntimeValueType::String]),
                ("series_id", &[RuntimeValueType::String]),
                ("observed_at", &[RuntimeValueType::Unsigned]),
                (
                    "value",
                    &[
                        RuntimeValueType::Integer,
                        RuntimeValueType::Unsigned,
                        RuntimeValueType::Decimal,
                        RuntimeValueType::Bool,
                        RuntimeValueType::String,
                    ],
                ),
            ],
            Vec::new(),
        ),
        Source::Geo { .. } => (
            &[
                ("id", &[RuntimeValueType::String]),
                ("kind", &[RuntimeValueType::String]),
                ("subject_kind", &[RuntimeValueType::String]),
                ("subject_id", &[RuntimeValueType::String]),
                ("field", &[RuntimeValueType::String]),
                ("valid_from", &[RuntimeValueType::Unsigned]),
                (
                    "valid_to",
                    &[RuntimeValueType::Null, RuntimeValueType::Unsigned],
                ),
                ("geometry_kind", &[RuntimeValueType::String]),
                (
                    "longitude",
                    &[RuntimeValueType::Null, RuntimeValueType::Decimal],
                ),
                (
                    "latitude",
                    &[RuntimeValueType::Null, RuntimeValueType::Decimal],
                ),
                (
                    "southwest_longitude",
                    &[RuntimeValueType::Null, RuntimeValueType::Decimal],
                ),
                (
                    "southwest_latitude",
                    &[RuntimeValueType::Null, RuntimeValueType::Decimal],
                ),
                (
                    "northeast_longitude",
                    &[RuntimeValueType::Null, RuntimeValueType::Decimal],
                ),
                (
                    "northeast_latitude",
                    &[RuntimeValueType::Null, RuntimeValueType::Decimal],
                ),
            ],
            Vec::new(),
        ),
        Source::Vector { kind } => {
            let table = schema
                .tables
                .get(kind)
                .filter(|table| table.model == rrflow_core::RuntimeLogicalModel::Vector)
                .ok_or_else(|| {
                    Error::Binding(format!(
                        "vector type {kind} is not registered at this cursor"
                    ))
                })?;
            (
                &[
                    ("id", &[RuntimeValueType::String]),
                    ("kind", &[RuntimeValueType::String]),
                    ("subject_kind", &[RuntimeValueType::String]),
                    ("subject_id", &[RuntimeValueType::String]),
                    ("collection_id", &[RuntimeValueType::String]),
                    ("vector_name", &[RuntimeValueType::String]),
                    ("field", &[RuntimeValueType::String]),
                    ("dimensions", &[RuntimeValueType::Unsigned]),
                    ("valid_from", &[RuntimeValueType::Unsigned]),
                    (
                        "valid_to",
                        &[RuntimeValueType::Null, RuntimeValueType::Unsigned],
                    ),
                ],
                table
                    .properties
                    .iter()
                    .map(|(name, rule)| (name.clone(), property_types(rule)))
                    .collect(),
            )
        }
        Source::Traversal {
            relation,
            start,
            target,
            edge_filters,
            ..
        } => {
            let definition = schema.relations.get(relation).ok_or_else(|| {
                Error::Binding(format!(
                    "relation type {relation} is not registered at this cursor"
                ))
            })?;
            // A start is any record-like table in the catalogue; a schemaless
            // table is as much a graph node as one with a strict schema.
            let start_kind = start.kind();
            let start_is_record = schema.records.contains_key(start_kind)
                || schema
                    .tables
                    .get(start_kind)
                    .is_some_and(|table| table.model.is_record_like());
            if !start_is_record {
                return Err(Error::Binding(format!(
                    "traversal start type {start_kind} is not registered at this cursor"
                )));
            }
            if !definition.from.contains(start_kind) && !definition.to.contains(start_kind) {
                return Err(Error::Binding(format!(
                    "traversal start type {start_kind} is not an endpoint of relation {relation}"
                )));
            }
            bind_edge_filters(relation, definition, edge_filters)?;
            if let Some(target) = target {
                if !definition.from.contains(&target.kind) && !definition.to.contains(&target.kind)
                {
                    return Err(Error::Binding(format!(
                        "traversal target type {} is not an endpoint of relation {relation}",
                        target.kind
                    )));
                }
            }
            const WALK: &[(&str, &[RuntimeValueType])] = &[
                ("depth", &[RuntimeValueType::Unsigned]),
                ("node_kind", &[RuntimeValueType::String]),
                ("node_id", &[RuntimeValueType::String]),
                ("relation_kind", &[RuntimeValueType::String]),
                ("relation_id", &[RuntimeValueType::String]),
                ("from_kind", &[RuntimeValueType::String]),
                ("from_id", &[RuntimeValueType::String]),
                ("to_kind", &[RuntimeValueType::String]),
                ("to_id", &[RuntimeValueType::String]),
                ("path", &[RuntimeValueType::List]),
            ];
            // A walk from each record carries the record it began at.
            const EACH_WALK: &[(&str, &[RuntimeValueType])] = &[
                ("depth", &[RuntimeValueType::Unsigned]),
                ("node_kind", &[RuntimeValueType::String]),
                ("node_id", &[RuntimeValueType::String]),
                ("relation_kind", &[RuntimeValueType::String]),
                ("relation_id", &[RuntimeValueType::String]),
                ("from_kind", &[RuntimeValueType::String]),
                ("from_id", &[RuntimeValueType::String]),
                ("to_kind", &[RuntimeValueType::String]),
                ("to_id", &[RuntimeValueType::String]),
                ("path", &[RuntimeValueType::List]),
                ("start_kind", &[RuntimeValueType::String]),
                ("start_id", &[RuntimeValueType::String]),
            ];
            (
                match start {
                    WalkStart::One(_) => WALK,
                    WalkStart::Each { .. } => EACH_WALK,
                },
                Vec::new(),
            )
        }
        Source::Pattern { start, steps } => {
            bind_pattern(schema, start.kind(), steps)?;
            const PATTERN: &[(&str, &[RuntimeValueType])] = &[
                ("depth", &[RuntimeValueType::Unsigned]),
                ("node_kind", &[RuntimeValueType::String]),
                ("node_id", &[RuntimeValueType::String]),
                ("path", &[RuntimeValueType::List]),
                ("relations", &[RuntimeValueType::List]),
            ];
            // A pattern from each record carries the record it began at.
            const EACH_PATTERN: &[(&str, &[RuntimeValueType])] = &[
                ("depth", &[RuntimeValueType::Unsigned]),
                ("node_kind", &[RuntimeValueType::String]),
                ("node_id", &[RuntimeValueType::String]),
                ("path", &[RuntimeValueType::List]),
                ("relations", &[RuntimeValueType::List]),
                ("start_kind", &[RuntimeValueType::String]),
                ("start_id", &[RuntimeValueType::String]),
            ];
            (
                match start {
                    WalkStart::One(_) => PATTERN,
                    WalkStart::Each { .. } => EACH_PATTERN,
                },
                Vec::new(),
            )
        }
        Source::Schema { section } => (
            match section {
                SchemaSection::Table => SCHEMA_TABLE_FIELDS,
                SchemaSection::Domain => SCHEMA_DOMAIN_FIELDS,
                SchemaSection::Category => SCHEMA_CATEGORY_FIELDS,
                SchemaSection::Parameter => SCHEMA_PARAMETER_FIELDS,
            },
            Vec::new(),
        ),
        Source::Claim { .. } => (
            &[
                ("subject", &[RuntimeValueType::String]),
                ("predicate", &[RuntimeValueType::String]),
                ("object", &[RuntimeValueType::String]),
                ("valid_from", &[RuntimeValueType::Unsigned]),
                (
                    "valid_to",
                    &[RuntimeValueType::Null, RuntimeValueType::Unsigned],
                ),
                ("tx_time", &[RuntimeValueType::Unsigned]),
                ("actor", &[RuntimeValueType::String]),
            ],
            Vec::new(),
        ),
    };
    // A row carries the built-in value under a built-in name, so that is what
    // the name means even where a property has the same one.
    Ok(properties
        .into_iter()
        .chain(
            builtins
                .iter()
                .map(|(field, accepted)| ((*field).to_owned(), accepted.to_vec())),
        )
        .collect())
}

/// Each EDGE WHERE field is a declared property of the relation and each
/// value one of its type, compared as WHERE compares.
fn bind_edge_filters(
    relation: &rrflow_core::RuntimeType,
    definition: &rrflow_core::RuntimeRelationSchema,
    edge_filters: &[crate::Filter],
) -> Result<()> {
    for filter in edge_filters {
        let Some(property) = definition.properties.get(&filter.field) else {
            return Err(Error::Binding(format!(
                "edge filter field {:?} is not a declared property of relation {relation}",
                filter.field
            )));
        };
        let ValueExpr::Literal(value) = &filter.value else {
            return Err(Error::Binding("EDGE WHERE takes literal values".into()));
        };
        let accepted = [property.value_type, RuntimeValueType::Null];
        // The same rule as WHERE: a whole number takes the property's type.
        // The edge is compared by value when it is walked (`edge_admitted`).
        let value = &literal_for(value.clone(), &accepted);
        ensure_value_type(&filter.field, value, &accepted)?;
        ensure_comparison(&filter.field, filter.comparison, value)?;
        if filter.comparison.is_ordering() && matches!(value, RuntimeValue::Null) {
            return Err(Error::Binding(format!(
                "ordering comparison against null is not supported for {:?}",
                filter.field
            )));
        }
    }
    Ok(())
}

/// A pattern binds when its start is a record-like table and every step can
/// follow the one before: some kind the previous step reaches is a kind its
/// relation leaves from in its direction. A pattern that can never match
/// fails here rather than returning no rows.
fn bind_pattern(
    schema: &rrflow_core::RuntimeSchemaRegistry,
    start_kind: &rrflow_core::RuntimeType,
    steps: &[crate::PatternStep],
) -> Result<()> {
    let start_is_record = schema.records.contains_key(start_kind)
        || schema
            .tables
            .get(start_kind)
            .is_some_and(|table| table.model.is_record_like());
    if !start_is_record {
        return Err(Error::Binding(format!(
            "pattern start type {start_kind} is not registered at this cursor"
        )));
    }
    let mut reached = std::collections::BTreeSet::from([start_kind.clone()]);
    for (index, step) in steps.iter().enumerate() {
        let relation = &step.relation;
        let definition = schema.relations.get(relation).ok_or_else(|| {
            Error::Binding(format!(
                "relation type {relation} is not registered at this cursor"
            ))
        })?;
        bind_edge_filters(relation, definition, &step.edge_filters)?;
        let (leaves, arrives) = match step.direction {
            crate::TraversalDirection::Outgoing => (definition.from.clone(), definition.to.clone()),
            crate::TraversalDirection::Incoming => (definition.to.clone(), definition.from.clone()),
            crate::TraversalDirection::Both => {
                let both = definition
                    .from
                    .union(&definition.to)
                    .cloned()
                    .collect::<std::collections::BTreeSet<_>>();
                (both.clone(), both)
            }
        };
        if reached.is_disjoint(&leaves) {
            return Err(Error::Binding(format!(
                "pattern step {} cannot follow from {}: relation {relation} does not leave any of them in that direction",
                index + 1,
                reached
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            )));
        }
        reached = arrives;
    }
    Ok(())
}

/// The values a property holds: an optional property is absent, so null, in
/// the rows that do not set it, written as the built-in nullable fields are.
fn property_types(rule: &rrflow_core::RuntimePropertySchema) -> Vec<RuntimeValueType> {
    if rule.required || rule.value_type == RuntimeValueType::Null {
        vec![rule.value_type]
    } else {
        vec![RuntimeValueType::Null, rule.value_type]
    }
}

pub(crate) fn field_types_for_bound_source(
    source: &Source,
    catalog: &Catalog,
    field: &str,
) -> Result<Vec<RuntimeValueType>> {
    let schema = catalog
        .schema_at(catalog.read.commit_cursor)
        .ok_or_else(|| Error::Binding("no schema is visible at the catalogue head".into()))?;
    fields_for_source(source, schema)?
        .remove(field)
        .ok_or_else(|| Error::Binding(format!("field {field:?} is not present in the source")))
}
