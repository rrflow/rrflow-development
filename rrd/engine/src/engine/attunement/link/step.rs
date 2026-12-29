//! One Step's work under the writer: the relation table prepared, the part of
//! the difference one commit admits, and the commit with what was read checked
//! again.

use super::super::batch::{measure, publish, Batch};
use super::super::inventory::{Admit, Work, WriterFor};
use super::super::parse::{load_states, FileState};
use super::config::MAX_LINKS_PER_STEP;
use super::join::Link;
use super::records::{load_links, schema_mutation};
use super::*;
use std::collections::BTreeMap;

/// What a Step read with no writer held and derived its batch from.
pub(super) struct Derived<'a> {
    pub(super) states: &'a BTreeMap<String, FileState>,
    pub(super) stored: &'a BTreeMap<(String, String), Link>,
}

/// Under the writer, registers the relation table when the schema lacks it.
pub(super) fn prepare<'e>(
    engine: &'e RrdEngine,
    work: &Work<'_>,
    check: &dyn Fn() -> Result<()>,
    admit: Admit<'_, 'e>,
    scope: &ScopeId,
) -> Result<()> {
    let preparing = admit(WriterFor::LinkPrepare)?;
    check()?;
    let before_schema = engine.storage.runtime().read_stamp(scope)?;
    if let Some(schema) = schema_mutation(engine, scope, &before_schema)? {
        engine.storage.runtime().commit(&RuntimeCommit {
            scope: scope.clone(),
            at: elapsed_time(work.now, work.started)?,
            actor: format!("session:{}", work.session.as_str()),
            expected_cursor: before_schema.commit_cursor,
            mutations: vec![schema],
        })?;
    }
    drop(preparing);
    Ok(())
}

/// How many of the pending mutations this Step publishes: the longest prefix
/// the store admits in one commit.
pub(super) fn admitted(
    engine: &RrdEngine,
    work: &Work<'_>,
    check: &dyn Fn() -> Result<()>,
    scope: &ScopeId,
    pending: &[RuntimeMutation],
    summary_sha256: &str,
) -> Result<usize> {
    let budget = engine
        .engram_configuration
        .storage
        .transaction_admission_bytes;
    let mut take = pending.len().min(MAX_LINKS_PER_STEP);
    // Nothing to write is still a Step: it records that the links are current.
    while take > 0 {
        let batch = &pending[..take];
        let encoded = serde_json::to_vec(batch).map_err(contract)?.len() as u64;
        let measured = measure(
            engine,
            work,
            check,
            scope,
            Batch {
                phase: AttunementPhase::EntityLink,
                mutations: batch.to_vec(),
                finished: take == pending.len(),
                summary_sha256,
            },
        )?;
        if measured <= rrflow_kv::PHYSICAL_BATCH_PAYLOAD_BYTES && encoded <= budget {
            break;
        }
        if take == 1 {
            return Err(ServiceError::StorageAdmission(
                "one source link exceeds the store's commit bounds".into(),
            ));
        }
        take /= 2;
    }
    Ok(take)
}

/// Publishes the batch under the writer. What was read with no writer held is
/// checked again first: the request was not answered meanwhile, the job is the
/// one loaded, and the files' states and the stored links are as they were
/// read.
pub(super) fn commit<'e>(
    engine: &'e RrdEngine,
    work: &Work<'_>,
    check: &dyn Fn() -> Result<()>,
    admit: Admit<'_, 'e>,
    scope: &ScopeId,
    derived: Derived<'_>,
    batch: Batch<'_>,
) -> Result<AttunementControlResult> {
    let mut permit = admit(WriterFor::LinkCommit)?;
    check()?;
    if let Some(replay) = engine.attunement_replay(
        &work.receipt_key,
        &work.principal,
        &work.operation_sha256,
        &work.plan,
        &work.before.id,
    )? {
        return Ok(replay);
    }
    if engine.load_attunement(&work.before.id)?.0 != work.before_bytes {
        return Err(ServiceError::StorageConflict(
            "attunement job revision changed".into(),
        ));
    }
    let current = engine.storage.runtime().read_stamp(scope)?;
    let mut recheck = engine.engram_configuration.query.max_storage_keys;
    if load_states(engine, &current, &mut recheck)? != *derived.states
        || load_links(engine, &current, &mut recheck)? != *derived.stored
    {
        return Err(ServiceError::StorageConflict(
            "parsed source or its links changed while links were derived".into(),
        ));
    }
    permit.charge(
        &batch.mutations,
        engine
            .engram_configuration
            .storage
            .transaction_admission_bytes,
    )?;
    publish(engine, work, check, scope, batch)
}
