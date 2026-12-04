# A project's address in one store

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/project-address-in-store-20261204`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), the answers of 2026-12-03 (one running engine for several projects); Gate C, C-03; [rrflowKV](../../../reference/components/rrflowkv.md)

**Starting revision:** `main` at `9fecfafd0`.

## Change brief

- **Outcome and roadmap item:** the first step of the owner's "namespace system where we have different project able to work off the running engine": two projects held apart in one store. Gate C, C-03 (the canonical commit), below every later step.
- **Current behavior:** every key the repositories build leaves the codec's two address slots empty, and decoding refuses a filled one. One store holds one runtime log, one cursor and one claim sequence.
- **Target behavior:** `AddressedEngine` is the storage port seen from one `StoreAddress` (namespace, project). It fills the two slots on every key going down and empties them on every key coming up. Each project has its own log, cursor, digest chain, audit chain and claim sequence in the one store. A key with no address stays the store's own.
- **Scope:** `rrflow/db/src/address.rs` and `address/tests.rs` (new); `key_codec.rs` (the address head factored out of `encode`, bytes unchanged); `lib.rs` (the module and two exports); `tests/project_address.rs` (new); the rrflowKV page; the workspace map.
- **Failure oracle:** `cargo test -p rrflow-db --test project_address`: a second project's first commit expects cursor zero and must succeed in a store whose first project is already at cursor one or two.
- **Research decision:** none. The codec already reserved the slots; the frozen key fixtures do not change because unaddressed keys encode to the same bytes.
- **Trace and debug decision:** none added. The wrapper adds no state.
- **Stop conditions:** a frozen key fixture changes; a repository needs editing to work over the wrapper; the wrapper needs a change to rrflowTX's contract. None was met.

## Placement

Framework sections 1 and 3 were read. The file is one subject, `address`, in the crate that owns the key grammar (`rrflow/db`, where rrflowKV is a module until `rrflow/kv` exists), with its unit tests in `address/tests.rs` and its public test in `tests/`. It has no tunable; the one limit (64 bytes for a name) is a constant of the type.

## What was read

- `rrflow/db/src/key_codec.rs`, lines 1 to 30, 120 to 260 and the optional-text encoder and reader; `keyspaces/space.rs`, lines 205 to 253 (the one encode site and the decoder that refuses an address); `engine.rs`, the `StorageEngine` port; `repository/mod.rs`, lines 60 to 77; `rrflow/tx/src/transaction.rs`, the whole contract; `rrflow/db/tests/runtime.rs`, lines 1 to 175.
- Two delegated reads, each returning a file and line for every claim: every key family and whether it holds a scope; the runtime log and cursor; how the engine is opened and a request authenticated; and all of `rrflow/lsm/src` with its users.

Not read: the bodies of the snapshot, backup, archive and inspection modules. The delegated read reports that they read the store without a transaction; that is recorded as a gap, not verified line by line here.

## Changed behavior

- New public types `StoreAddress` and `AddressedEngine` in `rrflow-db`.
- No existing behavior changes: no caller uses them, and `KeyCodec::encode` writes the same bytes.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrflow-db --lib address` | 5 address tests passed |
| `cargo test -p rrflow-db --test project_address` | 2 passed (in memory; on disk across a reopen) |
| `cargo test -p rrflow-db` | every target passed; 120 unit tests, 3 ignored as before |
| `cargo clippy -p rrflow-db --all-targets -- -D warnings` | clean |
| `cargo fmt -p rrflow-db` | applied |
| `python scripts/ci/check_architecture.py` | failed first: the workspace map was out of date; passed after `python scripts/ci/workspace_map.py` |
| `python scripts/ci/check_code_shape.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

## Not proven, and not built

- **Nothing a client can reach changes.** The daemon still opens one project for each process. No operation creates, lists or drops a namespace or a project.
- **The paths that read the store without a transaction see the whole store:** snapshot bundles, checkpoints, backup, archive, offline inspection. Cold history and vector index files are bound to one instance in the daemon. None takes an address yet.
- **Projects share one write lock, one write-ahead log, one memtable and one compaction.** One project's load on another is not measured.
- **A project cannot be dropped.** Its keys are one range, but rrflowLSM's range drop removes whole segments only.
- **The payload ceiling of a commit** now counts the address in every key; the difference was not measured.
- This branch holds the records branch of pull request #552 by merge, because it links [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), which that pull request opens. GitHub had not started CI for #552 when this was pushed (GitHub reported degraded service); no job was re-run.

## After the merge: `main` failed an engine test

Pull request #553 merged this package at 2026-12-04T01:35Z. The next candidate that ran the engine lane (#555, an unrelated move of code) failed `rrd-engine`'s `direct_read_source_closure` test: it walks every Rust file under `rrflow/`, `rrd/` and `lab/` and requires each read of the runtime log to be on an explicit list with its purpose, test oracles included. `tests/project_address.rs` reads the log with `changes_since` once and was not on the list.

- **Why the gate passed #553:** its lane tested `rrflow-db` and only compiled `rrd-engine`, so the test that pins `rrflow-db`'s sources never ran. Locally the whole `rrflow-db` suite was run and `rrd-engine`'s was not. [POAM-099](../../../poam/rrflow-1.0-alpha/poam-099.md) records the gap in lane selection.
- **Repair:** one entry in the test's list, naming the read as the oracle that two projects in one store keep separate logs. No check is removed or loosened, and no job was re-run. `cargo test -p rrd-engine --test direct_read_source_closure` passes with it.

## Roadmap and POA&M

[POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md) gains a progress note and stays open. No roadmap status change.
