//! Reading a table through its current copies: page by page in the order of
//! its identities, and one identity's newest version with its proof.

use super::*;
use rrflow_core::{RuntimeRecord, RuntimeRelation, ScopeId};
use rrflow_tx::StorageTransaction;

/// The part of a table one pass reads, and the valid time it is read at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentScan {
    pub table: CurrentTable,
    pub lower: Bound<RuntimeId>,
    pub upper: Bound<RuntimeId>,
    pub valid_at: u64,
}

impl CurrentScan {
    fn whole_table(&self) -> bool {
        matches!(
            (&self.lower, &self.upper),
            (Bound::Unbounded, Bound::Unbounded)
        )
    }
}

/// One row of a table: a record or a relation.
#[derive(Debug, Clone, PartialEq)]
pub enum CurrentRow {
    Record(RuntimeRecord),
    Relation(RuntimeRelation),
}

impl CurrentRow {
    fn decode(table: &CurrentTable, bytes: &[u8]) -> Result<Self> {
        Ok(match table {
            CurrentTable::Records(_) => Self::Record(serde_json::from_slice(bytes)?),
            CurrentTable::Relations(_) => Self::Relation(serde_json::from_slice(bytes)?),
        })
    }

    pub fn reference(&self) -> &RuntimeRef {
        match self {
            Self::Record(record) => &record.reference,
            Self::Relation(relation) => &relation.reference,
        }
    }

    fn valid_from(&self) -> u64 {
        match self {
            Self::Record(record) => record.valid_from,
            Self::Relation(relation) => relation.valid_from,
        }
    }

    fn ended_by(&self, valid_at: u64) -> bool {
        let end = match self {
            Self::Record(record) => record.valid_to,
            Self::Relation(relation) => relation.valid_to,
        };
        end.is_some_and(|end| end <= valid_at)
    }

    /// Whether `change` is the version this copy was made from.
    fn is_version(&self, change: &RuntimeChange) -> bool {
        match (self, &change.mutation) {
            (Self::Record(copy), RuntimeMutation::Record { record }) => copy == record,
            (Self::Relation(copy), RuntimeMutation::Relation { relation }) => copy == relation,
            _ => false,
        }
    }

    /// The row a version left, or nothing for a retirement.
    fn of_version(change: RuntimeChange) -> Option<Self> {
        match change.mutation {
            RuntimeMutation::Record { record } => Some(Self::Record(record)),
            RuntimeMutation::Relation { relation } => Some(Self::Relation(relation)),
            _ => None,
        }
    }
}

const fn copies_path(table: &CurrentTable) -> RuntimeReadAccessPath {
    match table {
        CurrentTable::Records(_) => RuntimeReadAccessPath::CurrentRecords,
        CurrentTable::Relations(_) => RuntimeReadAccessPath::CurrentRelations,
    }
}

const fn versions_path(table: &CurrentTable) -> RuntimeReadAccessPath {
    match table {
        CurrentTable::Records(_) => RuntimeReadAccessPath::RecordVersions,
        CurrentTable::Relations(_) => RuntimeReadAccessPath::RelationVersions,
    }
}

/// The current copies describe the newest state, so a stamp behind it cannot
/// be answered from them.
pub(super) fn require_current_head(
    reader: &impl AccessRead,
    read: &ReadStamp,
    validation: &RuntimeReadValidation,
) -> Result<()> {
    if names_current_head(validation) {
        return Ok(());
    }
    Err(Error::RuntimeConflict {
        expected: read.commit_cursor,
        actual: read_sequence(reader, &keyspaces::runtime_cursor_key())?,
    })
}

/// One pass over a table's current copies in the order of its identities,
/// within one transaction and one key budget. The rows are what the copies
/// say. One that is returned to a caller is read again as
/// [`RuntimeVersionedSource::Current`], which proves it.
pub struct CurrentRows<'a> {
    reader: MeteredRead<Box<dyn StorageTransaction<Error> + 'a>>,
    stamp_validation: RuntimeReadValidation,
    read: ReadStamp,
    scan: CurrentScan,
    kept: TableStatistics,
    met_copies: u64,
    met_bytes: u64,
    /// Where the next page starts; `None` after the last one.
    next: Option<Vec<u8>>,
    end: Vec<u8>,
}

