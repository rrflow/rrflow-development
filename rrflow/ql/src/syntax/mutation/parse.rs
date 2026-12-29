//! Reading write statements.

use super::*;
use crate::syntax::words::Words;

const WRITE_KEYWORDS: [&str; 2] = ["PUT", "RETIRE"];

/// True when `statement` starts a write statement.
pub(crate) fn is_write_statement(statement: &str) -> bool {
    statement.split_whitespace().next().is_some_and(|word| {
        WRITE_KEYWORDS
            .iter()
            .any(|keyword| word.eq_ignore_ascii_case(keyword))
    })
}

pub(crate) fn parse_write_statement(
    statement: &str,
    offset: usize,
) -> Result<WriteStatement, ParseError> {
    let mut words = Words::new(statement, offset)?;
    let parsed = if words.keyword("PUT") {
        match family(&mut words, "PUT")? {
            WriteFamily::Record => {
                let reference = words.reference()?;
                if words.keyword("FROM") || words.keyword("TO") {
                    return Err(words
                        .error("PUT record takes no FROM or TO; PUT relation writes a relation"));
                }
                let (valid_from, valid_to) = window(&mut words, "PUT")?;
                WriteStatement::PutRecord(RecordWrite {
                    reference,
                    valid_from,
                    valid_to,
                    fields: fields(&mut words)?,
                })
            }
            WriteFamily::Relation => {
                let reference = words.reference()?;
                let from = endpoint(&mut words, "FROM")?;
                let to = endpoint(&mut words, "TO")?;
                let (valid_from, valid_to) = window(&mut words, "PUT")?;
                WriteStatement::PutRelation(RelationWrite {
                    reference,
                    from,
                    to,
                    valid_from,
                    valid_to,
                    fields: fields(&mut words)?,
                })
            }
        }
    } else if words.keyword("RETIRE") {
        let family = family(&mut words, "RETIRE")?;
        let reference = words.reference()?;
        let (effective_at, until) = window(&mut words, "RETIRE")?;
        if until.is_some() {
            return Err(words.error("RETIRE takes one time, AT VALID <time>, and no UNTIL"));
        }
        WriteStatement::Retire(Retirement {
            family,
            reference,
            effective_at,
        })
    } else {
        return Err(words.error("expected PUT or RETIRE"));
    };
    words.end()?;
    Ok(parsed)
}

fn family(words: &mut Words<'_>, verb: &str) -> Result<WriteFamily, ParseError> {
    if words.keyword("record") {
        Ok(WriteFamily::Record)
    } else if words.keyword("relation") {
        Ok(WriteFamily::Relation)
    } else {
        Err(words.error(format!(
            "{verb} writes a record or a relation: expected record or relation"
        )))
    }
}

fn endpoint(words: &mut Words<'_>, keyword: &str) -> Result<RuntimeRef, ParseError> {
    if !words.keyword(keyword) {
        return Err(words
            .error("PUT relation names both ends before AT VALID: FROM <kind:id> TO <kind:id>"));
    }
    words.reference()
}

/// `AT VALID <from>` and, when written, `UNTIL <to>`.
fn window(words: &mut Words<'_>, verb: &str) -> Result<(u64, Option<u64>), ParseError> {
    if !(words.keyword("AT") && words.keyword("VALID")) {
        return Err(words.error(format!(
            "{verb} needs AT VALID <time>: a write states when it holds"
        )));
    }
    let valid_from = words.time("a valid time")?;
    if !words.keyword("UNTIL") {
        return Ok((valid_from, None));
    }
    let at = words.offset();
    let valid_to = words.time("an end time")?;
    if valid_to <= valid_from {
        return Err(ParseError::new(
            at,
            format!("UNTIL {valid_to} must be after AT VALID {valid_from}"),
        ));
    }
    Ok((valid_from, Some(valid_to)))
}

/// The field list in parentheses, each field once; absent when not written.
fn fields(words: &mut Words<'_>) -> Result<BTreeMap<String, RuntimeValue>, ParseError> {
    let mut fields = BTreeMap::new();
    if !words.symbol('(') {
        return Ok(fields);
    }
    loop {
        let at = words.offset();
        let name = words.field_name()?;
        let value = whole(value(words, 1)?);
        if fields.insert(name.clone(), value).is_some() {
            return Err(ParseError::new(
                at,
                format!("field {name:?} is written twice"),
            ));
        }
        if words.symbol(')') {
            return Ok(fields);
        }
        if !words.symbol(',') {
            return Err(words.error("expected , or ) after a field's value"));
        }
    }
}

/// A whole number that is not negative has one spelling: `-0` is `0`, in a
/// field's value and inside its lists and maps.
fn whole(value: RuntimeValue) -> RuntimeValue {
    match value {
        RuntimeValue::Integer(number) => {
            u64::try_from(number).map_or(RuntimeValue::Integer(number), RuntimeValue::Unsigned)
        }
        RuntimeValue::List(values) => RuntimeValue::List(values.into_iter().map(whole).collect()),
        RuntimeValue::Map(entries) => RuntimeValue::Map(
            entries
                .into_iter()
                .map(|(key, value)| (key, whole(value)))
                .collect(),
        ),
        other => other,
    }
}
