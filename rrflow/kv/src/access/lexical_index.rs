//! Persistent BM25 postings maintained in the same transaction as the records
//! they index (E-03).
//!
//! A BM25 commit binding keeps one posting per distinct term of the bound text
//! field, the term's document frequency, and the index's document and token
//! totals, over the current records of its kind that have no end. A ranking
//! depends on every document it counts, so it holds at the head read stamp
//! from the valid time on at which exactly those records are visible. What
//! commits keep about the table says when that is
//! ([`TableStatistics::exact_from`](super::TableStatistics::exact_from)); an
//! index keeps no time of its own.

use super::super::keyspaces::{self, Space};
use super::reader::{checked_key, get_json, scan_space_bounded, AccessRead};
use crate::lexical::{analyze, bm25_contribution, Bm25Config, TermMatch};
use crate::{Error, Result};
use rrflow_core::{ProjectionId, RuntimeRecord, RuntimeRef, RuntimeValue, ScopeId};
use rrflow_tx::StorageTransaction;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Removable postings in one index; beyond this a rebuild is refused.
const MAX_INDEX_POSTINGS: usize = 10_000_000;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Posting {
    pub record: RuntimeRef,
    pub term_frequency: u32,
    pub document_tokens: u32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct IndexStatistics {
    /// Documents with postings.
    pub documents: u64,
    /// Tokens across those documents.
    pub tokens: u64,
}

/// What one document contributes: its distinct terms with frequencies.
struct Document {
    terms: BTreeMap<String, u32>,
    tokens: u32,
}

fn document(config: &Bm25Config, text: &str) -> Result<Document> {
    let mut terms = BTreeMap::<String, u32>::new();
    let mut tokens = 0_u32;
    for term in analyze(config, text) {
        tokens = tokens
            .checked_add(1)
            .ok_or_else(|| Error::IndexConstraint("BM25 document token count overflow".into()))?;
        *terms.entry(term).or_default() += 1;
    }
    Ok(Document { terms, tokens })
}

/// The text a record contributes. One with an end is not a document: it would
/// have to leave the totals the moment it ends, and no commit happens then.
fn indexed_text<'a>(record: &'a RuntimeRecord, field: &str) -> Option<&'a str> {
    match record.properties.get(field) {
        Some(RuntimeValue::String(text)) if record.valid_to.is_none() => Some(text),
        _ => None,
    }
}

/// The writes one batch of document changes makes to one index, gathered so
/// shared keys (document frequencies, totals) are read and written once.
pub(crate) struct LexicalChanges<'a> {
    scope: &'a ScopeId,
    index: &'a ProjectionId,
    config: &'a Bm25Config,
    field: &'a str,
    postings: BTreeMap<(String, RuntimeRef), Option<Posting>>,
    frequencies: BTreeMap<String, i64>,
    documents: i64,
    tokens: i64,
}

impl<'a> LexicalChanges<'a> {
    pub(crate) fn new(
        scope: &'a ScopeId,
        index: &'a ProjectionId,
        config: &'a Bm25Config,
        field: &'a str,
    ) -> Self {
        Self {
            scope,
            index,
            config,
            field,
            postings: BTreeMap::new(),
            frequencies: BTreeMap::new(),
            documents: 0,
            tokens: 0,
        }
    }

