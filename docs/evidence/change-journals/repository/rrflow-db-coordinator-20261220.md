# rrflowDB returns as a crate, with the storage coordinator

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflow-db-coordinator-20261220`

**Owner:** the [framework](../../../architecture/code-structure-and-conventions.md), section 4, package 7; the [owner direction of 2026-12-20](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built)

**Starting revision:** `main` at the merge of pull request 629.

## Change brief

- **Outcome:** the owner's table has rrflowDB as the coordinator above the stores; a crate now carries that name and that place.
- **Current behavior:** no `rrflow/db`. Everything the table gives rrflowDB sat in `rrflow/kv`, below the crates it is meant to use.
- **Target behavior for this package:** `rrflow/db` holds what coordinates more than one store and needs only the stores' public surface.
- **Scope:** `rrflow/kv/src/ds.rs` to `rrflow/db/src/coordinator.rs`; the three store tests and the one cluster test that drive it; the engine's imports; `architecture.toml`; the workspace map.
- **Failure oracle:** the workspace compiles with every target; the moved tests pass in their new crate; the architecture check accepts the layering.
- **Stop conditions:** a move that needs a private door of the store opened. Met for backup and archive; they were not moved.

## Traceability

| Was | Is | Proof |
|---|---|---|
| `rrflow_kv::{DataRuntime, DataRuntimeAccess, DataRuntimeRef, DataRuntimeStep}` in `rrflow/kv/src/ds.rs` | `rrflow_db::` the same four, in `rrflow/db/src/coordinator.rs`; no re-export from rrflowKV | `cargo check --workspace --all-targets` clean |
| `rrflow/kv/tests/{backup_catalogue, logical_archive_resilience, unified_data}.rs` | `rrflow/db/tests/`, unchanged but for the import | see the pull request |
| `rrflow/ds/tests/artifact_transfer.rs`, which built the coordinator | `rrflow/db/tests/artifact_transfer.rs`: the cluster crate sits below rrflowDB and no longer names it | see the pull request |
| the engine's vector index, quantization and vector catalogue | import the four names from `rrflow_db` | the engine's suites, see the pull request |

## What was tried and put back

Backup and archive (5,600 lines) were moved into the new crate and compiled. Nine errors named what they reach inside the store: `restore_runtime_commit` (the store's comment: "deliberately crate private: ordinary callers must use the live `StorageEngine` transaction path"), `SnapshotStore::capture`, `validate_control_key`, and the raw-key replay of the control journal (`keyspaces`, `prepare_control_batch`, `access::runtime_state`). Making those public to finish the move would remove a protection the store states on purpose. They were moved back with no change.

## Not done

- The semantic commit, the repositories, snapshots, backup and archive are still in `rrflow/kv`. Next: the store offers restore, snapshot capture and control replay as a deliberate public surface, then backup and archive move.
- `rrflow/db` has no `error.rs`: the coordinator returns the store's error.
- The object stores (local disk, memory, S3) stay in `rrflow/kv`: the cluster crate, which is below rrflowDB, uses them.
