//! The doors a restore uses, and nothing else may.
//!
//! An ordinary writer goes through a transaction that validates its read stamp
//! against the store. A restore replays what an archive already proved: a
//! runtime commit with its original audit envelope, and the control journal
//! entry by entry. Those writes skip the read stamp, so they are reachable
//! only through [`RestoreTarget`], which a caller has to ask for by name.

use crate::access::runtime_state::{checked_key, get};
use crate::repository::prepare_control_batch;
use crate::{keyspaces, ControlTransition, Error, Result, RrflowKvStore, StorageEngine};
use rrflow_core::{digest, AuditEnvelope, RuntimeCommit, RuntimeCommitOutcome};
use rrflow_tx::Durability;

/// A store that is being rebuilt from an archive.
pub struct RestoreTarget<'a> {
    store: &'a RrflowKvStore,
}

impl RrflowKvStore {
    /// The replay doors of this store. Only a restore of an archive uses them.
    pub fn restore_target(&self) -> RestoreTarget<'_> {
        RestoreTarget { store: self }
    }
}

impl RestoreTarget<'_> {
    /// Replays one already-authenticated archived commit, keeping its audit
    /// envelope. The store still checks it against its digest chain.
    pub fn replay_runtime_commit(
        &self,
        commit: &RuntimeCommit,
        audit: &AuditEnvelope,
    ) -> Result<RuntimeCommitOutcome> {
        self.store.restore_runtime_commit(commit, audit)
    }

    /// Applies one archived control transition and the progress record that
    /// says so, in one transaction. `transition.expected` is ignored: the
    /// state the store holds is used, and it must have the digest the archive
    /// recorded before the entry. `Ok(false)` means it does not, and nothing
    /// was written. `progress` receives the sequence the entry was given.
    pub fn replay_control_transition(
        &self,
        mut transition: ControlTransition,
        before_sha256: Option<&str>,
        progress: impl FnOnce(u64) -> Result<Vec<u8>>,
    ) -> Result<bool> {
        let mut transaction = self.store.begin_transaction()?;
        let current = get(
            &*transaction,
            keyspaces::META,
            &keyspaces::control_record_key(&transition.key),
        )?;
        if current.as_deref().map(digest::sha256_hex).as_deref() != before_sha256 {
            return Ok(false);
        }
        transition.expected = current;
        let committed =
            prepare_control_batch(&mut *transaction, std::slice::from_ref(&transition))?;
        let sequence = committed
            .first()
            .map(|entry| entry.sequence)
            .ok_or_else(|| Error::Archive("control replay committed no entry".into()))?;
        transaction.put(progress_key()?, progress(sequence)?)?;
        transaction.commit(Durability::Authoritative)?;
        Ok(true)
    }

    /// Replaces the progress record of a control-journal replay.
    pub fn put_control_progress(&self, progress: Vec<u8>) -> Result<()> {
        let mut transaction = self.store.begin_transaction()?;
        transaction.put(progress_key()?, progress)?;
        transaction.commit(Durability::Authoritative)?;
        Ok(())
    }

    /// The progress record a control-journal replay left in this store.
    pub fn control_progress(&self) -> Result<Option<Vec<u8>>> {
        let transaction = self.store.begin_transaction()?;
        get(
            &*transaction,
            keyspaces::META,
            &keyspaces::control_restore_progress_key(),
        )
    }
}

fn progress_key() -> Result<Vec<u8>> {
    checked_key(keyspaces::META, &keyspaces::control_restore_progress_key())
}

/// The physical prefix every control-journal row is stored under, for a
/// reader that counts or inspects them.
pub fn control_journal_key_prefix() -> Result<Vec<u8>> {
    checked_key(keyspaces::META, &keyspaces::control_journal_prefix())
}
