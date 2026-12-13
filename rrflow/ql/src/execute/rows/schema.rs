//! Rows that describe the schema in force: `FROM schema:table`, `schema:domain`,
//! `schema:category` and `schema:parameter`, rrflowQL's own form of describing a catalogue.
//! `properties` is every field the table declares, whichever model's
//! definition holds it; `record`, `relation` and `event` are those
//! definitions whole.

use super::*;
use crate::schema::described_statements;
use crate::SchemaSection;

/// One row per table, domain or category of the newest schema in `scope`
/// written at or before `known_at_cursor`. A schema has no valid time, so
/// the rows do not depend on `AT VALID`; with no schema there are no rows.
pub(super) fn schema_rows(
    changes: &[RuntimeChange],
    scope: &rrflow_core::ScopeId,
    section: SchemaSection,
    known_at_cursor: u64,
) -> Result<Vec<QueryRow>> {
    let registry = changes
        .iter()
        .filter(|change| change.cursor <= known_at_cursor && &change.scope == scope)
        .filter_map(|change| match &change.mutation {
            RuntimeMutation::Schema { registry } => Some((change.cursor, registry)),
            _ => None,
        })
        .max_by_key(|(cursor, _)| *cursor)
        .map(|(_, registry)| registry);
    let Some(registry) = registry else {
        return Ok(Vec::new());
    };
    let statements = described_statements(registry);
    let revision = RuntimeValue::Unsigned(registry.revision);
    let organisation = &registry.organisation;
    let row = |name: &str, mut values: BTreeMap<String, RuntimeValue>, text: Option<&String>| {
        values.insert(section.as_str().into(), string(name.to_owned()));
        values.insert(
            "statement".into(),
            string(text.cloned().unwrap_or_default()),
        );
        values.insert("schema_revision".into(), revision.clone());
        QueryRow {
            identity: result_identity::encode(
                ResultIdentityFamily::Schema,
                &[section.as_str(), name],
            ),
            values,
        }
    };
    Ok(match section {
        SchemaSection::Table => registry
            .tables
            .iter()
            .map(|(kind, table)| {
                let tags = organisation
                    .kind_tags
                    .get(kind)
                    .into_iter()
                    .flatten()
                    .map(|tag| {
                        RuntimeValue::Map(BTreeMap::from([
                            ("category".into(), string(tag.category.to_string())),
                            ("tag".into(), string(tag.tag.to_string())),
                        ]))
                    })
                    .collect();
                let values = BTreeMap::from([
                    ("model".into(), described(&table.model)?),
                    ("mode".into(), described(&table.mode)?),
                    (
                        "open".into(),
                        RuntimeValue::Bool(table.allow_additional_properties),
                    ),
                    (
                        "domain".into(),
                        string(organisation.domain_of_kind(kind).to_owned()),
                    ),
                    ("tags".into(), RuntimeValue::List(tags)),
                    (
                        "properties".into(),
                        described(&declared_fields(registry, kind))?,
                    ),
                    ("record".into(), described(&registry.records.get(kind))?),
                    ("relation".into(), described(&registry.relations.get(kind))?),
                    ("event".into(), described(&registry.events.get(kind))?),
                ]);
                Ok(row(kind.as_str(), values, statements.tables.get(kind)))
            })
            .collect::<Result<_>>()?,
        SchemaSection::Domain => organisation
            .domains
            .iter()
            .map(|(id, domain)| {
                let values = BTreeMap::from([
                    ("title".into(), string(domain.title.clone())),
                    ("description".into(), optional_text(&domain.description)),
                    (
                        "parent".into(),
                        domain
                            .parent
                            .as_ref()
                            .map_or(RuntimeValue::Null, |parent| string(parent.to_string())),
                    ),
                ]);
                row(id.as_str(), values, statements.domains.get(id))
            })
            .collect(),
        SchemaSection::Category => organisation
            .categories
            .iter()
            .map(|(id, category)| {
                let values = BTreeMap::from([
                    ("title".into(), string(category.title.clone())),
                    ("description".into(), optional_text(&category.description)),
                    ("targets".into(), described(&category.targets)?),
                    ("cardinality".into(), described(&category.cardinality)?),
                    ("open".into(), RuntimeValue::Bool(category.open)),
                    ("tags".into(), described(&category.tags)?),
                ]);
                Ok(row(id.as_str(), values, statements.categories.get(id)))
            })
            .collect::<Result<_>>()?,
        SchemaSection::Parameter => registry
            .parameters
            .iter()
            .map(|(name, parameter)| {
                let values = BTreeMap::from([
                    ("value".into(), parameter.value.clone()),
                    (
                        "value_type".into(),
                        string(crate::syntax::value_type_name(&parameter.value).to_owned()),
                    ),
                    (
                        "value_text".into(),
                        string(crate::syntax::value_text(&parameter.value)),
                    ),
                    ("description".into(), optional_text(&parameter.description)),
                ]);
                row(name, values, statements.parameters.get(name))
            })
            .collect(),
    })
}

/// Every field the schema declares for `kind`, whichever model's definition
/// holds it.
fn declared_fields<'a>(
    registry: &'a rrflow_core::RuntimeSchemaRegistry,
    kind: &rrflow_core::RuntimeType,
) -> BTreeMap<&'a String, &'a rrflow_core::RuntimePropertySchema> {
    let table = registry.tables.get(kind).map(|table| &table.properties);
    let record = registry.records.get(kind).map(|record| &record.properties);
    let relation = registry
        .relations
        .get(kind)
        .map(|relation| &relation.properties);
    let event = registry.events.get(kind).map(|event| &event.properties);
    [table, record, relation, event]
        .into_iter()
        .flatten()
        .flatten()
        .collect()
}

fn optional_text(text: &str) -> RuntimeValue {
    if text.is_empty() {
        RuntimeValue::Null
    } else {
        string(text.to_owned())
    }
}

/// A schema part as a row value, in the shape its serialized form has: an
/// object becomes a map, an array a list, an integer stays an integer.
fn described(value: &impl Serialize) -> Result<RuntimeValue> {
    fn convert(value: serde_json::Value) -> RuntimeValue {
        match value {
            serde_json::Value::Null => RuntimeValue::Null,
            serde_json::Value::Bool(value) => RuntimeValue::Bool(value),
            serde_json::Value::Number(number) => number
                .as_u64()
                .map(RuntimeValue::Unsigned)
                .or_else(|| number.as_i64().map(RuntimeValue::Integer))
                .unwrap_or_else(|| RuntimeValue::Decimal(number.to_string())),
            serde_json::Value::String(value) => RuntimeValue::String(value),
            serde_json::Value::Array(values) => {
                RuntimeValue::List(values.into_iter().map(convert).collect())
            }
            serde_json::Value::Object(values) => RuntimeValue::Map(
                values
                    .into_iter()
                    .map(|(name, value)| (name, convert(value)))
                    .collect(),
            ),
        }
    }
    Ok(convert(serde_json::to_value(value)?))
}
