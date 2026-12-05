//! Schema statements in a transaction program: tables, their fields and their
//! edge limits, lowered into the one schema revision the program commits.
//!
//! ```text
//! TABLE prompt document (text string REQUIRED UNIQUE, score decimal)
//! TABLE caused graph_relation FROM prompt TO prompt|answer (weight decimal) UNIQUE PAIR MAX OUT 1
//! DROP TABLE draft
//! ```

use super::*;
use rrflow_core::{
    RuntimeLogicalModel, RuntimePropertySchema, RuntimeRecordSchema, RuntimeRelationSchema,
    RuntimeSchemaRegistry, RuntimeValueType,
};
use std::collections::{BTreeMap, BTreeSet};

/// Record-like models a `TABLE` statement may name, beside `graph_relation`.
const RECORD_MODELS: [(&str, RuntimeLogicalModel); 6] = [
    ("document", RuntimeLogicalModel::Document),
    ("relational", RuntimeLogicalModel::Relational),
    ("graph_node", RuntimeLogicalModel::GraphNode),
    ("key_value", RuntimeLogicalModel::KeyValue),
    ("reasoning_record", RuntimeLogicalModel::ReasoningRecord),
    ("lifecycle_record", RuntimeLogicalModel::LifecycleRecord),
];
const RELATION_MODEL: &str = "graph_relation";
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "statement", rename_all = "snake_case")]
pub enum SchemaStatement {
    /// Defines or replaces one table.
    Table(TableDefinition),
    /// Removes one table. The commit refuses it while the table has live rows.
    Drop { kind: RuntimeType },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableDefinition {
    pub kind: RuntimeType,
    pub model: RuntimeLogicalModel,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fields: Vec<FieldDefinition>,
    /// Admit fields the table does not declare.
    #[serde(default)]
    pub open: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub edge: Option<EdgeDefinition>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldDefinition {
    pub name: String,
    pub value_type: RuntimeValueType,
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub unique: bool,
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
}

impl SchemaStatement {
    /// The statement's one canonical spelling.
    pub fn canonical(&self) -> String {
        match self {
            Self::Drop { kind } => format!("DROP TABLE {kind}"),
            Self::Table(table) => table.canonical(),
        }
    }
}

impl TableDefinition {
    fn canonical(&self) -> String {
        let mut text = format!("TABLE {} {}", self.kind, model_word(self.model));
        if let Some(edge) = &self.edge {
            let names = |kinds: &BTreeSet<RuntimeType>| {
                kinds
                    .iter()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>()
                    .join("|")
            };
            text.push_str(&format!(
                " FROM {} TO {}",
                names(&edge.from),
                names(&edge.to)
            ));
        }
        if !self.fields.is_empty() {
            let fields = self
                .fields
                .iter()
                .map(|field| {
                    let mut text = format!("{} {}", field.name, type_word(field.value_type));
                    if field.required {
                        text.push_str(" REQUIRED");
                    }
                    if field.unique {
                        text.push_str(" UNIQUE");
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
        }
        if self.open {
            text.push_str(" OPEN");
        }
        text
    }

    fn properties(&self) -> BTreeMap<String, RuntimePropertySchema> {
        self.fields
            .iter()
            .map(|field| {
                (
                    field.name.clone(),
                    RuntimePropertySchema {
                        value_type: field.value_type,
                        required: field.required,
                    },
                )
            })
            .collect()
    }
}

/// True when `statement` starts a schema statement rather than `MUTATE`.
pub(super) fn is_schema_statement(statement: &str) -> bool {
    statement
        .split_whitespace()
        .next()
        .is_some_and(|word| word.eq_ignore_ascii_case("TABLE") || word.eq_ignore_ascii_case("DROP"))
}

pub(super) fn parse_schema_statement(
    statement: &str,
    offset: usize,
) -> Result<SchemaStatement, ParseError> {
    let mut words = Words::new(statement, offset);
    if words.keyword("DROP") {
        words.expect("TABLE")?;
        let kind = words.kind()?;
        words.end()?;
        return Ok(SchemaStatement::Drop { kind });
    }
    words.expect("TABLE")?;
    let kind = words.kind()?;
    let model_text = words.word("a model")?;
    let edge = model_text.eq_ignore_ascii_case(RELATION_MODEL);
    let model = if edge {
        RuntimeLogicalModel::GraphRelation
    } else {
        RECORD_MODELS
            .iter()
            .find(|(word, _)| model_text.eq_ignore_ascii_case(word))
            .map(|(_, model)| *model)
            .ok_or_else(|| words.error(format!("unknown table model {model_text:?}")))?
    };
    let mut table = TableDefinition {
        kind,
        model,
        fields: Vec::new(),
        open: false,
        edge: None,
    };
    if edge {
        words.expect("FROM")?;
        let from = words.kinds()?;
        words.expect("TO")?;
        let to = words.kinds()?;
        table.edge = Some(EdgeDefinition {
            from,
            to,
            unique_pair: false,
            max_outgoing: None,
            max_incoming: None,
        });
    }
    if words.symbol('(') {
        loop {
            let name = words.word("a field name")?.to_owned();
            validate_field(&name, words.offset())?;
            if table.fields.iter().any(|field| field.name == name) {
                return Err(words.error(format!("field {name:?} is declared twice")));
            }
            let type_text = words.word("a field type")?;
            let value_type = VALUE_TYPES
                .iter()
                .find(|(word, _)| type_text.eq_ignore_ascii_case(word))
                .map(|(_, value_type)| *value_type)
                .ok_or_else(|| words.error(format!("unknown field type {type_text:?}")))?;
            let required = words.keyword("REQUIRED");
            let unique = words.keyword("UNIQUE");
            if unique && edge {
                return Err(words.error("an edge field cannot be UNIQUE; use UNIQUE PAIR"));
            }
            table.fields.push(FieldDefinition {
                name,
                value_type,
                required,
                unique,
            });
            if words.symbol(')') {
                break;
            }
            if !words.symbol(',') {
                return Err(words.error("expected , or ) after a field"));
            }
        }
    }
    if let Some(definition) = table.edge.as_mut() {
        if words.keyword("UNIQUE") {
            words.expect("PAIR")?;
            definition.unique_pair = true;
        }
        if words.keyword("MAX") {
            if words.keyword("OUT") {
                definition.max_outgoing = Some(words.count()?);
                if words.keyword("MAX") {
                    words.expect("IN")?;
                    definition.max_incoming = Some(words.count()?);
                }
            } else {
                words.expect("IN")?;
                definition.max_incoming = Some(words.count()?);
            }
        }
    }
    table.open = words.keyword("OPEN");
    words.end()?;
    Ok(SchemaStatement::Table(table))
}

/// The one schema revision `statements` make from `current`: the next
/// revision number, every statement applied in order, checked as a whole.
/// The commit then checks it against the data it constrains.
pub fn schema_revision(
    statements: &[SchemaStatement],
    current: Option<&RuntimeSchemaRegistry>,
) -> rrflow_core::Result<RuntimeSchemaRegistry> {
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
        match statement {
            SchemaStatement::Drop { kind } => {
                if registry.tables.remove(kind).is_none() {
                    return Err(rrflow_core::Error::InvalidRuntime {
                        reason: format!("DROP TABLE {kind}: no such table"),
                    });
                }
                registry.records.remove(kind);
                registry.relations.remove(kind);
                registry.events.remove(kind);
            }
            SchemaStatement::Table(table) => match &table.edge {
                Some(edge) => {
                    registry.define_relation_table(
                        table.kind.clone(),
                        RuntimeRelationSchema {
                            from: edge.from.clone(),
                            to: edge.to.clone(),
                            properties: table.properties(),
                            allow_additional_properties: table.open,
                            unique_pair: edge.unique_pair,
                            max_outgoing: edge.max_outgoing,
                            max_incoming: edge.max_incoming,
                            ..RuntimeRelationSchema::default()
                        },
                    )?;
                }
                None => {
                    registry.define_record_table(
                        table.kind.clone(),
                        table.model,
                        RuntimeRecordSchema {
                            properties: table.properties(),
                            allow_additional_properties: table.open,
                            unique_properties: table
                                .fields
                                .iter()
                                .filter(|field| field.unique)
                                .map(|field| field.name.clone())
                                .collect(),
                        },
                    )?;
                }
            },
        }
    }
    registry.validate()?;
    Ok(registry)
}

fn model_word(model: RuntimeLogicalModel) -> &'static str {
    if model == RuntimeLogicalModel::GraphRelation {
        return RELATION_MODEL;
    }
    RECORD_MODELS
        .iter()
        .find(|(_, candidate)| *candidate == model)
        .map(|(word, _)| *word)
        .expect("a parsed table names a record-like model or graph_relation")
}

fn type_word(value_type: RuntimeValueType) -> &'static str {
    VALUE_TYPES
        .iter()
        .find(|(_, candidate)| *candidate == value_type)
        .map(|(word, _)| *word)
        .expect("every value type has a word")
}

/// Words and the symbols `( ) , |` of one schema statement.
struct Words<'a> {
    tokens: Vec<(usize, &'a str)>,
    next: usize,
    end: usize,
}

impl<'a> Words<'a> {
    fn new(statement: &'a str, offset: usize) -> Self {
        let mut tokens = Vec::new();
        let mut start = None;
        for (index, character) in statement.char_indices() {
            let symbol = matches!(character, '(' | ')' | ',' | '|');
            if character.is_whitespace() || symbol {
                if let Some(begin) = start.take() {
                    tokens.push((offset + begin, &statement[begin..index]));
                }
                if symbol {
                    tokens.push((offset + index, &statement[index..index + 1]));
                }
            } else if start.is_none() {
                start = Some(index);
            }
        }
        if let Some(begin) = start {
            tokens.push((offset + begin, &statement[begin..]));
        }
        Self {
            tokens,
            next: 0,
            end: offset + statement.len(),
        }
    }

    fn offset(&self) -> usize {
        self.tokens.get(self.next).map_or(self.end, |(at, _)| *at)
    }

    fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError::new(self.offset(), message)
    }

    fn peek(&self) -> Option<&'a str> {
        self.tokens.get(self.next).map(|(_, text)| *text)
    }

