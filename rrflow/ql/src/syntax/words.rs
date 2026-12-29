//! The tokens of one schema or write statement: words, the symbols
//! `( ) , |`, and double-quoted strings with `\"` and `\\` escapes.

use super::*;
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token<'a> {
    Word(&'a str),
    Symbol(char),
    Text(String),
}

pub(super) struct Words<'a> {
    tokens: Vec<(usize, Token<'a>)>,
    next: usize,
    end: usize,
}

impl<'a> Words<'a> {
    pub(super) fn new(statement: &'a str, offset: usize) -> Result<Self, ParseError> {
        let mut tokens = Vec::new();
        let mut characters = statement.char_indices().peekable();
        while let Some(&(index, character)) = characters.peek() {
            if character.is_whitespace() {
                characters.next();
            } else if matches!(character, '(' | ')' | ',' | '|') {
                tokens.push((offset + index, Token::Symbol(character)));
                characters.next();
            } else if character == '"' {
                characters.next();
                let mut text = String::new();
                let mut closed = false;
                while let Some((_, character)) = characters.next() {
                    match character {
                        '"' => {
                            closed = true;
                            break;
                        }
                        '\\' => match characters.next() {
                            Some((_, escaped @ ('"' | '\\'))) => text.push(escaped),
                            _ => {
                                return Err(ParseError::new(
                                    offset + index,
                                    "a string may escape only \" and \\",
                                ))
                            }
                        },
                        other => text.push(other),
                    }
                }
                if !closed {
                    return Err(ParseError::new(offset + index, "unterminated string"));
                }
                tokens.push((offset + index, Token::Text(text)));
            } else {
                let start = index;
                let mut stop = statement.len();
                while let Some(&(at, character)) = characters.peek() {
                    if character.is_whitespace() || matches!(character, '(' | ')' | ',' | '|' | '"')
                    {
                        stop = at;
                        break;
                    }
                    characters.next();
                }
                tokens.push((offset + start, Token::Word(&statement[start..stop])));
            }
        }
        Ok(Self {
            tokens,
            next: 0,
            end: offset + statement.len(),
        })
    }

    pub(super) fn offset(&self) -> usize {
        self.tokens.get(self.next).map_or(self.end, |(at, _)| *at)
    }

    pub(super) fn error(&self, message: impl Into<String>) -> ParseError {
        ParseError::new(self.offset(), message)
    }

    fn peek(&self) -> Option<&Token<'a>> {
        self.tokens.get(self.next).map(|(_, token)| token)
    }

    pub(super) fn keyword(&mut self, keyword: &str) -> bool {
        let found =
            matches!(self.peek(), Some(Token::Word(word)) if word.eq_ignore_ascii_case(keyword));
        self.next += usize::from(found);
        found
    }

    pub(super) fn symbol(&mut self, symbol: char) -> bool {
        let found = self.peek() == Some(&Token::Symbol(symbol));
        self.next += usize::from(found);
        found
    }

    pub(super) fn expect(&mut self, keyword: &str) -> Result<(), ParseError> {
        if self.keyword(keyword) {
            Ok(())
        } else {
            Err(self.error(format!("expected {keyword}")))
        }
    }

    pub(super) fn word(&mut self, what: &str) -> Result<&'a str, ParseError> {
        match self.peek() {
            Some(Token::Word(word)) => {
                let word = *word;
                self.next += 1;
                Ok(word)
            }
            _ => Err(self.error(format!("expected {what}"))),
        }
    }

    pub(super) fn text(&mut self, what: &str) -> Result<String, ParseError> {
        match self.peek() {
            Some(Token::Text(text)) => {
                let text = text.clone();
                self.next += 1;
                Ok(text)
            }
            _ => Err(self.error(format!("expected {what} in double quotes"))),
        }
    }

    /// The next token when it is a string in double quotes.
    pub(super) fn quoted(&mut self) -> Option<String> {
        match self.peek() {
            Some(Token::Text(_)) => self.text("a string").ok(),
            _ => None,
        }
    }

    /// A field name: a plain name, or any non-empty string in double quotes.
    pub(super) fn field_name(&mut self) -> Result<String, ParseError> {
        let at = self.offset();
        let name = match self.peek() {
            Some(Token::Text(_)) => self.text("a field name")?,
            _ => {
                let name = self.word("a field name")?.to_owned();
                validate_field(&name, at)?;
                name
            }
        };
        if name.is_empty() || name.contains('\0') {
            return Err(ParseError::new(at, "a field name must be non-empty text"));
        }
        Ok(name)
    }

    pub(super) fn chosen<T: Copy>(
        &mut self,
        table: &[(&'static str, T)],
        what: &str,
    ) -> Result<T, ParseError> {
        let at = self.offset();
        let word = self.word(what)?;
        table
            .iter()
            .find(|(candidate, _)| word.eq_ignore_ascii_case(candidate))
            .map(|(_, value)| *value)
            .ok_or_else(|| ParseError::new(at, format!("unknown {what} {word:?}")))
    }

    pub(super) fn kind(&mut self) -> Result<RuntimeType, ParseError> {
        let at = self.offset();
        let word = self.word("a name")?;
        RuntimeType::new(word).map_err(|error| ParseError::new(at, error.to_string()))
    }

    pub(super) fn kinds(&mut self) -> Result<BTreeSet<RuntimeType>, ParseError> {
        let mut kinds = BTreeSet::from([self.kind()?]);
        while self.symbol('|') {
            kinds.insert(self.kind()?);
        }
        Ok(kinds)
    }

    /// One record or relation, written `kind:id`.
    pub(super) fn reference(&mut self) -> Result<RuntimeRef, ParseError> {
        let at = self.offset();
        let word = self.word("a reference written kind:id")?;
        let Some((kind, id)) = word.split_once(':') else {
            return Err(ParseError::new(
                at,
                format!("expected a reference written kind:id, found {word:?}"),
            ));
        };
        if id.is_empty() {
            return Err(ParseError::new(
                at,
                format!("reference {word:?} names no id after the colon"),
            ));
        }
        RuntimeRef::new(kind, id).map_err(|error| ParseError::new(at, error.to_string()))
    }

    /// A time in milliseconds, greater than zero.
    pub(super) fn time(&mut self, what: &str) -> Result<u64, ParseError> {
        let at = self.offset();
        let word = self.word(what)?;
        word.parse::<u64>()
            .ok()
            .filter(|time| *time > 0)
            .ok_or_else(|| {
                ParseError::new(
                    at,
                    format!("expected {what} as a whole number above zero, found {word:?}"),
                )
            })
    }

    pub(super) fn count(&mut self) -> Result<u64, ParseError> {
        let at = self.offset();
        let word = self.word("a count")?;
        word.parse::<u64>()
            .ok()
            .filter(|count| *count > 0)
            .ok_or_else(|| {
                ParseError::new(at, format!("expected a positive count, found {word:?}"))
            })
    }

    pub(super) fn end(&self) -> Result<(), ParseError> {
        match self.peek() {
            None => Ok(()),
            Some(_) => Err(self.error("unexpected text after the statement")),
        }
    }
}
