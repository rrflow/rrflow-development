//! Schema statements to a catalogue, and a catalogue back to its statements.

use super::*;
use rrflow_core::{
    RuntimeCategorySchema, RuntimeDomainSchema, RuntimeEventSchema, RuntimePropertySchema,
    RuntimeRecordSchema, RuntimeRelationSchema, RuntimeSchemaMode, RuntimeSchemaRegistry,
    RuntimeTableSchema, RuntimeTagRef, RuntimeTagSchema,
};
use std::collections::BTreeMap;

type CoreResult<T> = rrflow_core::Result<T>;

fn invalid<T>(reason: impl Into<String>) -> CoreResult<T> {
    Err(rrflow_core::Error::InvalidRuntime {
        reason: reason.into(),
    })
}

/// The one schema revision `statements` make from `current`: the next
/// revision number, every statement applied in order, checked as a whole.
/// The commit then checks it against the data it constrains.
pub fn schema_revision(
    statements: &[SchemaStatement],
    current: Option<&RuntimeSchemaRegistry>,
) -> CoreResult<RuntimeSchemaRegistry> {
    let migration = statements
        .iter()
        .map(SchemaStatement::canonical)
        .collect::<Vec<_>>()
        .join("; ");
    let mut registry = match current {
        Some(current) => current.clone(),
        None => RuntimeSchemaRegistry::empty(0, ""),
    };
    registry.revision += 1;
    registry.migration = migration;
    for statement in statements {
        apply(&mut registry, statement)?;
    }
    registry.validate()?;
    check_references(&registry)?;
    Ok(registry)
}

/// A whole catalogue written in rrflowQL: every statement applied to an empty
/// catalogue, given its revision number and migration note, checked whole.
pub fn parse_schema(
    text: &str,
    revision: u64,
    migration: &str,
) -> CoreResult<RuntimeSchemaRegistry> {
    if text.len() > MAX_SCHEMA_TEXT_BYTES {
        return invalid(format!(
            "schema text is {} bytes; the limit is {MAX_SCHEMA_TEXT_BYTES}",
            text.len()
        ));
    }
    let mut registry = RuntimeSchemaRegistry::empty(revision, migration);
    let mut pieces = split_statements(text);
    if pieces.last().is_some_and(|(_, piece)| piece.is_empty()) {
        pieces.pop();
    }
    for (offset, piece) in pieces {
        let parse_error = |message: String| rrflow_core::Error::InvalidRuntime {
            reason: ParseError::new(offset, message).to_string(),
        };
        if piece.is_empty() {
            return Err(parse_error("empty schema statement".into()));
        }
        if !is_schema_statement(piece) {
            return Err(parse_error("expected a schema statement".into()));
        }
        let statement = parse_schema_statement(piece, offset).map_err(|error| {
            rrflow_core::Error::InvalidRuntime {
                reason: error.to_string(),
            }
        })?;
        apply(&mut registry, &statement)?;
    }
    registry.validate()?;
    check_references(&registry)?;
    Ok(registry)
}

/// Every table an edge or event names exists in the same catalogue, so no
/// write can be admitted against an endpoint nothing can hold.
fn check_references(registry: &RuntimeSchemaRegistry) -> CoreResult<()> {
    let named = registry
        .relations
        .iter()
        .flat_map(|(kind, edge)| edge.from.iter().chain(&edge.to).map(move |end| (kind, end)))
        .chain(registry.events.iter().flat_map(|(kind, event)| {
            event
                .subject_types
                .iter()
                .map(move |subject| (kind, subject))
        }));
    for (kind, target) in named {
        if !registry.tables.contains_key(target) {
            return invalid(format!("table {kind} names {target}, which is not a table"));
        }
    }
    Ok(())
}

/// The catalogue as rrflowQL: one statement per line, in canonical order.
/// `parse_schema` of this text with the same revision and migration returns
/// an equal catalogue.
pub fn schema_text(registry: &RuntimeSchemaRegistry) -> String {
    statements(registry)
        .iter()
        .map(|statement| format!("{};\n", statement.canonical()))
        .collect()
}

