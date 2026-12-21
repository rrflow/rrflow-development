//! A worker's store folded into the store it forked from.
//!
//! A worker writes in a store of its own, so that it never waits for another
//! writer. Its store starts as a copy of a first store at one commit: the
//! fork, recorded in the worker by [`record_fork`]. [`fold`] brings what the
//! worker wrote since back into the first store, after everything that store
//! wrote meanwhile, when the two did not write the same thing. When they did,
//! nothing is written and the refusal says which of the worker's commits met
//! it.

use crate::archive::runtime_commits;
use rrflow_core::{digest, ReadStamp, RuntimeCommit, RuntimeMutation, ScopeId};
use rrflow_kv::{ControlTransition, Error, Fold, Repositories, Result, StorageEngine};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const FOLD_FORMAT_VERSION: u16 = 1;
/// In a worker's store: where it forked from.
pub const FORK_KEY: &str = "server/state/fold/fork";
/// In the first store: how far the fold of one worker has come.
const PROGRESS_PREFIX: &str = "server/state/fold/worker/";
const ACTOR: &str = "rrflow:fold";

/// Where a worker's store forked from: the first store's read of every scope
/// at that commit, and how many claims it held.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForkRecord {
    pub format_version: u16,
    /// The worker's name: letters, digits, `-` and `_`.
    pub worker: String,
    pub cursor: u64,
    pub claim_sequence: u64,
    pub reads: Vec<ReadStamp>,
    pub forked_at_unix_ms: u64,
}

/// How far the fold of one worker has come, kept in the first store and
/// replaced in the same transaction as each commit it admits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldProgress {
    pub format_version: u16,
    pub worker: String,
    /// The fork this progress belongs to.
    pub fork_sha256: String,
    /// The worker's cursor through which its commits are here.
    pub worker_cursor: u64,
    /// The cursor ranges here that this fold wrote.
    pub written: Vec<(u64, u64)>,
    /// The schema revision the fold left in each scope it wrote.
    pub schema_revisions: BTreeMap<String, Option<u64>>,
    pub commits: u64,
    pub mutations: u64,
}

/// What a fold did, or would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FoldReport {
    pub worker: String,
    pub fork_cursor: u64,
    /// The worker's cursor the fold reaches.
    pub worker_cursor: u64,
    /// Commits and mutations admitted by this call.
    pub commits: u64,
    pub mutations: u64,
    /// Commits a fold of the same fork had already admitted.
    pub already_folded: u64,
    /// The first store's cursor before and after.
    pub cursor_before: u64,
    pub cursor_after: u64,
}

/// Why a fold was refused. Nothing was written.
#[derive(Debug)]
pub enum FoldRefusal {
    /// The worker's commit at this cursor of its own store writes something
    /// the first store wrote since the fork, or no longer fits what it holds.
    Conflict {
        worker_cursor: u64,
        scope: ScopeId,
        actor: String,
        error: Error,
    },
    /// The fold cannot carry this.
    Unsupported(String),
    Store(Error),
}

impl std::fmt::Display for FoldRefusal {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Conflict {
                worker_cursor,
                scope,
                actor,
                error,
            } => write!(
                formatter,
                "the worker's commit at its cursor {worker_cursor} ({actor}, {scope}) cannot be folded: {error}"
            ),
            Self::Unsupported(reason) => write!(formatter, "the fold cannot carry this: {reason}"),
            Self::Store(error) => write!(formatter, "{error}"),
        }
    }
}

impl std::error::Error for FoldRefusal {}

impl From<Error> for FoldRefusal {
    fn from(error: Error) -> Self {
        Self::Store(error)
    }
}

fn valid_worker(worker: &str) -> Result<()> {
    if worker.is_empty()
        || worker.len() > 64
        || !worker
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(Error::Archive(
            "a worker's name is 1 to 64 letters, digits, - or _".into(),
        ));
    }
    Ok(())
}

fn transition(key: String, expected: Option<Vec<u8>>, value: &[u8], at: u64) -> ControlTransition {
    let id = digest::sha256_hex(value);
    ControlTransition {
        key,
        expected,
        replacement: Some(value.to_vec()),
        at,
        actor: ACTOR.into(),
        action: "fold".into(),
        request_id: format!("fold:{}", &id[..32]),
        operation_id: format!("fold:{}", &id[..32]),
    }
}

