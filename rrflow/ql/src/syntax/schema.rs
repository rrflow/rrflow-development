//! Schema statements: the one language a catalogue is written, stored and sent
//! in. A transaction program carries some of them; the whole catalogue is the
//! full list, printed in one canonical order.
//!
//! ```text
//! TABLE prompt document (text string REQUIRED UNIQUE, score decimal)
//! TABLE caused graph_relation FROM prompt TO prompt|answer (weight decimal) UNIQUE PAIR MAX OUT 1 ON DELETE FROM CASCADE
//! TABLE login event SUBJECT REQUIRED OF user (at unsigned REQUIRED)
//! TABLE embedding vector (model string REQUIRED) OPEN
//! TABLE scratch document SCHEMALESS
//! DROP TABLE draft
//! DOMAIN billing TITLE "Billing" DESCRIPTION "Invoices and payments" PARENT default
//! CATEGORY stage TITLE "Stage" TARGETS kinds_and_records CARDINALITY single OPEN
//! TAG stage draft TITLE "Draft"
//! KIND invoice IN DOMAIN billing
//! COLLECTION invoice-text IN DOMAIN billing
//! KIND invoice TAG stage draft
//! PARAM tax_rate VALUE 0.2 DESCRIPTION "VAT, as a fraction"
//! DROP PARAM tax_rate
//! ```

use super::*;
use rrflow_core::{
    RuntimeCategoryTargets, RuntimeLogicalModel, RuntimeReferentialAction, RuntimeTagCardinality,
    RuntimeValueType,
};
use std::collections::BTreeSet;

mod checks;
mod parameter;
mod parse;

pub(super) use parameter::value;
pub(crate) use parameter::{value_text, value_type_name};
pub use parameter::{ParameterDefinition, MAX_PARAMETER_VALUE_BYTES, MAX_PARAMETER_VALUE_DEPTH};
pub(crate) use parse::{is_schema_statement, parse_schema_statement, split_statements};

#[cfg(test)]
mod tests;

/// The longest catalogue text one schema write may carry.
pub const MAX_SCHEMA_TEXT_BYTES: usize = 1024 * 1024;

const MODELS: [(&str, RuntimeLogicalModel); 15] = [
    ("document", RuntimeLogicalModel::Document),
    ("relational", RuntimeLogicalModel::Relational),
    ("graph_node", RuntimeLogicalModel::GraphNode),
    ("graph_relation", RuntimeLogicalModel::GraphRelation),
    ("key_value", RuntimeLogicalModel::KeyValue),
    ("vector", RuntimeLogicalModel::Vector),
    ("event", RuntimeLogicalModel::Event),
    ("time_series", RuntimeLogicalModel::TimeSeries),
    ("geo", RuntimeLogicalModel::Geo),
    ("object", RuntimeLogicalModel::Object),
    ("reasoning_claim", RuntimeLogicalModel::ReasoningClaim),
    ("reasoning_record", RuntimeLogicalModel::ReasoningRecord),
    ("reasoning_event", RuntimeLogicalModel::ReasoningEvent),
    ("lifecycle_record", RuntimeLogicalModel::LifecycleRecord),
    ("lifecycle_event", RuntimeLogicalModel::LifecycleEvent),
];
const VALUE_TYPES: [(&str, RuntimeValueType); 9] = [
    ("null", RuntimeValueType::Null),
    ("bool", RuntimeValueType::Bool),
    ("integer", RuntimeValueType::Integer),
    ("unsigned", RuntimeValueType::Unsigned),
    ("decimal", RuntimeValueType::Decimal),
    ("string", RuntimeValueType::String),
    ("digest", RuntimeValueType::Digest),
    ("list", RuntimeValueType::List),
    ("map", RuntimeValueType::Map),
];
const ACTIONS: [(&str, RuntimeReferentialAction); 2] = [
    ("REJECT", RuntimeReferentialAction::Reject),
    ("CASCADE", RuntimeReferentialAction::Cascade),
];
const TARGETS: [(&str, RuntimeCategoryTargets); 3] = [
    ("kinds", RuntimeCategoryTargets::Kinds),
    ("records", RuntimeCategoryTargets::Records),
    ("kinds_and_records", RuntimeCategoryTargets::KindsAndRecords),
];
const CARDINALITIES: [(&str, RuntimeTagCardinality); 2] = [
    ("single", RuntimeTagCardinality::Single),
    ("multiple", RuntimeTagCardinality::Multiple),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "statement", rename_all = "snake_case")]
