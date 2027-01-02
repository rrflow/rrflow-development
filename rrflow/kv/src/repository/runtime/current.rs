//! Tables as they stand now: their current rows, and what commits keep about
//! them.

use super::*;
use crate::{CurrentRows, CurrentScan, CurrentTable, TableRecount, TableStatistics};
use std::collections::BTreeMap;

impl<'a> RuntimeRepository<'a> {
    /// Opens one pass over the current rows of a table. Refused as a conflict
    /// for a stamp behind the newest state, which is the only one the current
    /// copies describe.
    pub fn read_current(
        &self,
        read: &ReadStamp,
        scan: CurrentScan,
        budget: RuntimeReadBudget,
    ) -> Result<CurrentRows<'a>> {
        CurrentRows::open(self.storage.begin_transaction()?, read, scan, budget)
    }

    /// Reads authenticated versions like [`Self::read_versioned`] and, from
    /// the same transaction and budget, what commits kept about one table.
    /// Nothing is returned for the table when `read` is behind the newest
    /// state.
    pub fn read_versioned_with_table(
        &self,
        read: &ReadStamp,
        sources: &[RuntimeVersionedSource],
        table: &CurrentTable,
        budget: RuntimeReadBudget,
    ) -> Result<(RuntimeVersionedRead, Option<TableStatistics>)> {
        let transaction = self.storage.begin_transaction()?;
        crate::access::read_versioned_with_table(&*transaction, read, sources, table, budget)
    }

    /// The same with every table of the scope anything was ever written to.
    pub fn read_versioned_with_tables(
        &self,
        read: &ReadStamp,
        sources: &[RuntimeVersionedSource],
        budget: RuntimeReadBudget,
    ) -> Result<(
        RuntimeVersionedRead,
        Option<BTreeMap<CurrentTable, TableStatistics>>,
    )> {
        let transaction = self.storage.begin_transaction()?;
        crate::access::read_versioned_with_tables(&*transaction, read, sources, budget)
    }

    /// Every record table and relation kind anything was ever written to in
    /// `scope`, with what commits keep about it now.
    pub fn tables(&self, scope: &ScopeId) -> Result<BTreeMap<CurrentTable, TableStatistics>> {
        let transaction = self.storage.begin_transaction()?;
        crate::access::scope_table_statistics(&*transaction, scope)
    }

    /// Counts a table again from its authenticated versions and compares every
    /// current copy with them. Reads the whole history, so it is for a check
    /// an operator asks for.
    pub fn recount_table(&self, scope: &ScopeId, table: &CurrentTable) -> Result<TableRecount> {
        let transaction = self.storage.begin_transaction()?;
        let read = read_stamp_with(&*transaction, scope)?;
        crate::access::recount_table(&*transaction, &read, table)
    }
}
