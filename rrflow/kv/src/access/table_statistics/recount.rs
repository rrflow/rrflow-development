//! Counting a table again from its authenticated versions, to check what
//! commits kept about it and the copies it is read from.

use super::*;
use crate::access::versioned_read::{key_after, visit_versions, RuntimeVersionedSource};
use crate::key_codec::{prefix_end, KeyCodec};
use rrflow_core::{ReadStamp, RuntimeChange};
use std::collections::VecDeque;

/// Copies one page of the check holds.
const RECOUNT_PAGE_COPIES: usize = 1024;

/// What commits kept about one table beside what its versions say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRecount {
    pub table: CurrentTable,
    pub kept: TableStatistics,
    /// Counted from the versions; its three times are the smallest that hold.
    pub counted: TableStatistics,
    /// Identities whose current copy is not their newest version: altered,
    /// missing, or left over.
    pub differing: u64,
    pub first_differing: Option<RuntimeRef>,
}

impl TableRecount {
    /// Whether every copy is its identity's newest version, the numbers are
    /// equal, and no kept time is too small.
    pub fn agrees(&self) -> bool {
        let Self { kept, counted, .. } = self;
        self.differing == 0
            && kept.rows == counted.rows
            && kept.copies == counted.copies
            && kept.bytes == counted.bytes
            && kept.changed_at == counted.changed_at
            && kept.newest_start >= counted.newest_start
            && kept.newest_end >= counted.newest_end
            && kept.newest_retirement >= counted.newest_retirement
    }
}

/// Reads every version of `table` and every current copy, a page of each at a
/// time.
pub(crate) fn recount_table(
    reader: &(impl AccessRead + ?Sized),
    read: &ReadStamp,
    table: &CurrentTable,
) -> Result<TableRecount> {
    let source = match table {
        CurrentTable::Records(kind) => RuntimeVersionedSource::Records {
            kind: Some(kind.clone()),
        },
        CurrentTable::Relations(kind) => RuntimeVersionedSource::Relations {
            kind: Some(kind.clone()),
        },
    };
    let mut counting = Counting {
        copies: StoredCopies::of(reader, &read.scope, table)?,
        newest: None,
        recount: TableRecount {
            table: table.clone(),
            kept: table_statistics(reader, &read.scope, table)?,
            counted: TableStatistics::default(),
            differing: 0,
            first_differing: None,
        },
    };
    visit_versions(reader, read, &source, &mut |change| {
        counting.version(change)
    })?;
    counting.finish()
}

/// Versions arrive identity by identity, in the order of the copies' keys.
struct Counting<'a, R: AccessRead + ?Sized> {
    copies: StoredCopies<'a, R>,
    /// The newest change seen so far of the identity being read.
    newest: Option<RuntimeChange>,
    recount: TableRecount,
}

impl<R: AccessRead + ?Sized> Counting<'_, R> {
    fn version(&mut self, change: RuntimeChange) -> Result<()> {
        let counted = &mut self.recount.counted;
        counted.changed_at = counted.changed_at.max(change.cursor);
        if let Some(newest) = self.newest.take() {
            if reference(&newest)? == reference(&change)? {
                self.newest = Some(if newest.cursor > change.cursor {
                    newest
                } else {
                    change
                });
                return Ok(());
            }
            self.identity(newest)?;
        }
        self.newest = Some(change);
        Ok(())
    }

    /// Counts one identity by its newest change and compares its copy.
    fn identity(&mut self, newest: RuntimeChange) -> Result<()> {
        let counted = &mut self.recount.counted;
        let expected = match &newest.mutation {
            RuntimeMutation::Record { record } => {
                let bytes = serde_json::to_vec(record)?;
                counted.add(record.held(bytes.len() as u64))?;
                Some(bytes)
            }
            RuntimeMutation::Relation { relation } => {
                let bytes = serde_json::to_vec(relation)?;
                counted.add(relation.held(bytes.len() as u64))?;
                Some(bytes)
            }
            RuntimeMutation::Retire { retirement } => {
                counted.newest_retirement = counted.newest_retirement.max(retirement.effective_at);
                None
            }
            _ => return Err(foreign_version()),
        };
        let reference = reference(&newest)?;
        let key = self.copies.key(reference);
        while let Some((left_over, _)) = self.copies.before(&key)? {
            self.differs(&left_over)?;
        }
        if self.copies.take(&key)? != expected {
            self.differs(&key)?;
        }
        Ok(())
    }

    fn differs(&mut self, key: &[u8]) -> Result<()> {
        self.recount.differing = add(self.recount.differing, 1)?;
        if self.recount.first_differing.is_none() {
            let (_, reference) =
                keyspaces::parse_runtime_identity_key(KeyCodec, self.copies.space, key)?;
            self.recount.first_differing = Some(reference);
        }
        Ok(())
    }

    fn finish(mut self) -> Result<TableRecount> {
        if let Some(newest) = self.newest.take() {
            self.identity(newest)?;
        }
        while let Some((left_over, _)) = self.copies.next()? {
            self.differs(&left_over)?;
        }
        Ok(self.recount)
    }
}

