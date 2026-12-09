//! `ASSERT ... MATCHES` patterns: regular expressions over string values.
//! rrflowQL validates a pattern when a schema is written; rrflowKV checks values
//! against it at commit.

use regex::{Regex, RegexBuilder};

/// The most compiled program memory one pattern may take.
pub const PATTERN_SIZE_LIMIT: usize = 1 << 20;

/// The longest pattern text a schema may declare.
pub const PATTERN_LENGTH_LIMIT: usize = 1024;

/// Why a pattern cannot be used, as one line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternError {
    pub reason: String,
}

impl std::fmt::Display for PatternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for PatternError {}

/// Compiles `pattern`, or says why it cannot be used.
pub fn compile(pattern: &str) -> Result<Regex, PatternError> {
    let refuse = |reason: String| PatternError { reason };
    if pattern.is_empty() {
        return Err(refuse("a MATCHES pattern cannot be empty".into()));
    }
    if pattern.len() > PATTERN_LENGTH_LIMIT {
        return Err(refuse(format!(
            "a MATCHES pattern is limited to {PATTERN_LENGTH_LIMIT} bytes"
        )));
    }
    RegexBuilder::new(pattern)
        .size_limit(PATTERN_SIZE_LIMIT)
        .build()
        .map_err(|error| {
            // The library's message draws the pattern over several lines; keep its last line.
            let reason = error.to_string();
            let reason = reason
                .lines()
                .rev()
                .find(|line| !line.trim().is_empty())
                .unwrap_or_default()
                .trim()
                .trim_start_matches("error: ")
                .to_owned();
            refuse(format!(
                "MATCHES pattern {pattern:?} is not a valid pattern: {reason}"
            ))
        })
}

/// Whether `text` contains a match for `pattern`; a pattern that does not
/// compile matches nothing.
pub fn matches(pattern: &str, text: &str) -> bool {
    compile(pattern).is_ok_and(|compiled| compiled.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pattern_matches_anywhere_unless_anchored() {
        assert!(matches("[0-9]+", "order 42"));
        assert!(!matches("^[0-9]+$", "order 42"));
        assert!(matches("^[a-z]+@[a-z]+\\.[a-z]{2,}$", "ada@example.org"));
        assert!(!matches("^[a-z]+@[a-z]+\\.[a-z]{2,}$", "ada@example"));
    }

    #[test]
    fn an_unusable_pattern_is_refused_with_its_reason() {
        assert_eq!(
            compile("(").unwrap_err().reason,
            "MATCHES pattern \"(\" is not a valid pattern: unclosed group"
        );
        assert!(compile("").unwrap_err().reason.contains("cannot be empty"));
        let long = "a".repeat(PATTERN_LENGTH_LIMIT + 1);
        assert!(compile(&long).unwrap_err().reason.contains("limited to"));
        assert!(compile("\\w{1000}{1000}").is_err());
        assert!(!matches("(", "("));
    }
}