    /// Replaces what one record contributes: the copy before the change by the
    /// copy after it. A copy whose text did not change keeps its postings.
    pub(crate) fn replace(
        &mut self,
        before: Option<&RuntimeRecord>,
        after: Option<&RuntimeRecord>,
    ) -> Result<()> {
        let field = self.field;
        let text = |record: Option<&'_ RuntimeRecord>| {
            record.and_then(|record| indexed_text(record, field).map(str::to_owned))
        };
        let (old, new) = (text(before), text(after));
        if old == new {
            return Ok(());
        }
        if let (Some(record), Some(text)) = (before, old) {
            self.remove(&record.reference, &text)?;
        }
        if let (Some(record), Some(text)) = (after, new) {
            self.add(&record.reference, &text)?;
        }
        Ok(())
    }

    fn remove(&mut self, record: &RuntimeRef, text: &str) -> Result<()> {
        let document = document(self.config, text)?;
        self.documents -= 1;
        self.tokens -= i64::from(document.tokens);
        for term in document.terms.into_keys() {
            *self.frequencies.entry(term.clone()).or_default() -= 1;
            self.postings.insert((term, record.clone()), None);
        }
        Ok(())
    }

    fn add(&mut self, record: &RuntimeRef, text: &str) -> Result<()> {
        let document = document(self.config, text)?;
        self.documents += 1;
        self.tokens += i64::from(document.tokens);
        for (term, term_frequency) in document.terms {
            *self.frequencies.entry(term.clone()).or_default() += 1;
            self.postings.insert(
                (term, record.clone()),
                Some(Posting {
                    record: record.clone(),
                    term_frequency,
                    document_tokens: document.tokens,
                }),
            );
        }
        Ok(())
    }

    /// Writes the gathered changes: postings, the document frequency of every
    /// term they touch, and the index totals.
    pub(crate) fn write(
        self,
        reader: &(impl AccessRead + ?Sized),
        put: &mut dyn FnMut(Space, Vec<u8>, Option<Vec<u8>>) -> Result<()>,
    ) -> Result<()> {
        for ((term, reference), posting) in &self.postings {
            let key = keyspaces::runtime_term_posting_key(self.scope, self.index, term, reference);
            put(
                keyspaces::RUNTIME_TERM_POSTINGS,
                key,
                posting.as_ref().map(serde_json::to_vec).transpose()?,
            )?;
        }
        for (term, delta) in &self.frequencies {
            if *delta == 0 {
                continue;
            }
            let key = keyspaces::runtime_term_dictionary_key(self.scope, self.index, term);
            let current: u64 =
                get_json(reader, keyspaces::RUNTIME_TERM_DICTIONARY, &key)?.unwrap_or(0);
            let next = apply(current, *delta, "BM25 document frequency")?;
            put(
                keyspaces::RUNTIME_TERM_DICTIONARY,
                key,
                (next > 0).then(|| next.to_string().into_bytes()),
            )?;
        }
        if self.documents != 0 || self.tokens != 0 {
            let key = keyspaces::runtime_term_statistics_key(self.scope, self.index);
            let current: IndexStatistics =
                get_json(reader, keyspaces::RUNTIME_TERM_STATISTICS, &key)?.unwrap_or_default();
            let next = IndexStatistics {
                documents: apply(current.documents, self.documents, "BM25 document count")?,
                tokens: apply(current.tokens, self.tokens, "BM25 token count")?,
            };
            put(
                keyspaces::RUNTIME_TERM_STATISTICS,
                key,
                Some(serde_json::to_vec(&next)?),
            )?;
        }
        Ok(())
    }
}

fn apply(current: u64, delta: i64, what: &str) -> Result<u64> {
    let next = i128::from(current) + i128::from(delta);
    u64::try_from(next)
        .map_err(|_| Error::IndexConstraint(format!("{what} would leave its range ({next})")))
}

/// Removes every posting, frequency and total of one index.
pub(crate) fn clear(
    transaction: &mut dyn StorageTransaction<crate::Error>,
    scope: &ScopeId,
    index: &ProjectionId,
) -> Result<()> {
    for (space, prefix) in [
        (
            keyspaces::RUNTIME_TERM_POSTINGS,
            keyspaces::runtime_term_posting_prefix(scope, index, None),
        ),
        (
            keyspaces::RUNTIME_TERM_DICTIONARY,
            keyspaces::runtime_term_dictionary_prefix(scope, index),
        ),
    ] {
        let entries = scan_space_bounded(&*transaction, space, &prefix, MAX_INDEX_POSTINGS + 1)?;
        if entries.len() > MAX_INDEX_POSTINGS {
            return Err(Error::IndexConstraint(format!(
                "index {index} exceeds {MAX_INDEX_POSTINGS} removable postings"
            )));
        }
        for (key, _) in entries {
            transaction.delete(checked_key(space, &key)?)?;
        }
    }
    transaction.delete(checked_key(
        keyspaces::RUNTIME_TERM_STATISTICS,
        &keyspaces::runtime_term_statistics_key(scope, index),
    )?)
}

/// One scored document of a search.
#[derive(Debug, Clone, PartialEq)]
pub struct LexicalHit {
    pub record: RuntimeRef,
    pub score: f64,
    pub matched_terms: Vec<String>,
}

/// A search over current postings, or the reason it cannot be answered from
/// them.
#[derive(Debug, Clone, PartialEq)]
pub enum LexicalSearch {
    Hits {
        hits: Vec<LexicalHit>,
        /// Documents scored and admitted before the top-k cut.
        candidates: u64,
        /// Keys read: what commits kept about the table, and the index's
        /// totals, frequencies and postings.
        keys_read: u64,
        documents: u64,
    },
    /// The request needs history the current postings do not hold.
    NotApplicable(String),
}

