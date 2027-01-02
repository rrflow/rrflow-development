//! How much of a table one page of current copies reads.

/// The first page of a statement that may end before the table does.
pub(super) const FIRST_PAGE_COPIES: usize = 64;

/// The largest page. Pages double up to it, so a statement that ends early has
/// read at most about twice what it needed.
pub(super) const LARGEST_PAGE_COPIES: usize = 1_024;

/// A page holds at most one part in this many of a statement's memory budget,
/// judged by the average size of the table's copies.
pub(super) const PAGE_MEMORY_SHARE: usize = 8;