/// Each table's, domain's and category's own rrflowQL text, keyed by name:
/// what `FROM schema:<section>` returns as `statement`. A category's text is
/// its CATEGORY statement followed by its TAG statements.
#[derive(Debug, Default)]
pub(crate) struct DescribedStatements {
    pub(crate) tables: BTreeMap<RuntimeType, String>,
    pub(crate) domains: BTreeMap<RuntimeType, String>,
    pub(crate) categories: BTreeMap<RuntimeType, String>,
    pub(crate) parameters: BTreeMap<String, String>,
}

pub(crate) fn described_statements(registry: &RuntimeSchemaRegistry) -> DescribedStatements {
    let mut described = DescribedStatements::default();
    for statement in statements(registry) {
        if let SchemaStatement::Parameter(parameter) = &statement {
            described.parameters.insert(
                parameter.name.clone(),
                format!("{};\n", statement.canonical()),
            );
            continue;
        }
        let (section, name) = match &statement {
            SchemaStatement::Table(table) => (&mut described.tables, &table.kind),
            SchemaStatement::Domain(domain) => (&mut described.domains, &domain.id),
            SchemaStatement::Category(category) => (&mut described.categories, &category.id),
            SchemaStatement::Tag(tag) => (&mut described.categories, &tag.category),
            _ => continue,
        };
        let text = section.entry(name.clone()).or_default();
        text.push_str(&statement.canonical());
        text.push_str(";\n");
    }
    described
}

fn statements(registry: &RuntimeSchemaRegistry) -> Vec<SchemaStatement> {
    let organisation = &registry.organisation;
    let mut statements = Vec::new();
    for (id, domain) in &organisation.domains {
        statements.push(SchemaStatement::Domain(DomainDefinition {
            id: id.clone(),
            title: domain.title.clone(),
            description: domain.description.clone(),
            parent: domain.parent.clone(),
        }));
    }
    for (id, category) in &organisation.categories {
        statements.push(SchemaStatement::Category(CategoryDefinition {
            id: id.clone(),
            title: category.title.clone(),
            description: category.description.clone(),
            targets: category.targets,
            cardinality: category.cardinality,
            open: category.open,
        }));
        for (tag, schema) in &category.tags {
            statements.push(SchemaStatement::Tag(TagDefinition {
                category: id.clone(),
                tag: tag.clone(),
                title: schema.title.clone(),
                description: schema.description.clone(),
            }));
        }
    }
    for (kind, table) in &registry.tables {
        statements.push(SchemaStatement::Table(definition(registry, kind, table)));
    }
    for (kind, domain) in &organisation.kind_domains {
        statements.push(SchemaStatement::Place(Placement::KindDomain {
            kind: kind.clone(),
            domain: domain.clone(),
        }));
    }
    for (collection, domain) in &organisation.collection_domains {
        statements.push(SchemaStatement::Place(Placement::CollectionDomain {
            collection: collection.clone(),
            domain: domain.clone(),
        }));
    }
    for (kind, tags) in &organisation.kind_tags {
        for tag in tags {
            statements.push(SchemaStatement::Place(Placement::KindTag {
                kind: kind.clone(),
                category: tag.category.clone(),
                tag: tag.tag.clone(),
            }));
        }
    }
    for (name, parameter) in &registry.parameters {
        statements.push(SchemaStatement::Parameter(ParameterDefinition {
            name: name.clone(),
            value: parameter.value.clone(),
            description: parameter.description.clone(),
        }));
    }
    statements
}

