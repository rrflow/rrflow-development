# rrflowMX is its own crate, `rrflow/mx`

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflow-mx-crate-20261128`
**Owner:** [Code structure and conventions](../../../architecture/code-structure-and-conventions.md), sections 6.2 and 6.5; working plan [`.ai/plans/engine-restructure.md`](../../../../.ai/plans/engine-restructure.md), phase 4; kernel package K13.

## Change brief

Baseline: `main` at `3c10ca105` (pull request 521). Current behavior: the in-memory store `RrflowMxStore` is a struct inside `rrflow/db/src/engine.rs`, with its version map, its conflict check and the transaction contract over it in one `impl`. Target: a crate `rrflow-mx` that owns the versioned in-memory map and depends on no workspace crate, as the owner's component table of 2026-11-26 requires (MX is a leaf). The transaction contract over it stays in `rrflow-db` until `rrflow-tx` exists.

Failure oracle: the workspace does not compile; a test of `rrflow-db` that passed on the baseline fails; `check_architecture.py` reports a dependency of `rrflow-mx`. Stop condition: the in-memory store's observable behavior (sequence numbers, conflict rule, read visibility) would have to change.

Research decision: none. Trace and debugging decision: none; trace events keep their target `rrflow_db::transaction` and their fields, because the contract that emits them did not move.

The owner directed on 2026-11-28 that no benchmark is written yet and that the code is grouped first: one layout repeated in every crate, tunables grouped, at most four folders deep.

## Traceability

| Was | Is |
|---|---|
| `RrflowMxStore`, `RrflowMxStoreInner`, `RrflowMxTransactionVersion` in `rrflow/db/src/engine.rs` | `RrflowMxStore`, `Inner`, `Version` in `rrflow/mx/src/store.rs` |
| read of the newest version at or below a sequence, inside `RrflowMxTransaction::get` and `scan` | `RrflowMxStore::get` and `RrflowMxStore::scan` |
| conflict check, sequence assignment and append, inside `RrflowMxTransaction::commit` | `RrflowMxStore::publish`, refused with `rrflow_mx::Error::Conflict` or `SequenceOverflow` |
| `rrflow_db::RrflowMxStore` (re-export) | removed; every user names `rrflow_mx::RrflowMxStore` |
| `RrflowMxTransaction` and `impl StorageEngine for RrflowMxStore` | unchanged in place, now calling the three functions above |

Characterization: the 299 tests of `rrflow-db`, which run the semantic repositories over the in-memory store and compare it with the persistent store in `storage_profile_conformance`. New: seven unit tests in `rrflow/mx/src/store/tests.rs` for visibility, deletes, range bounds, sequence assignment and whole-set refusal on conflict.

## What changed

- **New crate `rrflow/mx`.** `lib.rs` (declarations only), `error.rs`, `store.rs`, `store/tests.rs`. No dependencies, first-party or third-party. Listed in `architecture.toml` as standalone with `uses = []`.
- **`rrflow-db`** depends on `rrflow-mx`. Its `engine.rs` keeps the transaction contract over the store and maps the store's two errors to `Error::TransactionConflict` and `Error::SequenceOverflow`.
- **Users.** 50 Rust files (tests and test modules) and seven manifests (`rrd-engine`, `rrflow-cx`, `rrflow-engram`, `rrflow-inference`, `rrflow-ql`, `rrflow-security`, `rrflow-vector`) take `rrflow-mx` as a development dependency and import the store from it.
- **Layout rules.** `check_code_shape.py` counts two more things per crate on its ratchet: `too_deep`, a file more than `limits.depth` (4) folders below `src/`, `tests/`, `benches/` or `examples/`; and `config_name`, a module named `configuration`, `settings` or `options` where the layout says `config`. The baseline lists what broke each rule on this date: six test files of `rrd-engine`, and eight modules across `lab/runner`, `rrd/client`, `rrd/contract`, `rrflow/attunement`, `rrflow/cli` and `rrflow/lsm`. Section 6.5 of the conventions record states both rules and names `rrflow/mx` as the crate to copy.
- **CI.** `rrflow-mx` joins the `core-storage` suite. The execution inventory binds it to gate C-02.

## Found in review, not changed

- rrflowMX keeps every version of every key for the life of the process. Memory only grows. This was true before the move.
- The owner's table gives MX the in-memory vector and BM25 indexes. They are still in `rrflow-vector` and `rrflow-db`; which files are purely in-memory has not been measured.
- Two of the eight `config_name` modules (`rrd/client/src/operation/configuration.rs`, `rrd/contract/src/deployment/configuration.rs`) may name a subject called configuration, not a crate's tunables. They are listed, not judged.

## Verification (Windows, local)

- `cargo test -p rrflow-mx`: 7 passed, 0 failed.
- `cargo check --workspace --all-targets`: clean. `cargo fmt --all --check`: clean. `cargo clippy -p rrflow-mx -p rrflow-db --all-targets -- -D warnings`: clean.
- `cargo test -p rrflow-db`: 299 passed, 0 failed, across 44 targets.
- `cargo test -p rrd-engine --test workspace_architecture --test direct_read_source_closure`: 37 passed. The first run failed `every_workspace_target_source_is_tracked` because `rrflow/mx` was not yet staged in Git; it passed once staged.
- `check_architecture.py`, `check_code_shape.py`, `check_selected_tests.py`, `check_workflow.py`, `check_documentation.py`, `check_generated_surfaces.py`, `build_execution_inventory.py --check`; `test_architecture`, `test_code_shape`, `test_select_ci_lanes`, `test_selected_tests`: OK. `check_workflow.py` first reported `rrflow-mx` missing from every engine suite; it is now in `core-storage`.
- **Not run locally:** workspace-wide Clippy and all-features builds; the suites of `rrflow-ql`, `rrflow-vector`, `rrflow-cx`, `rrflow-engram`, `rrflow-security`, `rrflow-inference`, `rrd-engine` (other than the two above), `rrd-server`, `rrd-client`, the adapters and the lab crates. In those crates only test imports changed. The candidate gate runs them on Linux.
- Not run: Linux, macOS.

## Checklist

- [x] Baseline revision and current behavior recorded.
- [x] Files read in full: `rrflow/db/src/engine.rs`, `rrflow/db/src/transaction.rs`, `scripts/ci/check_code_shape.py`, `scripts/ci/check_architecture.py`, `architecture.toml`.
- [x] Traceability table: source, destination, characterization tests.
- [x] No alias, re-export or second path left.
- [x] No roadmap status changed. No new POA&M entry.
