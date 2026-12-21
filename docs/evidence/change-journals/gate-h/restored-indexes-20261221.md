# A restored project keeps its indexes, and a worker's server stops by request

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/restored-indexes-20261221`

**Owner:** [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md) items 23 and 24; the [installed lifecycle](../../../reference/deployment/installed-lifecycle.md#backup-and-restore); the [owner direction of 2026-12-21](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)

**Starting revision:** `main` at the merge of pull request 640.

## Change brief

- **Outcome:** a project restored from its backup works. Found while [making workers' stores](worker-stores-20261221.md): on a clone of this repository a restored store refused every write.
- **Current behavior:** a backup carries the index catalogue as a control record. A restore put that record back and nothing else: the restored store had no commit bindings and empty indexes, so every commit in the scope was refused ("index catalogue has no atomic commit-binding set"). `rrflow restore` publishes such a store.
- **Target behavior:** a restore puts the bindings back and fills each index from the restored records, at any size, without changing the catalogue, its revision or the control journal.
- **Scope:** rrflowKV `access/index/{backfill,lookup,effects,binding}.rs`, `repository/control.rs` (`restore_catalog_index_bindings`); rrflowQL `index/repository.rs` (`restore_commit_bindings`); the engine's `restore_instance_backup`. Also `rrflow worker stop` and its request file (`worker_store.rs`, `rrflow/cli/src/installed/working.rs`).
- **Failure oracle:** a restored store that refuses a write; an index that answers differently from one kept at every commit; a restore that publication refuses; a fill that does not fit one transaction.
- **Research decision:** none.
- **Trace and debugging decision:** none added.
- **Stop conditions:** a change to the backup format. Not needed: the bindings are a projection of the catalogue the backup carries.

## What it does

1. **rrflowKV** fills an index a page at a time (`backfill_index_page`, 256 stored records to a transaction), keeping its place beside the page, then writes the bindings in the transaction that removes those places. Until then no commit is admitted to the scope, so nothing is written between pages. The one-shot fill used when an index is defined shares the code that writes entries.
2. **rrflowQL** derives the bindings from the catalogue (`restore_commit_bindings`).
3. **The engine** does this in the restored store before a restore reports success, and again harmlessly when a restore is recovered.
4. **`rrflow worker stop`** leaves a request beside the worker's store; `worker serve` looks for it five times a second and shuts down as an interrupt would.

## Found on the way

| Found | Done |
|---|---|
| Filling every index in one transaction, the first version of this fix, exceeded the store's 16 MB batch on the clone and failed the restore | the fill is paged |
| Recording the bindings as a catalogue change advanced the catalogue revision, and publication refused the restored store ("restored catalogue revision 6 differs from 5") | the bindings are written at the revision that is there, with no control transition; the tests assert the revision and the journal do not move |

## Evidence

| What | Result |
|---|---|
| `rrflow/kv/tests/index_restore.rs` | 700 notes, a scalar and a text index: a store whose catalogue came back as a control record refuses a write; after the paged fill its lookups and its searches, scores included, equal those of a store that kept the indexes at every commit; revision and journal unchanged; it takes a write; a second call fills nothing twice |
| `parse_step::a_restored_project_reads_and_writes_through_its_indexes` | fails without the engine's step with the error above; passes with it; the restored catalogue revision equals the project's |
| `tests/attunement/worker_store.rs` | a stop request is left beside a running worker's store, and none beside one nobody serves |
| Clone of this repository, release build: 128,961 commits | backup 24 s, restore 168 s; published over the project; text search 5 rows through `commit_index:source-chunk-text` and path lookup 12 rows through `commit_index:source-chunk-path`, before and after; 20 writes at 49 a second |
| The same: `alpha` served, 20 writes, `rrflow worker stop` | stopped in 204 ms; the store then held the 20 writes |
| Suites, lint, checks | see the pull request |

## Not done

- **`query-index-ensure` on a large table** still stores its whole result as one value and fails past 8 MB (POAM-105 item 24).
- **A restore is slower:** 168 s here against 81 to 86 s before, when it produced a store that refused writes.
- Uniqueness is not checked again by the paged fill: the records are a copy of ones admitted under the same index.
- An interrupted fill was not exercised: its place is kept, and no test stops it between pages.
- The scripts that ran this on the clone are in a session folder and not in the repository.
- Linux and macOS were not run locally.
