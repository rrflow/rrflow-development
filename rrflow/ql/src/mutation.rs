//! Bind write statements to a schema: each `PUT` and `RETIRE` becomes the
//! runtime mutation a typed transaction binding makes, with every value in
//! the type its table declares.
//!
//! Binding admits only what a statement may write: the project's own record
//! and relation tables, between ends that are the project's own. The commit that takes the mutations still enforces
//! required and unique fields, `ASSERT` checks, endpoint kinds and every
//! relation rule.

use crate::syntax::{
    model_word, value_type_name, value_type_word, RecordWrite, RelationWrite, Retirement,
    WriteFamily, WriteStatement,
};
use rrflow_core::{
    RuntimeLogicalModel, RuntimeMutation, RuntimeProperties, RuntimePropertySchema, RuntimeRecord,
    RuntimeRef, RuntimeRelation, RuntimeRetirement, RuntimeSchemaMode, RuntimeSchemaRegistry,
    RuntimeTableSchema, RuntimeType, RuntimeValue, RuntimeValueType, ENGINE_OWNED_PREFIX,
};
use std::collections::BTreeMap;
use std::fmt;

#[cfg(test)]
mod tests;

/// One write statement bound to a schema. It is made only by `bind_writes`,
/// so the mutation it holds names a project table of the statement's family
/// and carries each declared field in its declared type.
#[derive(Debug, Clone, PartialEq)]
pub struct BoundWrite {
    mutation: RuntimeMutation,
}

impl BoundWrite {
    pub fn mutation(&self) -> &RuntimeMutation {
        &self.mutation
    }

    pub fn into_mutation(self) -> RuntimeMutation {
        self.mutation
    }
}

/// Why a write statement was not bound. Like a parse error, it is the
/// statement's own refusal and names what the statement got wrong.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteRefusal {
    /// The statement breaks a rule of its own grammar.
    Statement(String),
    /// No schema is committed and the program defines none.
    NoSchema,
    UnknownTable {
        table: RuntimeType,
    },
    /// The table's name marks it as the engine's own.
    EngineOwnedTable {
        table: RuntimeType,
    },
    /// The table holds reasoning or lifecycle state, which the engine writes.
    EngineOwnedModel {
        table: RuntimeType,
        model: RuntimeLogicalModel,
    },
    /// The table holds neither records nor relations.
    UnsupportedModel {
        table: RuntimeType,
        model: RuntimeLogicalModel,
    },
    /// A record statement names a relation table, or the reverse.
    WrongFamily {
        table: RuntimeType,
        model: RuntimeLogicalModel,
        written: WriteFamily,
    },
    /// A strict table without the field contract of its family.
    MissingContract {
        table: RuntimeType,
    },
    UndeclaredField {
        table: RuntimeType,
        field: String,
    },
    NullValue {
        table: RuntimeType,
        field: String,
        declared: RuntimeValueType,
    },
    TypeMismatch {
        table: RuntimeType,
        field: String,
        declared: RuntimeValueType,
        found: &'static str,
    },
    OutOfRange {
        table: RuntimeType,
        field: String,
        declared: RuntimeValueType,
        value: String,
    },
}

impl fmt::Display for WriteRefusal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Statement(reason) => formatter.write_str(reason),
            Self::NoSchema => formatter.write_str(
                "no schema is committed: define the table with TABLE before writing to it",
            ),
            Self::UnknownTable { table } => write!(formatter, "table {table} is not defined"),
            Self::EngineOwnedTable { table } => write!(
                formatter,
                "table {table} belongs to the engine; a statement writes project tables only"
            ),
            Self::EngineOwnedModel { table, model } => write!(
                formatter,
                "table {table} has model {}, which the engine writes; a statement writes project tables only",
                model_word(*model)
            ),
            Self::UnsupportedModel { table, model } => write!(
                formatter,
                "table {table} has model {}; a statement writes record and relation tables only",
                model_word(*model)
            ),
            Self::WrongFamily {
                table,
                model,
                written,
            } => write!(
                formatter,
                "table {table} has model {} and is not a {} table",
                model_word(*model),
                written.as_str()
            ),
            Self::MissingContract { table } => {
                write!(formatter, "table {table} has no field contract")
            }
            Self::UndeclaredField { table, field } => write!(
                formatter,
                "table {table} declares no field {field:?} and is not OPEN"
            ),
            Self::NullValue {
                table,
                field,
                declared,
            } => write!(
                formatter,
                "field {field:?} of table {table} is {} and takes no null; leave the field out",
                value_type_word(*declared)
            ),
            Self::TypeMismatch {
                table,
                field,
                declared,
                found,
            } => write!(
                formatter,
                "field {field:?} of table {table} is {}, not {found}",
                value_type_word(*declared)
            ),
            Self::OutOfRange {
                table,
                field,
                declared,
                value,
            } => write!(
                formatter,
                "field {field:?} of table {table} is {}, which cannot hold {value}",
                value_type_word(*declared)
            ),
        }
    }
}

