# rrflowTX is its own crate, `rrflow/tx`

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflow-tx-crate-20261130`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md), sections 1.2 and 4 (package 4); working plan [`.ai/plans/engine-restructure.md`](../../../../.ai/plans/engine-restructure.md), phase 5; [owner direction of 2026-11-24 to 2026-11-29](../../../roadmap/engine-structure-owner-direction-20261129.md).

## Change brief

Baseline: `main` at `a47fd00a3`. Current behavior: the transaction contract every store implements (`StorageTransaction`, `TransactionCommit`, `TransactionRollback`), the write set, its key and range validation, `Durability`, and the transaction over rrflowMX all sit in `rrflow-db` and fail with `rrflow-db`'s 45-variant error. Target: a crate `rrflow-tx` that owns them, uses only `rrflow-lsm` and `rrflow-mx` (the owner's table: TX uses LSM and MX), and has its own error for what it refuses.

The owner said "execute" on 2026-11-30 after the next pass was named as `rrflow-tx`. The open question of what rrflowMX means (conflict 1) does not change this cut.

Failure oracle: the workspace does not compile; a test that passed on the baseline fails; `check_architecture.py` reports a dependency of `rrflow-tx` the table does not allow. Stop condition: a typed error that callers match on would be lost.

Research decision: none. Trace and debugging decision: the transaction over rrflowMX now emits target `rrflow_tx::transaction` (was `rrflow_db::transaction`), because trace targets follow the library that emits them; no test pins it. The persistent store's transaction still emits `rrflow_db::transaction`.

## What was measured first

- `rrflow-lsm` has its own MVCC transactions and conflict error (`rrflow/lsm/src/database/transactions.rs`); `rrflow-mx` has the in-memory one. The contract over both was in `rrflow-db`.
- The persistent store's commit (`rrflow/db/src/rrflow_kv/transaction.rs`) raises database-level errors: runtime checkpoints, JSON, snapshot validation. One fixed error type in `rrflow-tx` would have had to swallow them into strings, and callers match on the typed variants.
- Outside `rrflow-db`, only `rrd-engine` (3 files) and `rrflow-ql` imported the moved types; the write set was used by the in-memory transaction, the Fjall comparison store and semantic commit planning.

## The design

`StorageTransaction<E>` is generic over the store's error type. `rrflow_tx::Error` holds what TX itself refuses: a conflict, a sequence overflow, an empty range, a zero limit, committing a measuring transaction, measuring after a write, and a key or batch the persistent format refuses. `MxTransaction` implements the contract for every `E: From<rrflow_tx::Error>`. `rrflow_db::Error` converts from it: a conflict becomes `TransactionConflict`, an overflow `SequenceOverflow`, a format error the same variant it was before, and the rest `Substrate` with the same text as before.

## Traceability

| Was | Is |
|---|---|
| `rrflow/db/src/transaction.rs` (`StorageTransaction`, receipts, `TransactionWriteSet`, `validate_read_key`, `validate_range`) | `rrflow/tx/src/transaction.rs`, `rrflow/tx/src/write_set.rs` |
| `Durability` in `rrflow/db/src/keyspaces/system.rs` | `rrflow/tx/src/transaction.rs` |
| `RrflowMxTransaction` in `rrflow/db/src/engine.rs` | `MxTransaction` in `rrflow/tx/src/mx.rs` |
| `rrflow_db::{Durability, StorageTransaction, TransactionCommit, TransactionRollback}` | removed; users name `rrflow_tx::…` |
| `StorageEngine::begin_transaction` returning `dyn StorageTransaction` | returns `dyn StorageTransaction<rrflow_db::Error>`; the port stays in `rrflow-db` until `rrflow-kv` exists |

Characterization: the `rrflow-db` suite (the repositories over both stores, and `storage_profile_conformance`), the `rrflow-ql` suite, and the engine's structure suites. New: `rrflow/tx/src/write_set/tests.rs` (5) and `rrflow/tx/src/mx/tests.rs` (6).

## Changed outside the crate

- `rrflow-db`: 18 files take the error type on the contract, 23 import the moved types from `rrflow_tx`, `keyspaces::system` re-exports nothing public. `rrd-engine` and `rrflow-ql` depend on `rrflow-tx`; `architecture.toml` lists it for both.
- `storage_semantics_use_repositories_over_one_transaction_port` found the end of the `StorageEngine` trait by the doc comment of the in-memory transaction, which moved; it now finds the trait's closing brace.
- CI: `rrflow-tx` joins the `core-storage` suite. The execution inventory binds it to gate C-02.

## Not in this package

Read stamps (in `rrflow-core`), semantic commit planning (it builds keys with the key codec, which belongs to KV), the engine's transaction admission, and a `config.rs`: isolation and the conflict rule are fixed today, so there is no tunable yet. The owner's "default rulings we can over[ride]" and "as fast as possible" (2026-11-28) are not built.

## Verification (Windows, local)

- `cargo test -p rrflow-tx`: 11 passed.
- `cargo check --workspace --all-targets --all-features`: clean, no warnings. `cargo fmt --all --check`: clean. `cargo clippy -p rrflow-tx -p rrflow-mx -p rrflow-db -p rrflow-ql -p rrd-engine --all-targets --all-features -- -D warnings`: clean after naming the range-read row type `Rows` (clippy's type-complexity rule).
- `cargo test -p rrflow-tx -p rrflow-mx -p rrflow-db -p rrflow-ql`: 396 passed, 0 failed, 60 targets.
- `cargo test -p rrd-engine --test workspace_architecture --test direct_read_source_closure`: 37 passed. Two failed first, both pinning a rule older than the owner's component table: `engine_has_exact_composition` (the engine now uses `rrflow-tx`) and `alpha_storage_closure_has_one_required_physical_dependency_and_current_reader` (it required `rrflow-db` to be the only crate using `rrflow-lsm`; the table gives TX that dependency). Both now name the table's set, and the README sentence that stated the old rule says the same.
- `check_architecture.py`, `check_code_shape.py`, `check_documentation.py`, `check_workflow.py`, `check_selected_tests.py`, `build_execution_inventory.py --check`: OK. One evidence link to the moved file and one inventory path were repointed.
- Not run locally: the full suites of `rrd-engine`, `rrd-server`, `rrd-client`, the adapters and the lab crates. Not run: Linux, macOS.
