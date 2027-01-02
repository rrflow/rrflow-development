# POAM-075 — commit-time BM25 changes are written but never applied

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-075`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

A code read at `de435238` on 2026-11-11 found the following:

- Every commit on a schema-bound lexical index writes an `IndexSourceDelta` (`rrflow/db/src/access/index.rs:538-560`).
- Its only reader is `index_source_deltas_since` (`rrflow/db/src/repository/runtime.rs:482`). Nothing outside `rrflow/db/tests/native_index_commit.rs` calls it.
- No path applies the deltas to persisted BM25 postings.
- An rrflowQL `MATCH` against a stale index rebuilds BM25 on every query (`rrflow/ql/src/execute.rs:1338-1360`).
- Context assembly builds its own BM25 index on every request (`rrd/engine/src/engine/context.rs:216`).

**Changed since.** Commits write BM25 postings, and `MATCH` reads them
(`rrflow/kv/src/access/lexical_index.rs`). Since 2027-01-01 an index answers
only from the valid time at which every one of its documents is visible, which
the table's kept times decide; before that a rebuilt index over a table with a
history could leave out a visible row. Context assembly still builds its own
ranking for a table without such an index.

## Impact

Lexical search is never incremental. Its cost grows with the corpus on every query. A tuned BM25 index cannot change what context assembly returns. This is concrete evidence for [POAM-005](poam-005.md).

## Owning gates

E-03 owns incremental BM25 postings at a declared source cursor.

Roadmap owner: [Gate E](../../roadmap/rrflow-1.0/gate-e.md).

## Closure evidence

Closed when committed deltas reach persisted postings at their source cursor, `MATCH` and context read those postings, and results equal a full rebuild across update, retire and reopen.