fn reference(change: &RuntimeChange) -> Result<&RuntimeRef> {
    match &change.mutation {
        RuntimeMutation::Record { record } => Ok(&record.reference),
        RuntimeMutation::Relation { relation } => Ok(&relation.reference),
        RuntimeMutation::Retire { retirement } => Ok(&retirement.reference),
        _ => Err(foreign_version()),
    }
}

fn foreign_version() -> Error {
    Error::Substrate("a table's history holds a version of something else".into())
}

/// The stored current copies of one table in key order.
struct StoredCopies<'a, R: AccessRead + ?Sized> {
    reader: &'a R,
    scope: &'a ScopeId,
    space: Space,
    end: Vec<u8>,
    page: VecDeque<(Vec<u8>, Vec<u8>)>,
    /// Where the next page starts; `None` after the last one.
    next: Option<Vec<u8>>,
}

impl<'a, R: AccessRead + ?Sized> StoredCopies<'a, R> {
    fn of(reader: &'a R, scope: &'a ScopeId, table: &CurrentTable) -> Result<Self> {
        let space = table.copies();
        let start = keyspaces::runtime_kind_prefix(space, scope, table.kind());
        let end = prefix_end(&start)
            .ok_or_else(|| Error::Substrate("a table's key range has no upper bound".into()))?;
        Ok(Self {
            reader,
            scope,
            space,
            end,
            page: VecDeque::new(),
            next: Some(start),
        })
    }

    fn key(&self, reference: &RuntimeRef) -> Vec<u8> {
        keyspaces::runtime_identity_key(self.space, self.scope, reference)
    }

    fn peek(&mut self) -> Result<Option<&[u8]>> {
        if self.page.is_empty() {
            if let Some(from) = self.next.take() {
                let page = self
                    .reader
                    .scan_range(&from, &self.end, RECOUNT_PAGE_COPIES)?;
                if page.len() == RECOUNT_PAGE_COPIES {
                    self.next = page.last().map(|(key, _)| key_after(key));
                }
                self.page = page.into();
            }
        }
        Ok(self.page.front().map(|(key, _)| key.as_slice()))
    }

    fn next(&mut self) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
        self.peek()?;
        Ok(self.page.pop_front())
    }

    /// The next copy when its key comes before `key`.
    fn before(&mut self, key: &[u8]) -> Result<Option<(Vec<u8>, Vec<u8>)>> {
        match self.peek()? {
            Some(held) if held < key => self.next(),
            _ => Ok(None),
        }
    }

    /// The bytes held under `key` when it is the next copy.
    fn take(&mut self, key: &[u8]) -> Result<Option<Vec<u8>>> {
        match self.peek()? {
            Some(held) if held == key => Ok(self.next()?.map(|(_, bytes)| bytes)),
            _ => Ok(None),
        }
    }
}