/// Records, in a store that was just made as a copy of `first` at its head,
/// that it is `worker`'s and where it forked. `scopes` are the scopes the
/// worker may write.
pub fn record_fork(
    first: &impl StorageEngine,
    copy: &impl StorageEngine,
    worker: &str,
    scopes: &[ScopeId],
    at: u64,
) -> Result<ForkRecord> {
    valid_worker(worker)?;
    let cursor = first.runtime().cursor()?;
    if copy.runtime().cursor()? != cursor {
        return Err(Error::Archive(
            "a fork is recorded in a copy at the first store's head".into(),
        ));
    }
    let mut reads = Vec::with_capacity(scopes.len());
    for scope in scopes {
        let read = first.runtime().read_stamp(scope)?;
        // The same history. The catalogue revision of a copy made by a
        // restore is its own, and a fold does not compare it.
        let theirs = copy.runtime().read_stamp(scope)?;
        if (
            theirs.commit_cursor,
            &theirs.head_digest,
            &theirs.accumulator_root,
        ) != (
            read.commit_cursor,
            &read.head_digest,
            &read.accumulator_root,
        ) || theirs.schema_revision != read.schema_revision
        {
            return Err(Error::Archive(format!(
                "the copy does not hold the first store's history of {scope}"
            )));
        }
        reads.push(read);
    }
    let record = ForkRecord {
        format_version: FOLD_FORMAT_VERSION,
        worker: worker.to_owned(),
        cursor,
        claim_sequence: first.claims().sequence()?,
        reads,
        forked_at_unix_ms: at,
    };
    if copy.control().get(FORK_KEY)?.is_some() {
        return Err(Error::Archive("this store already records a fork".into()));
    }
    let bytes = serde_json::to_vec(&record)?;
    copy.control()
        .commit(&transition(FORK_KEY.into(), None, &bytes, at))?;
    Ok(record)
}

/// The fork a worker's store records, if it is one.
pub fn fork_of(worker: &impl StorageEngine) -> Result<Option<ForkRecord>> {
    worker
        .control()
        .get(FORK_KEY)?
        .map(|bytes| {
            let record: ForkRecord = serde_json::from_slice(&bytes)?;
            if record.format_version != FOLD_FORMAT_VERSION {
                return Err(Error::Archive("unsupported fork record".into()));
            }
            Ok(record)
        })
        .transpose()
}

/// How far the fold of `worker` into `first` has come.
pub fn fold_progress(first: &impl StorageEngine, worker: &str) -> Result<Option<FoldProgress>> {
    valid_worker(worker)?;
    first
        .control()
        .get(&format!("{PROGRESS_PREFIX}{worker}"))?
        .map(|bytes| Ok(serde_json::from_slice(&bytes)?))
        .transpose()
}

struct Pending {
    worker_cursor: u64,
    commit: RuntimeCommit,
}

/// Whether the worker's commits since its fork, or since the last fold of it,
/// would be admitted now. Nothing is written.
pub fn check_fold(
    worker: &impl StorageEngine,
    first: &impl StorageEngine,
) -> std::result::Result<FoldReport, FoldRefusal> {
    run(worker, first, None)
}

/// Folds the worker's commits since its fork, or since the last fold of it,
/// into `first`. The caller keeps other writers of `first` away meanwhile.
/// Everything is checked before anything is written; an interrupted fold is
/// finished by calling this again.
pub fn fold(
    worker: &impl StorageEngine,
    first: &impl StorageEngine,
    at: u64,
) -> std::result::Result<FoldReport, FoldRefusal> {
    run(worker, first, Some(at))
}

