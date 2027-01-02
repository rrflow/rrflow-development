//! Admission of writes whose begin snapshot precedes publication.
//!
//! A commit that names an older cursor is admitted when nothing it writes, and
//! nothing a value in it was computed from, was written after its read: first
//! committer wins on each identity, and writers of different identities do not
//! disturb each other. References, schema rules
//! and constraints are validated afterwards against the head, in the same
//! physical transaction, so integrity never depends on the older read.

use super::*;
use rrflow_core::RuntimeLogicalModel;

/// What a fold knows that a single reader does not: which commits at the head
/// are its own earlier ones, and the schema revision it left there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct FoldRead<'a> {
    /// Cursors this fold wrote after the fork. They are not another writer's.
    pub own: &'a BTreeSet<u64>,
    /// The schema revision the head must still have: the fork's, or the one
    /// this fold's last schema commit left.
    pub schema_revision: Option<u64>,
}

pub(super) fn validate_writes_behind_head(
    reader: &(impl AccessRead + ?Sized),
    commit: &RuntimeCommit,
    head_cursor: u64,
    live_read: Option<&ReadStamp>,
    archived_audit: Option<&AuditEnvelope>,
    function_receipts: Option<(&str, &[FunctionInvocationReceiptRecord])>,
    fold: Option<FoldRead<'_>>,
) -> Result<()> {
    let conflict = || Error::RuntimeConflict {
        expected: commit.expected_cursor,
        actual: head_cursor,
    };
    let read = live_read
        .or_else(|| archived_audit.and_then(|audit| audit.read.as_ref()))
        .ok_or_else(conflict)?;
    if read.scope != commit.scope
        || read.commit_cursor != commit.expected_cursor
        || read.commit_cursor > head_cursor
        || function_receipts.is_some_and(|(_, receipts)| !receipts.is_empty())
    {
        return Err(conflict());
    }

    // The identities that must still be as this writer read them: what it
    // writes, and what a value it writes was computed from. An event is an
    // appended fact with no identity to overwrite; a claim's identity is its
    // subject and predicate.
    // A schema replaces the registry this writer read: it is admitted because
    // the check below refuses it when another writer replaced the registry
    // first, and everything written since still met the registry it replaces,
    // exactly as what was written before the read did. An object needs the
    // head itself.
    let mut claims = BTreeSet::new();
    let mut targets = Vec::<RuntimeVersionedSource>::new();
    let mut as_read = |model: RuntimeLogicalModel, reference: &RuntimeRef| {
        // All record-like table models share the record identity range.
        let model = if model.is_record_like() {
            RuntimeLogicalModel::Document
        } else {
            model
        };
        let source = RuntimeVersionedSource::Identity {
            model,
            reference: reference.clone(),
        };
        if !targets.contains(&source) {
            targets.push(source);
        }
    };
    for mutation in &commit.mutations {
        match mutation {
            RuntimeMutation::Record { record } => {
                as_read(RuntimeLogicalModel::Document, &record.reference)
            }
            RuntimeMutation::Relation { relation } => {
                as_read(RuntimeLogicalModel::GraphRelation, &relation.reference)
            }
            RuntimeMutation::Vector { vector } => {
                as_read(RuntimeLogicalModel::Vector, &vector.reference);
                // A vector with a provenance was computed from what its
                // subject held. One that was supplied as it is depends on
                // nothing the subject says.
                if vector.provenance.is_some() {
                    as_read(RuntimeLogicalModel::Document, &vector.subject);
                }
            }
            RuntimeMutation::SeriesSample { sample } => {
                as_read(RuntimeLogicalModel::TimeSeries, &sample.reference)
            }
            RuntimeMutation::Geo { geo } => as_read(RuntimeLogicalModel::Geo, &geo.reference),
            RuntimeMutation::Retire { retirement } => {
                as_read(retirement.model, &retirement.reference)
            }
            RuntimeMutation::Claim { claim } => {
                claims.insert((claim.predicate.clone(), claim.subject.clone()));
            }
            RuntimeMutation::Event { .. } => {}
            RuntimeMutation::Schema { .. } => {}
            RuntimeMutation::Object { .. } => return Err(conflict()),
        }
    }
    let head = read_stamp_with(reader, &commit.scope)?;
    // Logical archives preserve the source catalogue stamp in the audit;
    // only a live publication has the originating control catalogue available.
    // A fold's commits were written against another store's catalogue; here
    // their effects are planned against this one, as an archive's are.
    let expected_schema = fold.map_or(read.schema_revision, |fold| fold.schema_revision);
    if head.schema_revision != expected_schema
        || (fold.is_none() && live_read.is_some() && head.catalog_revision != read.catalog_revision)
    {
        return Err(conflict());
    }
    let written_by_another = |cursor: u64| {
        cursor > read.commit_cursor && !fold.is_some_and(|fold| fold.own.contains(&cursor))
    };
    if archived_audit.is_some() {
        super::super::runtime_state::validate_archived_read(reader, read)?;
    }
    for (predicate, subject) in &claims {
        let prefix = keyspaces::runtime_claim_subject_prefix(&commit.scope, predicate, subject);
        for (_, bytes) in
            super::super::reader::scan_space(reader, keyspaces::RUNTIME_CLAIM_VERSIONS, &prefix)?
        {
            let change: RuntimeChange = serde_json::from_slice(&bytes)?;
            if written_by_another(change.cursor) {
                return Err(conflict());
            }
        }
    }
    // Compare commit coordinates across all valid times, tombstones included.
    if targets.is_empty() {
        return Ok(());
    }
    let versions = read_versioned(
        reader,
        &head,
        &targets,
        RuntimeReadBudget::authenticated_history_integrity(head_cursor)?,
    )?;
    if versions
        .changes
        .iter()
        .any(|change| written_by_another(change.cursor))
    {
        return Err(conflict());
    }
    Ok(())
}
