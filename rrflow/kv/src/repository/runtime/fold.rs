//! A fold: commits written in a store that forked from this one, admitted
//! here after everything this store wrote since.
//!
//! A worker writes in a store of its own, forked from this one at a commit.
//! Folding brings what it wrote back. The rule is the one a single late
//! writer already meets: a commit is admitted when nothing it writes was
//! written here after its read. For a fold the read is the fork, and the
//! fold's own earlier commits are not another writer's.

use super::*;
use crate::access::FoldRead;
use std::collections::BTreeSet;

/// One fold in progress. It holds no lock: the caller keeps other writers
/// away between [`Fold::check`] and the last [`Fold::apply`], or accepts that
/// a later commit of the fold is refused by what they wrote.
pub struct Fold<'a> {
    storage: &'a dyn StorageEngine,
    fork: ReadStamp,
    own: BTreeSet<u64>,
    schema_revision: Option<u64>,
}

impl<'a> RuntimeRepository<'a> {
    /// Begins a fold of commits written after `fork`, a read of this store
    /// that the other store started from. A stamp that is not this store's
    /// history is refused.
    pub fn fold(&self, fork: ReadStamp) -> Result<Fold<'a>> {
        let transaction = self.storage.begin_transaction()?;
        crate::access::runtime_state::validate_archived_read(&*transaction, &fork)?;
        Ok(Fold {
            storage: self.storage,
            schema_revision: fork.schema_revision,
            fork,
            own: BTreeSet::new(),
        })
    }
}

impl Fold<'_> {
    /// The commit as this store admits it: the same writes, read at the fork.
    pub fn rebased(&self, commit: &RuntimeCommit) -> Result<RuntimeCommit> {
        if commit.scope != self.fork.scope {
            return Err(Error::Archive(format!(
                "a fold of scope {} cannot take a commit of scope {}",
                self.fork.scope, commit.scope
            )));
        }
        Ok(RuntimeCommit {
            expected_cursor: self.fork.commit_cursor,
            ..commit.clone()
        })
    }

    /// Whether every one of `commits`, in order, would be admitted now.
    /// Nothing is written. The first refusal is returned with the place of
    /// the commit that met it.
    pub fn check(&self, commits: &[RuntimeCommit]) -> std::result::Result<(), (usize, Error)> {
        let at = |index: usize| move |error: Error| (index, error);
        let mut transaction = self.storage.begin_transaction().map_err(at(0))?;
        transaction.measure_only().map_err(at(0))?;
        let mut own = self.own.clone();
        let mut schema_revision = self.schema_revision;
        for (index, commit) in commits.iter().enumerate() {
            let outcome = self
                .stage(&mut *transaction, commit, &own, schema_revision)
                .map_err(at(index))?;
            own.extend(outcome.first_cursor..=outcome.last_cursor);
            schema_revision = read_stamp_with(&*transaction, &self.fork.scope)
                .map_err(at(index))?
                .schema_revision;
        }
        transaction
            .rollback()
            .map(|_| ())
            .map_err(at(commits.len()))
    }

    /// Admits one commit of the fold. `control` builds the control records
    /// that become visible with it or not at all, such as the fold's own
    /// progress; it is given the outcome the commit will have.
    pub fn apply<E: From<Error>>(
        &mut self,
        commit: &RuntimeCommit,
        control: impl FnOnce(&RuntimeCommitOutcome) -> std::result::Result<Vec<ControlTransition>, E>,
    ) -> std::result::Result<RuntimeCommitOutcome, E> {
        let mut transaction = self.storage.begin_transaction()?;
        let outcome = self.stage(&mut *transaction, commit, &self.own, self.schema_revision)?;
        let schema_revision = read_stamp_with(&*transaction, &self.fork.scope)?.schema_revision;
        let transitions = control(&outcome)?;
        if !transitions.is_empty() {
            super::super::control::prepare_control_batch(&mut *transaction, &transitions)?;
        }
        match transaction.commit(Durability::Authoritative) {
            Ok(_) => {
                self.own.extend(outcome.first_cursor..=outcome.last_cursor);
                self.schema_revision = schema_revision;
                Ok(outcome)
            }
            Err(Error::TransactionConflict { .. }) => Err(Error::RuntimeConflict {
                expected: self.fork.commit_cursor,
                actual: RuntimeRepository::new(self.storage).cursor()?,
            }
            .into()),
            Err(error) => Err(error.into()),
        }
    }

    /// Takes up a fold that was interrupted: the cursors it had written and
    /// the schema revision it had left, as its progress record kept them.
    pub fn resume(&mut self, own: impl IntoIterator<Item = u64>, schema_revision: Option<u64>) {
        self.own.extend(own);
        self.schema_revision = schema_revision;
    }

    /// The schema revision this fold expects at the head.
    pub fn schema_revision(&self) -> Option<u64> {
        self.schema_revision
    }

    fn stage(
        &self,
        transaction: &mut dyn rrflow_tx::StorageTransaction<Error>,
        commit: &RuntimeCommit,
        own: &BTreeSet<u64>,
        schema_revision: Option<u64>,
    ) -> Result<RuntimeCommitOutcome> {
        let rebased = self.rebased(commit)?;
        let plan = prepare_semantic_commit(
            &*transaction,
            &rebased,
            Some(&self.fork),
            None,
            None,
            Some(FoldRead {
                own,
                schema_revision,
            }),
        )?;
        plan.apply(transaction)
    }
}
