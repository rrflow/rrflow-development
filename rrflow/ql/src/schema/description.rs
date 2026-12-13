//! Render a catalogue and its queryable sections in canonical statement order.
use crate::syntax::{
    CategoryDefinition, DomainDefinition, EdgeDefinition, FieldDefinition, ParameterDefinition,
    Placement, SchemaStatement, SubjectDefinition, TableDefinition, TagDefinition,
};
use rrflow_core::{
    RuntimePropertySchema, RuntimeSchemaMode, RuntimeSchemaRegistry, RuntimeTableSchema,
    RuntimeType,
};
use std::collections::{BTreeMap, BTreeSet};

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
#[cfg(feature = "execution")]
#[derive(Debug, Default)]
pub(crate) struct DescribedStatements {
    pub(crate) tables: BTreeMap<RuntimeType, String>,
    pub(crate) domains: BTreeMap<RuntimeType, String>,
    pub(crate) categories: BTreeMap<RuntimeType, String>,
    pub(crate) parameters: BTreeMap<String, String>,
}

#[cfg(feature = "execution")]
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
