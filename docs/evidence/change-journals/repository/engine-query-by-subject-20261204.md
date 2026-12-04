# The engine's query module split by subject

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/engine-query-by-subject-20261204`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), the message of 2026-12-04; the [framework](../../../architecture/code-structure-and-conventions.md), section 1.3

**Starting revision:** `main` at `9fecfafd0`.

## Change brief

- **Outcome:** the owner, 2026-12-04: "on tool hits you then need to read the filesa nd get them properly refractored for properly grouped logic and taxonomy. Separation of duties". `rrd/engine/src/engine/query.rs` is in the path of the namespace work (it checks a request's scope against `instance:<id>` twice) and held two subjects in 768 lines.
- **Current behavior:** one file: running a query and polling a live one (lines 1 to 277 and 472 to 575), and the query index catalogue with the lowering of a public index definition (lines 278 to 470 and 577 to 768).
- **Target behavior:** the same code in two files named for their subjects. No behavior changes.
- **Scope:** `rrd/engine/src/engine/query.rs`, `query/index.rs` (new), one caller in `diagnostic/sections.rs`, two citations in plans.
- **Failure oracle:** the crate compiles and its query and index tests pass unchanged.
- **Research, trace and debug decisions:** none; code is moved, not changed.
- **Stop condition:** any line of logic has to change for the move. None did.

## Traceability

| Was in `engine/query.rs` | Now | Characterized by |
|---|---|---|
| `execute_query`, `execute_query_scoped`, `poll_live_query`, `apply_query_policy`, `public_query_row`, `query_execution_budget`, `public_query_analysis` | `engine/query.rs` (386 lines) | the engine's query tests, unchanged |
| `ensure_query_index`, `list_query_indexes`, `query_index_definition`, `public_query_index`, `query_index_error` | `engine/query/index.rs` (393 lines) | the engine's index tests, unchanged |

`query_execution_budget` stays with the query and is used by the index module through its parent. `diagnostic/sections.rs` now names `query::index::public_query_index`; no re-export keeps the old path.

## What was read

The outline of every function in the file with its line range; lines 270 to 282, 464 to 474 and 664 to 674 at the seams; every use of the seven private functions inside the file and across `rrd/engine/src`. The function bodies were moved whole and not read line by line.

## Evidence

| Command | Result |
|---|---|
| `cargo check -p rrd-engine` | failed first: `public_query_index` was not reachable from `diagnostic/sections.rs`; passed once that caller named the new module |
| `cargo clippy -p rrd-engine --all-targets -- -D warnings` | clean |
| `cargo test -p rrd-engine --lib query` | 7 passed |
| `cargo test -p rrd-engine --lib index` | 78 passed |
| `check_code_shape.py`, `check_architecture.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

## Not done

- The whole `rrd-engine` suite was not run locally; the candidate gate runs it.
- Ten more files over 600 lines in this path mix duties and are not split here: in `rrd/engine/src/engine`, `transaction.rs` (800), `session.rs` (699), `attunement/inventory/records.rs` (697), `subscription.rs` (662), `invocation.rs` (623), `installation/apply.rs` (621), `model/lower.rs` (617), `cold_history/maintain.rs` (614); in `rrflow/db/src`, `access/runtime_state.rs` (780) and `archive/export.rs` (758). Each is split in the package that changes it, or its own.

## Roadmap and POA&M

No status change.