fn run(
    worker: &impl StorageEngine,
    first: &impl StorageEngine,
    apply_at: Option<u64>,
) -> std::result::Result<FoldReport, FoldRefusal> {
    let fork = fork_of(worker)?
        .ok_or_else(|| FoldRefusal::Unsupported("the store records no fork".into()))?;
    let fork_bytes = serde_json::to_vec(&fork).map_err(Error::from)?;
    let fork_sha256 = digest::sha256_hex(&fork_bytes);
    let key = format!("{PROGRESS_PREFIX}{}", fork.worker);
    let stored = first.control().get(&key)?;
    let mut progress = match &stored {
        Some(bytes) => {
            let progress: FoldProgress = serde_json::from_slice(bytes).map_err(Error::from)?;
            if progress.fork_sha256 != fork_sha256 {
                return Err(FoldRefusal::Unsupported(format!(
                    "another fork of a worker named {} was folded here",
                    fork.worker
                )));
            }
            progress
        }
        None => FoldProgress {
            format_version: FOLD_FORMAT_VERSION,
            worker: fork.worker.clone(),
            fork_sha256,
            worker_cursor: fork.cursor,
            written: Vec::new(),
            schema_revisions: BTreeMap::new(),
            commits: 0,
            mutations: 0,
        },
    };
    let already_folded = progress.commits;

    // The worker's commits after what is already here, and proof that it
    // wrote nothing the fold does not carry.
    let mut pending = Vec::new();
    let mut claims_in_commits = 0_u64;
    runtime_commits(worker, |last_cursor, commit| {
        if last_cursor <= fork.cursor {
            return Ok(());
        }
        claims_in_commits += commit
            .mutations
            .iter()
            .filter(|mutation| matches!(mutation, RuntimeMutation::Claim { .. }))
            .count() as u64;
        if last_cursor > progress.worker_cursor {
            pending.push(Pending {
                worker_cursor: last_cursor,
                commit,
            });
        }
        Ok(())
    })?;
    let standalone = worker
        .claims()
        .sequence()?
        .saturating_sub(fork.claim_sequence)
        .saturating_sub(claims_in_commits);
    if standalone != 0 {
        return Err(FoldRefusal::Unsupported(format!(
            "the worker appended {standalone} claims outside a commit"
        )));
    }

    let cursor_before = first.runtime().cursor()?;
    let mut folds = BTreeMap::<ScopeId, Fold<'_>>::new();
    let written = |progress: &FoldProgress| {
        progress
            .written
            .iter()
            .flat_map(|(from, to)| *from..=*to)
            .collect::<Vec<_>>()
    };
    for read in &fork.reads {
        let mut fold = first.runtime().fold(read.clone())?;
        let schema = progress
            .schema_revisions
            .get(read.scope.as_str())
            .copied()
            .unwrap_or(read.schema_revision);
        fold.resume(written(&progress), schema);
        folds.insert(read.scope.clone(), fold);
    }
    for item in &pending {
        if !folds.contains_key(&item.commit.scope) {
            return Err(FoldRefusal::Unsupported(format!(
                "the worker wrote scope {}, which its fork does not name",
                item.commit.scope
            )));
        }
    }

    // Everything, in order, before anything: commits of one scope are staged
    // together, so a later one sees the earlier ones.
    let conflict = |item: &Pending, error: Error| FoldRefusal::Conflict {
        worker_cursor: item.worker_cursor,
        scope: item.commit.scope.clone(),
        actor: item.commit.actor.clone(),
        error,
    };
    for (scope, fold) in &folds {
        let (items, commits): (Vec<&Pending>, Vec<RuntimeCommit>) = pending
            .iter()
            .filter(|item| &item.commit.scope == scope)
            .map(|item| (item, item.commit.clone()))
            .unzip();
        fold.check(&commits)
            .map_err(|(place, error)| match items.get(place) {
                Some(item) => conflict(item, error),
                None => FoldRefusal::Store(error),
            })?;
    }

    let mut report = FoldReport {
        worker: fork.worker.clone(),
        fork_cursor: fork.cursor,
        worker_cursor: pending
            .last()
            .map_or(progress.worker_cursor, |item| item.worker_cursor),
        commits: pending.len() as u64,
        mutations: pending
            .iter()
            .map(|item| item.commit.mutations.len() as u64)
            .sum(),
        already_folded,
        cursor_before,
        cursor_after: cursor_before,
    };
    let Some(at) = apply_at else {
        return Ok(report);
    };

    let mut expected = stored;
    for item in &pending {
        let scope = item.commit.scope.clone();
        let fold = folds.get_mut(&scope).expect("checked above");
        let schema_before = fold.schema_revision();
        let mut next = progress.clone();
        let mut bytes = Vec::new();
        let outcome = fold
            .apply(&item.commit, |outcome| {
                next.worker_cursor = item.worker_cursor;
                match next.written.last_mut() {
                    Some((_, to)) if *to + 1 == outcome.first_cursor => *to = outcome.last_cursor,
                    _ => next
                        .written
                        .push((outcome.first_cursor, outcome.last_cursor)),
                }
                next.commits += 1;
                next.mutations += item.commit.mutations.len() as u64;
                // A schema commit leaves the revision it carries.
                let schema = item
                    .commit
                    .mutations
                    .iter()
                    .rev()
                    .find_map(|mutation| match mutation {
                        RuntimeMutation::Schema { registry } => Some(Some(registry.revision)),
                        _ => None,
                    })
                    .unwrap_or(schema_before);
                next.schema_revisions
                    .insert(scope.as_str().to_owned(), schema);
                bytes = serde_json::to_vec(&next)?;
                Ok::<_, Error>(vec![transition(key.clone(), expected.clone(), &bytes, at)])
            })
            .map_err(|error| conflict(item, error))?;
        for (other, fold) in &mut folds {
            if other != &scope {
                let schema = fold.schema_revision();
                fold.resume(outcome.first_cursor..=outcome.last_cursor, schema);
            }
        }
        expected = Some(bytes);
        progress = next;
        report.cursor_after = outcome.last_cursor;
    }
    Ok(report)
}
