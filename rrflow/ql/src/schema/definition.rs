//! Apply one definition to a candidate catalogue.
use super::{invalid, CoreResult};
use crate::syntax::{
    FieldDefinition, Placement, SchemaStatement, SubjectDefinition, TableDefinition,
};
use rrflow_core::{
    RuntimeCategorySchema, RuntimeDomainSchema, RuntimeEventSchema, RuntimePropertySchema,
    RuntimeRecordSchema, RuntimeRelationSchema, RuntimeSchemaMode, RuntimeSchemaRegistry,
    RuntimeTableSchema, RuntimeTagRef, RuntimeTagSchema, RuntimeType,
};
use std::collections::{BTreeMap, BTreeSet};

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

pub(super) fn apply(
    registry: &mut RuntimeSchemaRegistry,
    statement: &SchemaStatement,
) -> CoreResult<()> {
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