fn definition(
    registry: &RuntimeSchemaRegistry,
    kind: &RuntimeType,
    table: &RuntimeTableSchema,
) -> TableDefinition {
    let mut definition = TableDefinition {
        kind: kind.clone(),
        model: table.model,
        schemaless: table.mode == RuntimeSchemaMode::Schemaless,
        fields: Vec::new(),
        open: false,
        edge: None,
        subject: None,
    };
    if definition.schemaless {
        return definition;
    }
    if let Some(record) = registry.records.get(kind) {
        definition.fields = fields(&record.properties, &record.unique_properties);
        definition.open = record.allow_additional_properties;
    } else if let Some(relation) = registry.relations.get(kind) {
        definition.fields = fields(&relation.properties, &BTreeSet::new());
        definition.open = relation.allow_additional_properties;
        definition.edge = Some(EdgeDefinition {
            from: relation.from.clone(),
            to: relation.to.clone(),
            unique_pair: relation.unique_pair,
            max_outgoing: relation.max_outgoing,
            max_incoming: relation.max_incoming,
            on_delete_from: relation.on_delete_from,
            on_delete_to: relation.on_delete_to,
        });
    } else if let Some(event) = registry.events.get(kind) {
        definition.fields = fields(&event.properties, &BTreeSet::new());
        definition.open = event.allow_additional_properties;
        if event.subject_required || !event.subject_types.is_empty() {
            definition.subject = Some(SubjectDefinition {
                required: event.subject_required,
                kinds: event.subject_types.clone(),
            });
        }
    } else {
        definition.fields = fields(&table.properties, &BTreeSet::new());
        definition.open = table.allow_additional_properties;
    }
    definition
}

fn fields(
    properties: &BTreeMap<String, RuntimePropertySchema>,
    unique: &BTreeSet<String>,
) -> Vec<FieldDefinition> {
    properties
        .iter()
        .map(|(name, property)| FieldDefinition {
            name: name.clone(),
            value_type: property.value_type,
            required: property.required,
            unique: unique.contains(name),
            checks: property.checks.clone(),
        })
        .collect()
}

fn properties(fields: &[FieldDefinition]) -> BTreeMap<String, RuntimePropertySchema> {
    fields
        .iter()
        .map(|field| {
            (
                field.name.clone(),
                RuntimePropertySchema {
                    value_type: field.value_type,
                    required: field.required,
                    checks: field.checks.clone(),
                },
            )
        })
        .collect()
}

fn apply(registry: &mut RuntimeSchemaRegistry, statement: &SchemaStatement) -> CoreResult<()> {
    match statement {
        SchemaStatement::Parameter(parameter) => {
            registry.parameters.insert(
                parameter.name.clone(),
                rrflow_core::RuntimeParameter {
                    value: parameter.value.clone(),
                    description: parameter.description.clone(),
                },
            );
        }
        SchemaStatement::DropParameter { name } => {
            if registry.parameters.remove(name).is_none() {
                return invalid(format!("DROP PARAM {name}: no such parameter"));
            }
        }
        SchemaStatement::Drop { kind } => {
            if registry.tables.remove(kind).is_none() {
                return invalid(format!("DROP TABLE {kind}: no such table"));
            }
            registry.records.remove(kind);
            registry.relations.remove(kind);
            registry.events.remove(kind);
            registry.organisation.kind_domains.remove(kind);
            registry.organisation.kind_tags.remove(kind);
        }
        SchemaStatement::Table(table) => define(registry, table)?,
        SchemaStatement::Domain(domain) => {
            registry.organisation.domains.insert(
                domain.id.clone(),
                RuntimeDomainSchema {
                    title: domain.title.clone(),
                    description: domain.description.clone(),
                    parent: domain.parent.clone(),
                },
            );
        }
        SchemaStatement::Category(category) => {
            let tags = registry
                .organisation
                .categories
                .get(&category.id)
                .map(|existing| existing.tags.clone())
                .unwrap_or_default();
            registry.organisation.categories.insert(
                category.id.clone(),
                RuntimeCategorySchema {
                    title: category.title.clone(),
                    description: category.description.clone(),
                    targets: category.targets,
                    cardinality: category.cardinality,
                    open: category.open,
                    tags,
                },
            );
        }
        SchemaStatement::Tag(tag) => {
            let Some(category) = registry.organisation.categories.get_mut(&tag.category) else {
                return invalid(format!(
                    "TAG {} {}: no such category",
                    tag.category, tag.tag
                ));
            };
            category.tags.insert(
                tag.tag.clone(),
                RuntimeTagSchema {
                    title: tag.title.clone(),
                    description: tag.description.clone(),
                },
            );
        }
        SchemaStatement::Place(Placement::KindDomain { kind, domain }) => {
            registry
                .organisation
                .kind_domains
                .insert(kind.clone(), domain.clone());
        }
        SchemaStatement::Place(Placement::CollectionDomain { collection, domain }) => {
            registry
                .organisation
                .collection_domains
                .insert(collection.clone(), domain.clone());
        }
        SchemaStatement::Place(Placement::KindTag {
            kind,
            category,
            tag,
        }) => {
            registry
                .organisation
                .kind_tags
                .entry(kind.clone())
                .or_default()
                .insert(RuntimeTagRef {
                    category: category.clone(),
                    tag: tag.clone(),
                });
        }
    }
    Ok(())
}

