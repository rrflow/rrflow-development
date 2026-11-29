# Claims resolve through one order on every read path

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/claim-resolution-one-order-20261129`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md), section 6 (review of 2026-11-28); [bi-temporal reasoning owner direction](../../../roadmap/bitemporal-reasoning-owner-direction-20261116.md).

## Change brief

Baseline: `main` at `edb5e62a8`. Current behavior: `claim_rows` in `rrflow/ql/src/execute/rows.rs` sorts a claim's versions by runtime log cursor, newest first, then calls `resolve_as_of`, which expects them newest valid time first. The core snapshot reducer (`rrflow/core/src/runtime/data_snapshot.rs`) sorts by valid time, then transaction time, then canonical bytes. The same rule was written twice and the two gave different answers. Target: one function owns the order; every reader calls it.

Failure oracle: a query of a claim disagrees with the core reducer for the same changes, valid time and cursor. Stop condition: the core reducer's answer would have to change. It did not.

Research decision: none. Trace and debugging decision: none.

## Traceability

| Was | Is |
|---|---|
| `resolve_snapshot_claims`, private to `rrflow/core/src/runtime/data_snapshot.rs` | `rrflow_core::temporal::resolve_claim_versions`, public, beside `resolve_as_of` |
| the cursor sort inside `claim_rows` | removed; `claim_rows` groups by subject and predicate and calls the function above |

Characterization: the core reducer's existing tests (`interval_sweep_matches_existing_bitemporal_snapshot_reducer` and the `rrflow-core` suite) and the two-axis query test `valid_time_and_known_at_are_stable_across_profiles_and_rrflow_kv_reopen` in `rrflow/ql/tests/query.rs`. New: `rrflow/ql/src/execute/rows/tests.rs`.

## Surfaced failures

Before the fix, two of the three new tests failed:

- `a_backdated_claim_does_not_displace_a_later_starting_claim`: a claim valid from 100 recorded at cursor 1, and a claim valid from 50 recorded at cursor 2. At valid time 300 the core reducer returns `ready` (valid from 100); the query returned `draft`.
- `the_newest_correction_wins_at_one_valid_time`: two corrections at valid time 100, the newer one (transaction time 200) recorded first. The query returned the older one.

`a_reader_at_an_earlier_cursor_does_not_see_a_later_correction` passed before and after.

## Other readers checked

`resolve_as_of` is also called by `ClaimReader::as_of` (`rrflow/core/src/temporal.rs`) and `rrflow/db/src/repository/claims.rs`. Both read from the claim keyspace, whose key orders versions by descending valid time and then descending transaction time, so they already used this order. Not changed.

## Size of `rrflow-core`

The function moved within `rrflow-core`, which may not grow. Its order is written as one sort key, `(Reverse((valid_from, tx_time)), canonical_bytes)`, the same order as the three comparisons it replaces. The crate is 3 lines smaller; `check_architecture.py --tighten` recorded 12,318.

## Verification (Windows, local)

- `cargo test -p rrflow-ql --lib execute::rows::tests`: 2 failed before the fix, 3 passed after.
- `cargo test -p rrflow-core -p rrflow-ql`: 182 passed, 0 failed, 24 targets.
- `cargo clippy -p rrflow-core -p rrflow-ql --all-targets -- -D warnings`, `cargo check --workspace --all-targets`, `cargo fmt --all --check`: clean.
- `check_architecture.py`, `check_code_shape.py`: OK.
- Not run locally: the suites of `rrd-engine`, `rrd-server` and the crates above them. The candidate gate runs them.

No roadmap status changed. No POA&M entry: the deficiency was found and closed in this package.