    fn keyword(&mut self, keyword: &str) -> bool {
        let found = self
            .peek()
            .is_some_and(|word| word.eq_ignore_ascii_case(keyword));
        self.next += usize::from(found);
        found
    }

    fn symbol(&mut self, symbol: char) -> bool {
        let found = self
            .peek()
            .is_some_and(|word| word.len() == 1 && word.starts_with(symbol));
        self.next += usize::from(found);
        found
    }

    fn expect(&mut self, keyword: &str) -> Result<(), ParseError> {
        if self.keyword(keyword) {
            Ok(())
        } else {
            Err(self.error(format!("expected {keyword}")))
        }
    }

    fn word(&mut self, what: &str) -> Result<&'a str, ParseError> {
        match self.peek() {
            Some(word) if !matches!(word, "(" | ")" | "," | "|") => {
                self.next += 1;
                Ok(word)
            }
            _ => Err(self.error(format!("expected {what}"))),
        }
    }

    fn kind(&mut self) -> Result<RuntimeType, ParseError> {
        let at = self.offset();
        let word = self.word("a table name")?;
        RuntimeType::new(word).map_err(|error| ParseError::new(at, error.to_string()))
    }

    fn kinds(&mut self) -> Result<BTreeSet<RuntimeType>, ParseError> {
        let mut kinds = BTreeSet::from([self.kind()?]);
        while self.symbol('|') {
            kinds.insert(self.kind()?);
        }
        Ok(kinds)
    }

    fn count(&mut self) -> Result<u64, ParseError> {
        let at = self.offset();
        let word = self.word("a count")?;
        word.parse::<u64>()
            .ok()
            .filter(|count| *count > 0)
            .ok_or_else(|| {
                ParseError::new(at, format!("expected a positive count, found {word:?}"))
            })
    }

    fn end(&self) -> Result<(), ParseError> {
        match self.peek() {
            None => Ok(()),
            Some(word) => Err(self.error(format!("unexpected {word:?}"))),
        }
    }
}
