# Backup and archive move to rrflowDB over a named restore surface

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflow-db-backup-archive-20261220`

**Owner:** the [framework](../../../architecture/code-structure-and-conventions.md), section 4, package 7; the [owner direction of 2026-12-20](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built)

**Starting revision:** `main` at the merge of pull request 630.

## Change brief

- **Outcome:** logical archives and backups, which coordinate the store, the object store and the file system, are rrflowDB's.
- **Current behavior:** both were in `rrflow/kv`. The [earlier package](rrflow-db-coordinator-20261220.md) moved them and put them back: they used three things the store keeps private.
- **Target behavior:** the store offers those three as a deliberate surface; backup and archive move and write no key themselves.
- **Scope:** `rrflow/kv/src/restore.rs` (new), `snapshot.rs`, `control.rs`; `rrflow/kv/src/{archive, backup}` to `rrflow/db/src/`; the tests of both; the users in `rrd/engine` and `rrflow/cli`.
- **Failure oracle:** the moved unit and integration tests pass unchanged in their new crate; the engine's backup, restore and recovery tests pass.
- **Stop conditions:** a door opened to any caller without being asked for by name. None is.

## What the store now offers

| Was private | Is | Why it is safe to offer |
|---|---|---|
| `RrflowKvStore::restore_runtime_commit` | still private; reached through `RestoreTarget::replay_runtime_commit` | a caller must ask for `restore_target()` by name; the store still checks the commit against its digest chain |
| the raw-key replay of one control-journal entry and its progress record, written in `backup/control_journal.rs` | inside the store, as `RestoreTarget::replay_control_transition`, `put_control_progress`, `control_progress` | rrflowDB no longer names a key or a keyspace |
| `SnapshotStore::capture` | public | read-only by construction |
| `validate_control_key`, `ControlJournalEntry::committed` | public | a validation and a constructor that write nothing |
| the control-journal key prefix | `control_journal_key_prefix()` | a prefix, for a reader that counts rows |

## Traceability

| Was | Is | Proof |
|---|---|---|
| `rrflow/kv/src/archive.rs`, `archive/` | `rrflow/db/src/archive.rs`, `archive/` | their unit tests pass in `cargo test -p rrflow-db` |
| `rrflow/kv/src/backup.rs`, `backup/` | `rrflow/db/src/backup.rs`, `backup/` | the same |
| `rrflow/kv/tests/logical_archive.rs` | `rrflow/db/tests/logical_archive.rs` | the same |
| `rrflow_kv::` archive and backup names in `rrd/engine` (ten files) and `rrflow/cli/tests/backup_controller.rs` | `rrflow_db::` | the suites, see the pull request |

## Test changed, and why

`rrflow/kv/src/s3/tests.rs` had `logical_archive_uses_the_same_authenticated_resumable_object_path`, which exported an empty archive only to have a file to stream. The store can no longer build an archive. The test now streams a file of fixed bytes and is named `a_file_streamed_from_disk_uses_the_same_authenticated_resumable_object_path`. It proves the same streamed put and ranged, resumed read; it no longer shows that the file was an archive.

## Rule changed, and why

`one_engine_authority_owns_every_product_storage_opening` allowed only `rrd/engine` and `rrflow/kv` to open physical storage. Restoring an archive or a backup opens the staging root it fills, and that code is the same code, now in `rrflow/db`. The test allows `rrflow/db` too. No other crate gains the right.

## Evidence

See the pull request for the suites. `cargo check --workspace --all-targets` clean; architecture (35 crates), code shape, read closure, documentation, selected tests, generated surfaces, capability coverage and the CI policy check pass.

## Not done

- The semantic commit, the repositories and the read paths are still in `rrflow/kv`.
- `rrflow/db` has no `error.rs`: it returns the store's error, whose `Archive` and backup variants still live in `rrflow/kv`.
- `cargo test -p rrd-engine` with every target does not link one example on this Windows machine (LNK1140, [POAM-100](../../../poam/rrflow-1.0-alpha/poam-100.md)); the library and integration tests were run instead.
