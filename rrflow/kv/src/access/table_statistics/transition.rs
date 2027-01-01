//! What a commit does to the current copies of its records and relations.

use super::*;
use crate::access::reader::get;
use serde::de::DeserializeOwned;

/// Each record and each relation a commit writes or retires, with the copy it
/// had before. Every copy is read once, here.
pub(crate) struct CommitTransitions<'a> {
    pub(crate) records: BTreeMap<RuntimeRef, Transition<'a, RuntimeRecord>>,
    pub(crate) relations: BTreeMap<RuntimeRef, Transition<'a, RuntimeRelation>>,
}

/// One identity's current copy before a commit and its last change in it: a
/// commit may put a record and retire it, and only the last change is left.
#[derive(Debug)]
pub(crate) struct Transition<'a, T> {
    pub(crate) before: Option<T>,
    /// Bytes stored for `before`.
    pub(crate) before_bytes: u64,
    pub(crate) last: LastChange<'a, T>,
    pub(crate) source_cursor: u64,
    pub(crate) commit_ordinal: u64,
}

#[derive(Debug)]
pub(crate) enum LastChange<'a, T> {
    Written(&'a T),
    /// Retired from this valid time on.
    Retired(u64),
}

impl<'a, T> Transition<'a, T> {
    /// The current copy after the commit.
    pub(crate) fn after(&self) -> Option<&'a T> {
        match self.last {
            LastChange::Written(copy) => Some(copy),
            LastChange::Retired(_) => None,
        }
    }
}

impl<'a> CommitTransitions<'a> {
    pub(crate) fn read(
        reader: &(impl AccessRead + ?Sized),
        commit: &'a RuntimeCommit,
        starting_cursor: u64,
    ) -> Result<Self> {
        let mut transitions = Self {
            records: BTreeMap::new(),
            relations: BTreeMap::new(),
        };
        let records = keyspaces::RUNTIME_RECORDS;
        let relations = keyspaces::RUNTIME_RELATIONS;
        for (ordinal, mutation) in commit.mutations.iter().enumerate() {
            let ordinal = u64::try_from(ordinal)
                .map_err(|_| Error::Substrate("commit ordinal exceeds u64".into()))?;
            let position = Position {
                cursor: starting_cursor
                    .checked_add(ordinal)
                    .and_then(|cursor| cursor.checked_add(1))
                    .ok_or(Error::SequenceOverflow)?,
                ordinal,
            };
            match mutation {
                RuntimeMutation::Record { record } => apply(
                    &mut transitions.records,
                    &record.reference,
                    LastChange::Written(record),
                    position,
                    || stored_copy(reader, records, &commit.scope, &record.reference),
                )?,
                RuntimeMutation::Relation { relation } => apply(
                    &mut transitions.relations,
                    &relation.reference,
                    LastChange::Written(relation),
                    position,
                    || stored_copy(reader, relations, &commit.scope, &relation.reference),
                )?,
                RuntimeMutation::Retire { retirement } => {
                    let (reference, at) = (&retirement.reference, retirement.effective_at);
                    if retirement.model.is_record_like() {
                        apply(
                            &mut transitions.records,
                            reference,
                            LastChange::Retired(at),
                            position,
                            || stored_copy(reader, records, &commit.scope, reference),
                        )?;
                    } else if retirement.model == RuntimeLogicalModel::GraphRelation {
                        apply(
                            &mut transitions.relations,
                            reference,
                            LastChange::Retired(at),
                            position,
                            || stored_copy(reader, relations, &commit.scope, reference),
                        )?;
                    }
                }
                _ => {}
            }
        }
        Ok(transitions)
    }
}

/// Where a change stands: its cursor in the log and its place in the commit.
#[derive(Clone, Copy)]
struct Position {
    cursor: u64,
    ordinal: u64,
}

fn apply<'a, T>(
    transitions: &mut BTreeMap<RuntimeRef, Transition<'a, T>>,
    reference: &RuntimeRef,
    last: LastChange<'a, T>,
    position: Position,
    stored: impl FnOnce() -> Result<Option<(T, u64)>>,
) -> Result<()> {
    if let Some(transition) = transitions.get_mut(reference) {
        transition.last = last;
        transition.source_cursor = position.cursor;
        transition.commit_ordinal = position.ordinal;
        return Ok(());
    }
    let (before, before_bytes) = match stored()? {
        Some((copy, bytes)) => (Some(copy), bytes),
        None => (None, 0),
    };
    transitions.insert(
        reference.clone(),
        Transition {
            before,
            before_bytes,
            last,
            source_cursor: position.cursor,
            commit_ordinal: position.ordinal,
        },
    );
    Ok(())
}

/// The current copy of one identity and its stored length.
fn stored_copy<T: DeserializeOwned>(
    reader: &(impl AccessRead + ?Sized),
    copies: Space,
    scope: &ScopeId,
    reference: &RuntimeRef,
) -> Result<Option<(T, u64)>> {
    get(
        reader,
        copies,
        &keyspaces::runtime_identity_key(copies, scope, reference),
    )?
    .map(|bytes| Ok((serde_json::from_slice(&bytes)?, bytes.len() as u64)))
    .transpose()
}