fn define(registry: &mut RuntimeSchemaRegistry, table: &TableDefinition) -> CoreResult<()> {
    let kind = table.kind.clone();
    if table.schemaless {
        define_plain(registry, kind, RuntimeTableSchema::schemaless(table.model))?;
        return Ok(());
    }
    if let Some(edge) = &table.edge {
        registry.define_relation_table(
            kind,
            RuntimeRelationSchema {
                from: edge.from.clone(),
                to: edge.to.clone(),
                properties: properties(&table.fields),
                allow_additional_properties: table.open,
                unique_pair: edge.unique_pair,
                max_outgoing: edge.max_outgoing,
                max_incoming: edge.max_incoming,
                on_delete_from: edge.on_delete_from,
                on_delete_to: edge.on_delete_to,
            },
        )?;
    } else if table.model.is_record_like() {
        registry.define_record_table(
            kind,
            table.model,
            RuntimeRecordSchema {
                properties: properties(&table.fields),
                allow_additional_properties: table.open,
                unique_properties: table
                    .fields
                    .iter()
                    .filter(|field| field.unique)
                    .map(|field| field.name.clone())
                    .collect(),
            },
        )?;
    } else if table.model.is_event_like() {
        let subject = table.subject.clone().unwrap_or(SubjectDefinition {
            required: false,
            kinds: BTreeSet::new(),
        });
        registry.define_event_table(
            kind,
            table.model,
            RuntimeEventSchema {
                subject_required: subject.required,
                subject_types: subject.kinds,
                properties: properties(&table.fields),
                allow_additional_properties: table.open,
            },
        )?;
    } else {
        define_plain(
            registry,
            kind,
            RuntimeTableSchema {
                model: table.model,
                mode: RuntimeSchemaMode::Strict,
                properties: properties(&table.fields),
                allow_additional_properties: table.open,
            },
        )?;
    }
    Ok(())
}

/// Defines a table with no specialized schema: a schemaless table of any
/// model, or a strict vector, time-series, geo, object or claim table whose
/// property contract lives on the table. A table keeps its mutation family;
/// a schemaless definition drops the table's specialized schema.
fn define_plain(
    registry: &mut RuntimeSchemaRegistry,
    kind: RuntimeType,
    table: RuntimeTableSchema,
) -> CoreResult<()> {
    if let Some(current) = registry.tables.get(&kind) {
        if current.model.family() != table.model.family() {
            return invalid(format!(
                "table type {kind} already belongs to a different mutation family"
            ));
        }
    }
    registry.records.remove(&kind);
    registry.relations.remove(&kind);
    registry.events.remove(&kind);
    registry.tables.insert(kind, table);
    Ok(())
}
