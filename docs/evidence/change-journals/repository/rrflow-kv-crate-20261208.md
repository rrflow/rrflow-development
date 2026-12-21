# rrflowKV is its own crate, `rrflow/kv`

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflow-kv-crate-20261208`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md), sections 1.2 and 4 (package 5); working plan [`.ai/plans/engine-restructure.md`](../../../../.ai/plans/engine-restructure.md), phase 5; [owner direction of 2026-11-24 to 2026-11-29](../../../roadmap/engine-structure-owner-direction-20261129.md).

## Change brief

Baseline: `main` at `a724c89b5`. Current behavior: there is no `rrflow-kv` crate. The key-value store is a module of `rrflow-db` (`rrflow/db/src/rrflow_kv/`), and rrflowQL, rrflowCX, vector search, the engram and security crates depend on `rrflow-db`, which the owner's table forbids for QL (it may use KV, TX and MX). Target: a crate `rrflow-kv` that every one of those uses, so that no crate below the engine depends on `rrflow-db`.

Owner, 2026-11-25: "rrflowKV is suppose to be properly pulled into this repo and truly be its own A low-level, versioned, embedded, ACID-compliant, key-value database for Rust." Owner, 2026-12-08 (relayed): build the code; pull rrflowKV out of rrflowDB so rrflowQL reads through KV, then move schema into rrflowQL.

Failure oracle: the workspace does not compile; a test that passed on the baseline fails; `check_architecture.py` reports a dependency the table does not allow. Stop condition: a typed error or a durable format would change.

Research decision: none. Trace and debugging decision: trace targets keep their text (`rrflow_kv::open` and the rest), so no log consumer changes.

## What was measured first

Every module of `rrflow-db` was traced to its callers before any was moved.

- `archive` and `backup` read the store's internals directly: `access::runtime_state`, `keyspaces`, `repository::prepare_control_batch`, `control`, `snapshot::SnapshotStore`. They are physical store operations.
- The object store is used by rrflowCX's artifact transfer and its consensus log.
- `DataRuntime` is used by rrflowCX's tests and the engine.
- `ClaimBatchWriter` is group commit over the store only.

A first cut kept those in `rrflow-db` and failed to compile on each of those private paths. With all of them returned, `rrflow-db` was empty. So the crate moved whole and was renamed; nothing was left behind to call rrflowDB.

## Traceability

| Was | Is |
|---|---|
| `rrflow/db` (`rrflow-db`) | `rrflow/kv` (`rrflow-kv`), every file moved with its history |
| `rrflow/db/src/rrflow_kv.rs`, `rrflow/db/src/rrflow_kv/` | `rrflow/kv/src/hot.rs`, `rrflow/kv/src/hot/` (the hot, LSM-backed store) |
| `use rrflow_db::…` in 306 files across QL, CX, vector, engram, security, the engine, CLI, MCP, inference, CLD tests, the client, server and contract tests | `use rrflow_kv::…` |
| `architecture.toml`: rrflow-db's entry; `pending = ["rrflow-db"]` on vector, ql, engram, security | rrflow-kv's entry; those pendings removed |
| CI: `cargo test -p rrflow-db --test …` | `cargo test -p rrflow-kv --test …` |

Characterization: the whole former `rrflow-db` suite runs unchanged as `rrflow-kv`'s, with the suites of every crate that used it.

## Not in this package

- `rrflow-db` returns as the commit coordinator (framework package 7): rrflowQL's schema check, then rrflowKV's commit. That is the next increment on this branch.
- The semantic commit, the repositories and snapshots still live in `rrflow-kv`; they belong to rrflowDB.
- rrflowKV does not route across memory, hot and cold tiers. It is the hot tier, with rrflowMX chosen in its place for the in-memory profile.

## Verification (Linux, local)



- `cargo check --workspace --all-targets --all-features`: clean.
- `cargo fmt --all -- --check`: clean (31 files reordered imports after the rename).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `cargo test -p rrflow-kv -p rrflow-ql -p rrflow-cx -p rrflow-vector -p rrflow-engram -p rrflow-security --tests --locked`: 609 passed, 0 failed, 5 ignored, 91 targets.
- `cargo test -p rrd-engine --tests --locked`, including `workspace_architecture`: 604 passed, 0 failed, 11 ignored.
- `check_architecture`, `test_architecture`, `check_code_shape`, `test_code_shape`, `test_session_end`, `check_read_closure`, `test_read_closure`, `check_selected_tests`, `test_selected_tests`, `check_capability_coverage`, `test_capability_coverage`, `test_rrflowdb_standalone`, `check_workflow`, `test_execution_inventory`, `build_execution_inventory --check`, `check_generated_surfaces`, `check_documentation`, `render_navigation --check`: OK. Fixed on the way: six capability proof paths and 22 document links still named `rrflow/db/`.
- Not run locally: the suites of `rrd-server`, `rrd-client`, `rrflow-cli` and the adapters; the installed-lifecycle and native jobs; macOS and Windows.