impl<'a> CurrentRows<'a> {
    pub(crate) fn open(
        transaction: Box<dyn StorageTransaction<Error> + 'a>,
        read: &ReadStamp,
        scan: CurrentScan,
        budget: RuntimeReadBudget,
    ) -> Result<Self> {
        budget.validate()?;
        let reader = MeteredRead::new(transaction, budget);
        let stamp_validation = reader.with_path(RuntimeReadAccessPath::ReadStamp, || {
            let validation = validate_read_stamp(&reader, read)?;
            require_current_head(&reader, read, &validation)?;
            Ok(validation)
        });
        let stamp_validation = reader.preserve_budget_error(stamp_validation)?;
        let kept = read_table_statistics(&reader, &read.scope, &scan.table)?;
        if scan.valid_at < kept.complete_from() {
            return Err(Error::Substrate(format!(
                "the current copies of {} do not decide what was visible at {}",
                scan.table.kind(),
                scan.valid_at
            )));
        }
        let (start, end) = identity_interval(
            scan.table.copies(),
            &read.scope,
            scan.table.kind(),
            &scan.lower,
            &scan.upper,
        )?;
        Ok(Self {
            reader,
            stamp_validation,
            read: read.clone(),
            scan,
            kept,
            met_copies: 0,
            met_bytes: 0,
            next: (start < end).then_some(start),
            end,
        })
    }

    /// What commits kept about the table this pass reads.
    pub fn kept(&self) -> &TableStatistics {
        &self.kept
    }

    /// The next rows visible at the scan's valid time, from at least one and
    /// at most `copies` copies at a time. Empty only after the last row.
    pub fn page(&mut self, copies: usize) -> Result<Vec<CurrentRow>> {
        let page = self.next_rows(copies.max(1));
        self.reader.preserve_budget_error(page)
    }

    /// The reads this pass made.
    pub fn finish(self) -> Result<RuntimeReadEvidence> {
        let evidence = self.reader.finish(self.stamp_validation)?;
        evidence.validate()?;
        Ok(evidence)
    }

    fn next_rows(&mut self, limit: usize) -> Result<Vec<CurrentRow>> {
        let mut rows = Vec::new();
        while rows.is_empty() {
            let Some(from) = self.next.take() else {
                break;
            };
            let copies = self.reader.with_path(copies_path(&self.scan.table), || {
                self.reader.scan_range(&from, &self.end, limit)
            })?;
            if copies.len() == limit {
                self.next = copies.last().map(|(key, _)| key_after(key));
            }
            for (key, bytes) in copies {
                self.met_copies = checked_add(self.met_copies, 1)?;
                self.met_bytes = checked_add(self.met_bytes, bytes.len() as u64)?;
                rows.extend(self.visible(&key, &bytes)?);
            }
            if self.next.is_none() {
                self.require_every_copy()?;
            }
        }
        Ok(rows)
    }

    /// The row one copy shows at the scan's valid time. A copy that starts
    /// later leaves the answer to the versions before it.
    fn visible(&self, key: &[u8], bytes: &[u8]) -> Result<Option<CurrentRow>> {
        let table = &self.scan.table;
        let row = CurrentRow::decode(table, bytes)?;
        if key != keyspaces::runtime_identity_key(table.copies(), &self.read.scope, row.reference())
        {
            return Err(Error::CurrentCopyMismatch(format!(
                "a current copy of {} does not match its key",
                table.kind()
            )));
        }
        let row = if row.valid_from() <= self.scan.valid_at {
            Some(row)
        } else {
            self.reader.with_path(versions_path(table), || {
                version_at(
                    &self.reader,
                    &self.read,
                    table,
                    row.reference(),
                    self.scan.valid_at,
                )
            })?
        };
        Ok(row.filter(|row| !row.ended_by(self.scan.valid_at)))
    }

    /// A pass over a whole table met the copies commits counted, or one is
    /// missing, left over or altered.
    fn require_every_copy(&self) -> Result<()> {
        if self.scan.whole_table()
            && (self.met_copies != self.kept.copies || self.met_bytes != self.kept.bytes)
        {
            return Err(Error::CurrentCopyMismatch(format!(
                "the current copies of {} are not the ones commits counted",
                self.scan.table.kind()
            )));
        }
        Ok(())
    }
}