impl std::error::Error for WriteRefusal {}

/// Binds `statements`, in order, to `schema`: the schema the transaction
/// reads, or the revision its own program defines. Nothing is bound unless
/// every statement is.
pub fn bind_writes(
    statements: &[WriteStatement],
    schema: Option<&RuntimeSchemaRegistry>,
) -> Result<Vec<BoundWrite>, WriteRefusal> {
    statements
        .iter()
        .map(|statement| bind(statement, schema))
        .collect()
}

fn bind(
    statement: &WriteStatement,
    schema: Option<&RuntimeSchemaRegistry>,
) -> Result<BoundWrite, WriteRefusal> {
    statement
        .validate()
        .map_err(|error| WriteRefusal::Statement(error.to_string()))?;
    let schema = schema.ok_or(WriteRefusal::NoSchema)?;
    let mutation = match statement {
        WriteStatement::PutRecord(RecordWrite {
            reference,
            valid_from,
            valid_to,
            fields,
        }) => RuntimeMutation::Record {
            record: RuntimeRecord {
                reference: reference.clone(),
                valid_from: *valid_from,
                valid_to: *valid_to,
                properties: properties(schema, reference, WriteFamily::Record, fields)?,
            },
        },
        WriteStatement::PutRelation(RelationWrite {
            reference,
            from,
            to,
            valid_from,
            valid_to,
            fields,
        }) => {
            // A relation reaches the records at its ends, so each end passes
            // the allow-list the written table passes. Which kinds the
            // relation joins stays with the commit.
            project_owned(schema, &from.kind)?;
            project_owned(schema, &to.kind)?;
            RuntimeMutation::Relation {
                relation: RuntimeRelation {
                    reference: reference.clone(),
                    from: from.clone(),
                    to: to.clone(),
                    valid_from: *valid_from,
                    valid_to: *valid_to,
                    properties: properties(schema, reference, WriteFamily::Relation, fields)?,
                },
            }
        }
        WriteStatement::Retire(Retirement {
            family,
            reference,
            effective_at,
        }) => RuntimeMutation::Retire {
            retirement: RuntimeRetirement {
                model: project_table(schema, &reference.kind, *family)?.model,
                reference: reference.clone(),
                effective_at: *effective_at,
            },
        },
    };
    Ok(BoundWrite { mutation })
}

/// What a table's model lets a statement do with it.
enum Access {
    /// A project table a statement of this family writes.
    Write(WriteFamily),
    /// A project table a statement does not write.
    Other,
}

/// The allow-list every table a statement names passes, written or named as
/// a relation's end: defined, and the project's own by name and by model.
fn project_owned<'a>(
    schema: &'a RuntimeSchemaRegistry,
    kind: &RuntimeType,
) -> Result<(&'a RuntimeTableSchema, Access), WriteRefusal> {
    if kind.as_str().starts_with(ENGINE_OWNED_PREFIX) {
        return Err(WriteRefusal::EngineOwnedTable {
            table: kind.clone(),
        });
    }
    let found = schema
        .tables
        .get(kind)
        .ok_or_else(|| WriteRefusal::UnknownTable {
            table: kind.clone(),
        })?;
    let access = match found.model {
        RuntimeLogicalModel::Document
        | RuntimeLogicalModel::Relational
        | RuntimeLogicalModel::GraphNode
        | RuntimeLogicalModel::KeyValue => Access::Write(WriteFamily::Record),
        RuntimeLogicalModel::GraphRelation => Access::Write(WriteFamily::Relation),
        RuntimeLogicalModel::ReasoningClaim
        | RuntimeLogicalModel::ReasoningRecord
        | RuntimeLogicalModel::ReasoningEvent
        | RuntimeLogicalModel::LifecycleRecord
        | RuntimeLogicalModel::LifecycleEvent => {
            return Err(WriteRefusal::EngineOwnedModel {
                table: kind.clone(),
                model: found.model,
            })
        }
        RuntimeLogicalModel::Vector
        | RuntimeLogicalModel::Event
        | RuntimeLogicalModel::TimeSeries
        | RuntimeLogicalModel::Geo
        | RuntimeLogicalModel::Object => Access::Other,
    };
    Ok((found, access))
}

