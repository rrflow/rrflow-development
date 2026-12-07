# rrflowMX measured beside SurrealMX in the capability coverage list

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/rrflowmx-coverage-20261205`

**Owner:** the rrflowMX section of [capability coverage](../../../reference/components/capability-coverage.md), second component after rrflowQL in the order the owner gave on 2026-12-05

**Starting revision:** branch `claude/project-thread-iuckna` at `3399e3e`.

## Why

- Owner, 2026-12-05: "rrflowMX is next and will ensure it has all of surrealMX and rrflowTX is our time".
- The coverage list's `rrflowmx` section was declared empty in the [list's first journal](capability-coverage-list-20261205.md).

## Change brief

- **Current behaviour:** no record says which SurrealMX capabilities rrflowMX has.
- **Target behaviour:** one row per SurrealMX capability, each with its status, proving test and closing increment, under the unchanged format; three planned increments (M1 key and range surface, M2 serializable isolation, M3 concurrency and options) declared so every missing row names what closes it.
- **Scope:** `docs/reference/components/capability-coverage.json` and `.md`; one characterization test in `rrflow/tx/src/mx/tests.rs` so the reverse-scan and existence rows rest on a test. No behaviour change.
- **Failure oracle:** `check_capability_coverage.py` fails a row whose proving test is gone; the new test fails when `scan_reverse` stops reversing (checked by mutation).
- **Research decision:** SurrealMX 1.3.0's README on docs.rs (https://docs.rs/crate/surrealmx/latest) for its feature list; its 0.19.0 `src/tx.rs` (https://docs.rs/crate/surrealmx/0.19.0/source/src/tx.rs) for the transaction methods, because the 1.3.0 README names only some of them. Reference only: nothing is copied, and no SurrealMX name enters code.
- **Trace and debugging decision:** none.
- **Stop conditions:** a row whose status no named test shows is recorded as partial or missing, never built.

## What the list says on 2026-12-05

rrflowMX against SurrealMX 1.3.0, 29 rows: 10 built, 3 partial, 16 missing, 0 rejected.

- **Built:** point read, existence, write, delete, ordered range scan, reads at an earlier version, atomic commit, rollback, reading a transaction's own writes, snapshot isolation with first-committer-wins.
- **Partial (M1):** reverse range reads (the whole range is read forward then reversed), paging (limit, no skip), point operations without a transaction (no exists or insert-if-absent form).
- **Missing:** insert-if-absent, conditional writes, batch reads, range counts, cursors, no-copy range visits, version history listing and savepoints (M1); serializable isolation (M2); a store without one global lock, version cleanup and options (M3); the commit log, snapshots, fsync modes and crash recovery (unassigned).

## Findings

- `RrflowMxStore` takes one `Mutex` for every read and every publish, and never removes a version: memory grows with every write (`rrflow/mx/src/store.rs`). SurrealMX's main claims are about the opposite: no global lock, and background version cleanup.
- The durability rows are left `unassigned`, not `rejected`. The 2026-11-26 crate table calls rrflowMX volatile working state and gives durability to rrflowLSM; the owner's 2026-12-05 words say rrflowMX will have all of SurrealMX. Both are recorded here and in the list; the owner decides.
- Isolation is fixed to snapshot isolation in `rrflow/tx/src/lib.rs`; the owner's "default rulings we can override" (2026-11-28) are not built, which is where serializable isolation (M2) belongs.

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-tx -p rrflow-mx` | 12 and 7 passed |
| Same, with `rows.reverse()` removed from `scan_reverse` | the new test fails |
| `python3 scripts/ci/check_capability_coverage.py`, `test_capability_coverage.py` | OK |
| `check_documentation.py`, `check_architecture.py`, `check_code_shape.py` | OK |
| `cargo clippy -p rrflow-tx --all-targets -- -D warnings` | no warnings |

## Not run

- No engine suite: no engine code changed.