/// Of the versions of one identity that have started by `valid_at`, the one
/// written last: it decides what was visible.
fn version_at(
    reader: &impl AccessRead,
    read: &ReadStamp,
    table: &CurrentTable,
    reference: &RuntimeRef,
    valid_at: u64,
) -> Result<Option<CurrentRow>> {
    let space = table.versions();
    let source = match table {
        CurrentTable::Records(kind) => RuntimeVersionedSource::Records {
            kind: Some(kind.clone()),
        },
        CurrentTable::Relations(kind) => RuntimeVersionedSource::Relations {
            kind: Some(kind.clone()),
        },
    };
    let start = keyspaces::runtime_version_key(space, &read.scope, reference, valid_at, u64::MAX);
    let end = end_of(&keyspaces::runtime_reference_prefix(
        space,
        &read.scope,
        reference,
    ))?;
    let mut newest: Option<RuntimeChange> = None;
    scan_in_batches(reader, start, &end, &mut |stored_key, bytes| {
        let change: RuntimeChange = serde_json::from_slice(&bytes)?;
        validate_version_entry(&source, read, &stored_key, &change)?;
        if newest
            .as_ref()
            .is_none_or(|newest| newest.cursor < change.cursor)
        {
            newest = Some(change);
        }
        Ok(())
    })?;
    Ok(newest.and_then(CurrentRow::of_version))
}

/// Selects what shows one identity at `valid_at`: its latest-starting version
/// when the current copy is that version and has started, otherwise its whole
/// history. The copy, or its absence, must agree with the identity's last
/// change, so an altered or outdated copy is refused and never returned.
pub(super) fn select_current(
    reader: &MeteredRead<impl AccessRead>,
    read: &ReadStamp,
    model: RuntimeLogicalModel,
    reference: &RuntimeRef,
    valid_at: u64,
    select: &mut dyn FnMut(&[u8], RuntimeChange) -> Result<()>,
) -> Result<()> {
    let table = CurrentTable::of(model, reference.kind.clone())
        .ok_or_else(|| Error::Substrate("only records and relations have current copies".into()))?;
    let copy = reader.with_path(copies_path(&table), || {
        stored_copy(reader, &read.scope, &table, reference)
    })?;
    let start = keyspaces::runtime_reference_prefix(table.versions(), &read.scope, reference);
    let end = end_of(&start)?;
    if let Some(copy) = copy.as_ref().filter(|copy| copy.valid_from() <= valid_at) {
        if let Some((key, bytes)) = reader.scan_range(&start, &end, 1)?.into_iter().next() {
            let change = serde_json::from_slice(&bytes)?;
            if copy.is_version(&change) {
                return select(&key, change);
            }
        }
    }
    let mut history = Vec::new();
    scan_in_batches(reader, start, &end, &mut |key, bytes| {
        history.push((key, serde_json::from_slice::<RuntimeChange>(&bytes)?));
        Ok(())
    })?;
    let last = history
        .iter()
        .map(|(_, change)| change)
        .max_by_key(|change| change.cursor);
    let agrees = match (&copy, last) {
        (Some(copy), Some(last)) => copy.is_version(last),
        (None, Some(last)) => matches!(last.mutation, RuntimeMutation::Retire { .. }),
        (Some(_), None) => false,
        (None, None) => true,
    };
    if !agrees {
        return Err(Error::CurrentCopyMismatch(format!(
            "the current copy of {}:{} is not its newest version",
            reference.kind, reference.id
        )));
    }
    history
        .into_iter()
        .try_for_each(|(key, change)| select(&key, change))
}

fn stored_copy(
    reader: &impl AccessRead,
    scope: &ScopeId,
    table: &CurrentTable,
    reference: &RuntimeRef,
) -> Result<Option<CurrentRow>> {
    let copies = table.copies();
    get(
        reader,
        copies,
        &keyspaces::runtime_identity_key(copies, scope, reference),
    )?
    .map(|bytes| CurrentRow::decode(table, &bytes))
    .transpose()
}