/// The table a statement of `written` family may write: defined, the
/// project's own, and of that family.
fn project_table<'a>(
    schema: &'a RuntimeSchemaRegistry,
    kind: &RuntimeType,
    written: WriteFamily,
) -> Result<&'a RuntimeTableSchema, WriteRefusal> {
    let table = || kind.clone();
    let (found, access) = project_owned(schema, kind)?;
    let model = found.model;
    let family = match access {
        Access::Write(family) => family,
        Access::Other => {
            return Err(WriteRefusal::UnsupportedModel {
                table: table(),
                model,
            })
        }
    };
    if family != written {
        return Err(WriteRefusal::WrongFamily {
            table: table(),
            model,
            written,
        });
    }
    Ok(found)
}

/// The written fields as the table's properties: a declared field in its
/// declared type, an undeclared one as written where the table admits it.
fn properties(
    schema: &RuntimeSchemaRegistry,
    reference: &RuntimeRef,
    written: WriteFamily,
    fields: &BTreeMap<String, RuntimeValue>,
) -> Result<RuntimeProperties, WriteRefusal> {
    let kind = &reference.kind;
    let table = project_table(schema, kind, written)?;
    if table.mode == RuntimeSchemaMode::Schemaless {
        return Ok(fields.clone());
    }
    let contract: Option<(&BTreeMap<String, RuntimePropertySchema>, bool)> = match written {
        WriteFamily::Record => schema
            .records
            .get(kind)
            .map(|record| (&record.properties, record.allow_additional_properties)),
        WriteFamily::Relation => schema
            .relations
            .get(kind)
            .map(|relation| (&relation.properties, relation.allow_additional_properties)),
    };
    let (declared, open) = contract.ok_or_else(|| WriteRefusal::MissingContract {
        table: kind.clone(),
    })?;
    fields
        .iter()
        .map(|(name, value)| {
            let value = match declared.get(name) {
                Some(property) => typed(kind, name, property.value_type, value)?,
                None if open => value.clone(),
                None => {
                    return Err(WriteRefusal::UndeclaredField {
                        table: kind.clone(),
                        field: name.clone(),
                    })
                }
            };
            Ok((name.clone(), value))
        })
        .collect()
}

/// `value` in the `declared` type. A whole number becomes the integer,
/// unsigned or decimal its field declares, and a string becomes a digest;
/// nothing else changes type.
fn typed(
    table: &RuntimeType,
    field: &str,
    declared: RuntimeValueType,
    value: &RuntimeValue,
) -> Result<RuntimeValue, WriteRefusal> {
    let out_of_range = |value: String| WriteRefusal::OutOfRange {
        table: table.clone(),
        field: field.to_owned(),
        declared,
        value,
    };
    Ok(match (declared, value) {
        _ if declared.matches(value) => value.clone(),
        (_, RuntimeValue::Null) => {
            return Err(WriteRefusal::NullValue {
                table: table.clone(),
                field: field.to_owned(),
                declared,
            })
        }
        (RuntimeValueType::Integer, RuntimeValue::Unsigned(number)) => i64::try_from(*number)
            .map(RuntimeValue::Integer)
            .map_err(|_| out_of_range(number.to_string()))?,
        (RuntimeValueType::Unsigned, RuntimeValue::Integer(number)) => u64::try_from(*number)
            .map(RuntimeValue::Unsigned)
            .map_err(|_| out_of_range(number.to_string()))?,
        (RuntimeValueType::Decimal, RuntimeValue::Unsigned(number)) => {
            RuntimeValue::Decimal(number.to_string())
        }
        (RuntimeValueType::Decimal, RuntimeValue::Integer(number)) => {
            RuntimeValue::Decimal(number.to_string())
        }
        (RuntimeValueType::Digest, RuntimeValue::String(text)) => {
            RuntimeValue::Digest(text.clone())
        }
        _ => {
            return Err(WriteRefusal::TypeMismatch {
                table: table.clone(),
                field: field.to_owned(),
                declared,
                found: value_type_name(value),
            })
        }
    })
}
