//! Binary parameters and results, carried without interpreting them.

use crate::profile::Parameter;
use crate::{Error, Result};
use postgres::types::private::BytesMut;
use postgres::types::{to_sql_checked, FromSql, IsNull, ToSql, Type};
use std::error::Error as StdError;

type Boxed = Box<dyn StdError + Sync + Send>;

/// A result value exactly as the server sent it.
pub(super) struct Raw(pub Option<Vec<u8>>);

impl<'a> FromSql<'a> for Raw {
    fn from_sql(_: &Type, raw: &'a [u8]) -> std::result::Result<Self, Boxed> {
        Ok(Self(Some(raw.to_vec())))
    }

    fn from_sql_null(_: &Type) -> std::result::Result<Self, Boxed> {
        Ok(Self(None))
    }

    fn accepts(_: &Type) -> bool {
        true
    }
}

/// A parameter's bytes, already in the binary form of its type.
#[derive(Debug)]
pub(super) struct Bound(pub Option<Vec<u8>>);

impl ToSql for Bound {
    fn to_sql(&self, _: &Type, out: &mut BytesMut) -> std::result::Result<IsNull, Boxed> {
        match &self.0 {
            Some(bytes) => {
                out.extend_from_slice(bytes);
                Ok(IsNull::No)
            }
            None => Ok(IsNull::Yes),
        }
    }

    fn accepts(_: &Type) -> bool {
        true
    }

    to_sql_checked!();
}

pub(super) fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(super) fn unhex(text: &str) -> Result<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.is_ascii() {
        return Err(Error::Harness(format!("{text:?} is not hexadecimal")));
    }
    (0..text.len())
        .step_by(2)
        .map(|at| {
            u8::from_str_radix(&text[at..at + 2], 16)
                .map_err(|_| Error::Harness(format!("{text:?} is not hexadecimal")))
        })
        .collect()
}

/// The PostgreSQL type a case names.
pub(super) fn type_named(name: &str) -> Result<Type> {
    Ok(match name {
        "bool" => Type::BOOL,
        "int2" => Type::INT2,
        "int4" => Type::INT4,
        "int8" => Type::INT8,
        "float4" => Type::FLOAT4,
        "float8" => Type::FLOAT8,
        "numeric" => Type::NUMERIC,
        "text" => Type::TEXT,
        "varchar" => Type::VARCHAR,
        "bytea" => Type::BYTEA,
        "uuid" => Type::UUID,
        "date" => Type::DATE,
        "time" => Type::TIME,
        "timestamp" => Type::TIMESTAMP,
        "timestamptz" => Type::TIMESTAMPTZ,
        "json" => Type::JSON,
        "jsonb" => Type::JSONB,
        "_int4" => Type::INT4_ARRAY,
        "_text" => Type::TEXT_ARRAY,
        other => {
            return Err(Error::Harness(format!(
                "the harness does not know the type {other}"
            )))
        }
    })
}

/// The binary form of a parameter. Types the harness cannot encode from text
/// are given in hexadecimal by the case.
pub(super) fn encode(parameter: &Parameter) -> Result<Bound> {
    if let Some(hex) = &parameter.hex {
        return unhex(hex).map(|bytes| Bound(Some(bytes)));
    }
    let Some(value) = &parameter.value else {
        return Ok(Bound(None));
    };
    let number = |what: &str| Error::Harness(format!("{value:?} is not {what}"));
    let bytes = match parameter.type_name.as_str() {
        "bool" => match value.as_str() {
            "true" => vec![1],
            "false" => vec![0],
            _ => return Err(number("a bool")),
        },
        "int2" => value
            .parse::<i16>()
            .map_err(|_| number("an int2"))?
            .to_be_bytes()
            .to_vec(),
        "int4" => value
            .parse::<i32>()
            .map_err(|_| number("an int4"))?
            .to_be_bytes()
            .to_vec(),
        "int8" => value
            .parse::<i64>()
            .map_err(|_| number("an int8"))?
            .to_be_bytes()
            .to_vec(),
        "float4" => value
            .parse::<f32>()
            .map_err(|_| number("a float4"))?
            .to_be_bytes()
            .to_vec(),
        "float8" => value
            .parse::<f64>()
            .map_err(|_| number("a float8"))?
            .to_be_bytes()
            .to_vec(),
        "text" | "varchar" | "json" => value.as_bytes().to_vec(),
        "jsonb" => [&[1u8][..], value.as_bytes()].concat(),
        "bytea" => unhex(value)?,
        "uuid" => {
            let bytes = unhex(&value.replace('-', ""))?;
            if bytes.len() != 16 {
                return Err(number("a uuid"));
            }
            bytes
        }
        other => {
            return Err(Error::Harness(format!(
                "a {other} parameter must be given in hexadecimal"
            )))
        }
    };
    Ok(Bound(Some(bytes)))
}