/// One exact BM25 top-k request against one commit-time index.
#[derive(Debug, Clone, Copy)]
pub struct LexicalQuery<'a> {
    pub index: &'a ProjectionId,
    pub text: &'a str,
    /// Whether a document needs any of the query's terms or every one.
    pub terms: TermMatch,
    /// The valid time the ranking answers for.
    pub valid_at: u64,
    pub top_k: usize,
    /// Keys the search may read; reaching it refuses rather than rank partially.
    pub max_keys: u64,
}

/// Exact BM25 top-k over the current postings of one index, for a valid time
/// its caller found them to hold at. The request's `max_keys` bounds the keys
/// read; reaching it refuses the search rather than return a partial ranking.
pub(crate) fn search(
    reader: &(impl AccessRead + ?Sized),
    scope: &ScopeId,
    config: &Bm25Config,
    request: &LexicalQuery<'_>,
) -> Result<LexicalSearch> {
    let LexicalQuery {
        index,
        text: query,
        terms: term_match,
        valid_at: _,
        top_k,
        max_keys,
    } = *request;
    if top_k == 0 {
        return Err(Error::IndexConstraint(
            "BM25 top_k must be greater than zero".into(),
        ));
    }
    // What commits kept about the table, and the index's totals.
    let mut keys_read = 2_u64;
    let statistics: IndexStatistics = get_json(
        reader,
        keyspaces::RUNTIME_TERM_STATISTICS,
        &keyspaces::runtime_term_statistics_key(scope, index),
    )?
    .unwrap_or_default();
    let terms = analyze(config, query).into_iter().collect::<BTreeSet<_>>();
    let term_count = terms.len();
    if terms.is_empty() || statistics.documents == 0 {
        return Ok(LexicalSearch::Hits {
            hits: Vec::new(),
            candidates: 0,
            keys_read,
            documents: statistics.documents,
        });
    }
    let documents = statistics.documents as f64;
    let average = statistics.tokens as f64 / documents;
    let mut scores = BTreeMap::<RuntimeRef, (f64, Vec<String>)>::new();
    for term in terms {
        let frequency: u64 = get_json(
            reader,
            keyspaces::RUNTIME_TERM_DICTIONARY,
            &keyspaces::runtime_term_dictionary_key(scope, index, &term),
        )?
        .unwrap_or(0);
        keys_read += 1;
        if frequency == 0 {
            continue;
        }
        let remaining = max_keys.saturating_sub(keys_read);
        if frequency > remaining {
            return Err(Error::IndexConstraint(format!(
                "BM25 search over index {index} would read more than {max_keys} keys (term {term:?} has {frequency} postings)"
            )));
        }
        let prefix = keyspaces::runtime_term_posting_prefix(scope, index, Some(&term));
        let limit = usize::try_from(frequency + 1)
            .map_err(|_| Error::IndexConstraint("posting count exceeds usize".into()))?;
        let postings =
            scan_space_bounded(reader, keyspaces::RUNTIME_TERM_POSTINGS, &prefix, limit)?;
        keys_read += postings.len() as u64;
        if postings.len() as u64 != frequency {
            return Err(Error::IndexConstraint(format!(
                "index {index} term {term:?} has {} postings where its frequency is {frequency}",
                postings.len()
            )));
        }
        for (_, bytes) in postings {
            let posting: Posting = serde_json::from_slice(&bytes)?;
            let contribution = bm25_contribution(
                config,
                documents,
                frequency as f64,
                f64::from(posting.term_frequency),
                f64::from(posting.document_tokens),
                average,
            );
            let score = scores.entry(posting.record).or_default();
            score.0 += contribution;
            score.1.push(term.clone());
        }
    }
    // Narrowed before the top-k cut, so the cut keeps k admitted documents.
    scores.retain(|_, (_, matched_terms)| term_match.admits(matched_terms.len(), term_count));
    let candidates = scores.len() as u64;
    let mut hits = scores
        .into_iter()
        .map(|(record, (score, matched_terms))| LexicalHit {
            record,
            score,
            matched_terms,
        })
        .collect::<Vec<_>>();
    hits.sort_by(|left, right| {
        right
            .score
            .total_cmp(&left.score)
            .then_with(|| left.record.cmp(&right.record))
    });
    hits.truncate(top_k);
    Ok(LexicalSearch::Hits {
        hits,
        candidates,
        keys_read,
        documents: statistics.documents,
    })
}

/// The identities a scalar index lookup selected, or why current entries
/// cannot answer it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexLookup {
    Records {
        references: Vec<RuntimeRef>,
        /// Keys read: what commits kept about the table, and the index's
        /// entries.
        keys_read: u64,
    },
    NotApplicable(String),
}