pub enum SchemaStatement {
    /// Defines or replaces one table.
    Table(TableDefinition),
    /// Removes one table and its domain and tag memberships. The commit
    /// refuses it while the table has live rows.
    Drop { kind: RuntimeType },
    /// Defines or replaces one domain of the engram organisation.
    Domain(DomainDefinition),
    /// Defines or replaces one tag category; its tags are kept.
    Category(CategoryDefinition),
    /// Defines or replaces one tag of a category.
    Tag(TagDefinition),
    /// Places a kind or a collection in a domain, or tags a kind.
    Place(Placement),
    /// Defines or replaces one stored parameter.
    Parameter(ParameterDefinition),
    /// Removes one stored parameter.
    DropParameter { name: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableDefinition {
    pub kind: RuntimeType,
    pub model: RuntimeLogicalModel,
    /// No contract: any properties, checked only for the model's shape.
    #[serde(default)]
    pub schemaless: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldDefinition>,
    /// Admit fields the table does not declare.
    #[serde(default)]
    pub open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<EdgeDefinition>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subject: Option<SubjectDefinition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDefinition {
    pub name: String,
    pub value_type: RuntimeValueType,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub unique: bool,
    /// `ASSERT` value checks, enforced at commit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub checks: Vec<rrflow_core::RuntimeValueCheck>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EdgeDefinition {
    pub from: BTreeSet<RuntimeType>,
    pub to: BTreeSet<RuntimeType>,
    #[serde(default)]
    pub unique_pair: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_outgoing: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_incoming: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_delete_from: Option<RuntimeReferentialAction>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_delete_to: Option<RuntimeReferentialAction>,
}

/// What an event table says about the record an event is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubjectDefinition {
    pub required: bool,
    /// Empty admits a subject of any kind.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub kinds: BTreeSet<RuntimeType>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DomainDefinition {
    pub id: RuntimeType,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent: Option<RuntimeType>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryDefinition {
    pub id: RuntimeType,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    pub targets: RuntimeCategoryTargets,
    pub cardinality: RuntimeTagCardinality,
    #[serde(default)]
    pub open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagDefinition {
    pub category: RuntimeType,
    pub tag: RuntimeType,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "placement", rename_all = "snake_case")]
pub enum Placement {
    KindDomain {
        kind: RuntimeType,
        domain: RuntimeType,
    },
    CollectionDomain {
        collection: RuntimeType,
        domain: RuntimeType,
    },
    KindTag {
        kind: RuntimeType,
        category: RuntimeType,
        tag: RuntimeType,
    },
}

impl SchemaStatement {
    /// The statement's one canonical spelling.
    pub fn canonical(&self) -> String {
        match self {
            Self::Drop { kind } => format!("DROP TABLE {kind}"),
            Self::Parameter(parameter) => parameter.canonical(),
            Self::DropParameter { name } => format!("DROP PARAM {name}"),
            Self::Table(table) => table.canonical(),
            Self::Domain(domain) => {
                let mut text = format!("DOMAIN {} TITLE {}", domain.id, quote(&domain.title));
                described(&mut text, &domain.description);
                if let Some(parent) = &domain.parent {
                    text.push_str(&format!(" PARENT {parent}"));
                }
                text
            }
            Self::Category(category) => {
                let mut text = format!("CATEGORY {} TITLE {}", category.id, quote(&category.title));
                described(&mut text, &category.description);
                text.push_str(&format!(
                    " TARGETS {} CARDINALITY {}",
                    word_of(&TARGETS, category.targets),
                    word_of(&CARDINALITIES, category.cardinality)
                ));
                if category.open {
                    text.push_str(" OPEN");
                }
                text
            }
            Self::Tag(tag) => {
                let mut text = format!(
                    "TAG {} {} TITLE {}",
                    tag.category,
                    tag.tag,
                    quote(&tag.title)
                );
                described(&mut text, &tag.description);
                text
            }
            Self::Place(Placement::KindDomain { kind, domain }) => {
                format!("KIND {kind} IN DOMAIN {domain}")
            }
            Self::Place(Placement::CollectionDomain { collection, domain }) => {
                format!("COLLECTION {collection} IN DOMAIN {domain}")
            }
            Self::Place(Placement::KindTag {
                kind,
                category,
                tag,
            }) => format!("KIND {kind} TAG {category} {tag}"),
        }
    }
}

impl TableDefinition {
    fn canonical(&self) -> String {
        let mut text = format!("TABLE {} {}", self.kind, word_of(&MODELS, self.model));
        if self.schemaless {
            text.push_str(" SCHEMALESS");
            return text;
        }
        if let Some(edge) = &self.edge {
            text.push_str(&format!(
                " FROM {} TO {}",
                kinds(&edge.from),
                kinds(&edge.to)
            ));
        }
        if let Some(subject) = &self.subject {
            text.push_str(if subject.required {
                " SUBJECT REQUIRED"
            } else {
                " SUBJECT OPTIONAL"
            });
            if !subject.kinds.is_empty() {
                text.push_str(&format!(" OF {}", kinds(&subject.kinds)));
            }
        }
        if !self.fields.is_empty() {
            let fields = self
                .fields
                .iter()
                .map(|field| {
                    let mut text = format!(
                        "{} {}",
                        field_name(&field.name),
                        word_of(&VALUE_TYPES, field.value_type)
                    );
                    if field.required {
                        text.push_str(" REQUIRED");
                    }
                    if field.unique {
                        text.push_str(" UNIQUE");
                    }
                    if !field.checks.is_empty() {
                        text.push_str(&checks::checks_text(&field.name, &field.checks));
                    }
                    text
                })
                .collect::<Vec<_>>();
            text.push_str(&format!(" ({})", fields.join(", ")));
        }
        if let Some(edge) = &self.edge {
            if edge.unique_pair {
                text.push_str(" UNIQUE PAIR");
            }
            if let Some(limit) = edge.max_outgoing {
                text.push_str(&format!(" MAX OUT {limit}"));
            }
            if let Some(limit) = edge.max_incoming {
                text.push_str(&format!(" MAX IN {limit}"));
            }
            if let Some(action) = edge.on_delete_from {
                text.push_str(&format!(" ON DELETE FROM {}", word_of(&ACTIONS, action)));
            }
            if let Some(action) = edge.on_delete_to {
                text.push_str(&format!(" ON DELETE TO {}", word_of(&ACTIONS, action)));
            }
        }
        if self.open {
            text.push_str(" OPEN");
        }
        text
    }
}

/// A table model's word, as `TABLE` writes it.
pub(crate) fn model_word(model: RuntimeLogicalModel) -> &'static str {
    word_of(&MODELS, model)
}

/// A field type's word, as `TABLE` writes it.
pub(crate) fn value_type_word(value_type: RuntimeValueType) -> &'static str {
    word_of(&VALUE_TYPES, value_type)
}

fn kinds(kinds: &BTreeSet<RuntimeType>) -> String {
    kinds
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("|")
}

fn described(text: &mut String, description: &str) {
    if !description.is_empty() {
        text.push_str(&format!(" DESCRIPTION {}", quote(description)));
    }
}

fn word_of<T: PartialEq + Copy>(table: &[(&'static str, T)], value: T) -> &'static str {
    table
        .iter()
        .find(|(_, candidate)| *candidate == value)
        .map(|(word, _)| *word)
        .expect("every value of a schema enum has a word")
}

/// A field name as written: bare when it is a plain name, quoted otherwise.
pub(super) fn field_name(name: &str) -> String {
    if !name.is_empty()
        && name
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '.'))
    {
        name.to_owned()
    } else {
        quote(name)
    }
}

/// A string literal: double quotes, with `"` and `\` escaped.
fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        if matches!(character, '"' | '\\') {
            quoted.push('\\');
        }
        quoted.push(character);
    }
    quoted.push('"');
    quoted
}

/// The part of the schema a `FROM schema:<section>` query describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SchemaSection {
    Table,
    Domain,
    Category,
    Parameter,
}

impl SchemaSection {
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "table" => Some(Self::Table),
            "domain" => Some(Self::Domain),
            "category" => Some(Self::Category),
            "parameter" => Some(Self::Parameter),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::Domain => "domain",
            Self::Category => "category",
            Self::Parameter => "parameter",
        }
    }
}
