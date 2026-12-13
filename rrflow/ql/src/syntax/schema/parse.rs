//! Reading schema statements.

use super::words::Words;
use super::*;

const SCHEMA_KEYWORDS: [&str; 8] = [
    "PARAM",
    "TABLE",
    "DROP",
    "DOMAIN",
    "CATEGORY",
    "TAG",
    "KIND",
    "COLLECTION",
];

/// True when `statement` starts a schema statement rather than `MUTATE`.
pub(in crate::syntax) fn is_schema_statement(statement: &str) -> bool {
    statement.split_whitespace().next().is_some_and(|word| {
        SCHEMA_KEYWORDS
            .iter()
            .any(|keyword| word.eq_ignore_ascii_case(keyword))
    })
}

/// Splits text at `;` outside double-quoted strings. Each piece is trimmed and
/// paired with the byte offset where it starts; empty pieces are kept so the
/// caller decides whether they are allowed.
pub(in crate::syntax) fn split_statements(text: &str) -> Vec<(usize, &str)> {
    let mut statements = Vec::new();
    let mut start = 0;
    let mut quoted = false;
    let mut escaped = false;
    for (index, character) in text.char_indices() {
        if quoted {
            match (escaped, character) {
                (true, _) => escaped = false,
                (false, '\\') => escaped = true,
                (false, '"') => quoted = false,
                _ => {}
            }
        } else if character == '"' {
            quoted = true;
        } else if character == ';' {
            statements.push(trimmed(text, start, index));
            start = index + 1;
        }
    }
    statements.push(trimmed(text, start, text.len()));
    statements
}

fn trimmed(text: &str, start: usize, stop: usize) -> (usize, &str) {
    let piece = &text[start..stop];
    let leading = piece.len() - piece.trim_start().len();
    (start + leading, piece.trim())
}

pub(in crate::syntax) fn parse_schema_statement(
    statement: &str,
    offset: usize,
) -> Result<SchemaStatement, ParseError> {
    let mut words = Words::new(statement, offset)?;
    let parsed = if words.keyword("DROP") {
        if words.keyword("PARAM") {
            SchemaStatement::DropParameter {
                name: parameter::parameter_name(&mut words)?,
            }
        } else {
            words.expect("TABLE")?;
            SchemaStatement::Drop {
                kind: words.kind()?,
            }
        }
    } else if words.keyword("PARAM") {
        SchemaStatement::Parameter(parameter::parameter(&mut words)?)
    } else if words.keyword("TABLE") {
        SchemaStatement::Table(table(&mut words)?)
    } else if words.keyword("DOMAIN") {
        let id = words.kind()?;
        let (title, description) = labels(&mut words)?;
        let parent = if words.keyword("PARENT") {
            Some(words.kind()?)
        } else {
            None
        };
        SchemaStatement::Domain(DomainDefinition {
            id,
            title,
            description,
            parent,
        })
    } else if words.keyword("CATEGORY") {
        let id = words.kind()?;
        let (title, description) = labels(&mut words)?;
        words.expect("TARGETS")?;
        let targets = words.chosen(&TARGETS, "category target")?;
        words.expect("CARDINALITY")?;
        let cardinality = words.chosen(&CARDINALITIES, "tag cardinality")?;
        SchemaStatement::Category(CategoryDefinition {
            id,
            title,
            description,
            targets,
            cardinality,
            open: words.keyword("OPEN"),
        })
    } else if words.keyword("TAG") {
        let category = words.kind()?;
        let tag = words.kind()?;
        let (title, description) = labels(&mut words)?;
        SchemaStatement::Tag(TagDefinition {
            category,
            tag,
            title,
            description,
        })
    } else if words.keyword("KIND") {
        let kind = words.kind()?;
        if words.keyword("IN") {
            words.expect("DOMAIN")?;
            SchemaStatement::Place(Placement::KindDomain {
                kind,
                domain: words.kind()?,
            })
        } else {
            words.expect("TAG")?;
            SchemaStatement::Place(Placement::KindTag {
                kind,
                category: words.kind()?,
                tag: words.kind()?,
            })
        }
    } else if words.keyword("COLLECTION") {
        let collection = words.kind()?;
        words.expect("IN")?;
        words.expect("DOMAIN")?;
        SchemaStatement::Place(Placement::CollectionDomain {
            collection,
            domain: words.kind()?,
        })
    } else {
        return Err(words.error("expected a schema statement"));
    };
    words.end()?;
    Ok(parsed)
}

fn labels(words: &mut Words<'_>) -> Result<(String, String), ParseError> {
    words.expect("TITLE")?;
    let title = words.text("a title")?;
    let description = if words.keyword("DESCRIPTION") {
        words.text("a description")?
    } else {
        String::new()
    };
    Ok((title, description))
}

fn table(words: &mut Words<'_>) -> Result<TableDefinition, ParseError> {
    let kind = words.kind()?;
    let model = words.chosen(&MODELS, "table model")?;
    let mut table = TableDefinition {
        kind,
        model,
        schemaless: false,
        fields: Vec::new(),
        open: false,
        edge: None,
        subject: None,
    };
    if words.keyword("SCHEMALESS") {
        table.schemaless = true;
        return Ok(table);
    }
    let edge = model == RuntimeLogicalModel::GraphRelation;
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
            on_delete_from: None,
            on_delete_to: None,
        });
    }
    if model.is_event_like() && words.keyword("SUBJECT") {
        let required = if words.keyword("REQUIRED") {
            true
        } else {
            words.expect("OPTIONAL")?;
            false
        };
        let kinds = if words.keyword("OF") {
            words.kinds()?
        } else {
            BTreeSet::new()
        };
        table.subject = Some(SubjectDefinition { required, kinds });
    }
    if words.symbol('(') {
        loop {
            let name = words.field_name()?;
            if table.fields.iter().any(|field| field.name == name) {
                return Err(words.error(format!("field {name:?} is declared twice")));
            }
            let value_type = words.chosen(&VALUE_TYPES, "field type")?;
            let required = words.keyword("REQUIRED");
            let unique = words.keyword("UNIQUE");
            if unique && !model.is_record_like() {
                return Err(words.error(if edge {
                    "an edge field cannot be UNIQUE; use UNIQUE PAIR"
                } else {
                    "only a record table's field can be UNIQUE"
                }));
            }
            let checks = if words.keyword("ASSERT") {
                super::checks::parse_checks(words, &name, value_type)?
            } else {
                Vec::new()
            };
            table.fields.push(FieldDefinition {
                name,
                value_type,
                required,
                unique,
                checks,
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
        while words.keyword("MAX") {
            if words.keyword("OUT") && definition.max_outgoing.is_none() {
                definition.max_outgoing = Some(words.count()?);
            } else if words.keyword("IN") && definition.max_incoming.is_none() {
                definition.max_incoming = Some(words.count()?);
            } else {
                return Err(words.error("expected MAX OUT or MAX IN, each at most once"));
            }
        }
        while words.keyword("ON") {
            words.expect("DELETE")?;
            if words.keyword("FROM") && definition.on_delete_from.is_none() {
                definition.on_delete_from = Some(words.chosen(&ACTIONS, "delete action")?);
            } else if words.keyword("TO") && definition.on_delete_to.is_none() {
                definition.on_delete_to = Some(words.chosen(&ACTIONS, "delete action")?);
            } else {
                return Err(
                    words.error("expected ON DELETE FROM or ON DELETE TO, each at most once")
                );
            }
        }
    }
    table.open = words.keyword("OPEN");
    Ok(table)
}
