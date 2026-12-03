# rrflowCLD

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowcld`
**Owner:** what rrflowCLD is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

Cold columnar storage: history written column by column, so a cold read touches only the columns it asks for.

- **Crate:** `rrflow/cld`, package `rrflow-cld`.
- **The crate's own words:** "Immutable columnar storage. Transaction admission, visibility and placement belong to the caller. This crate has no dependency on the query planner." (`src/lib.rs`)
- **The owner's table, 2026-11-26:** "Cold/warm columnar storage (Vortex/Arrow segments, object store)", depending on "None (Leaf crate)".
- **The owner, 2026-11-19:** "paraquet was only suppose to be used to test and compare later with the harness. vortex is our baseline for rrflowCLD".
- **The owner, 2026-11-20:** "paraquet, vorttex, fjall need to be plugnplay modules for testing and reverse engineering and learning from them".
- **The owner, 2026-12-03:** "We want paraquet to be managed by the UI where we have vortex and paraquet we can test with so they should be using the same adapter", and "paraquet/vortex work are going to be tested for our rrflowCLD".

**The fact this page turns on: rrflowCLD has no format of its own.** `HistoryFormat` has two members, Parquet and Vortex, and nothing else implements the port. The installed engine writes Parquet. What the owner describes as the things rrflowCLD is tested against are, today, the whole of rrflowCLD ([POAM-090](../../poam/rrflow-1.0-alpha/poam-090.md)).

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | cold and warm columnar storage | encoding one page of history to bytes and decoding it back, with checks. Nothing warm and no object store exists |
| May use | none, besides `rrflow-core` and `rrflow/arrow` for row types | `rrflow-core`, `rrflow-arrow`, the Arrow crates, and optionally `parquet` and `vortex` |
| Used by | rrflowKV, rrflowDB | `rrd-engine` only. rrflowQL is forbidden to use it by the architecture test, and does not |

The crate returns bytes. Where the file goes, the staging, the sync, the rename and the chain of receipts are all in `rrd/engine/src/engine/cold_history/`, not here. The framework's table gives that routing to rrflowKV, which is not built.

## Public surface

| Purpose | Names |
|---|---|
| The port the engine writes through | `ColdStorageBackend` (`format`, `encode`, `decode`), `HistoryFormat`, `HistoryWriter` |
| The two implementations | `ParquetHistory` (feature `cld-parquet`), `VortexHistory` (feature `cld-vortex`) |
| What an encode returns and a decode checks | `ColdHistoryPage`, `HistoryArtifact`, `ColdHistoryReadExpectation`, `ColdHistoryReadLimits`, `DecodedColdHistoryPage`, `ColdHistoryReadError` |
| The comparison port | `columnar::ColumnarTable`, `columnar::ColumnarFormat`, `formats::ParquetReference`, `formats::VortexReference` |
| Limits | `WriteLimits`, `Encoding`, `Compression` |
| Query export to a Parquet file | `export_parquet`, `export_parquet_encoded` |

There are two ports. `ColdStorageBackend` is the one the engine uses. `ColumnarFormat` is a smaller one used only by the comparison program.

## How a write and a read pass through it

1. **What is written.** Pages of the runtime change log for one instance: fourteen columns (ten of text, four of numbers) and an identity column, with each row also carrying its whole change as JSON (`history/rows.rs`).
2. **When.** The server offers cold-history work on a timer, one second by default; an embedded caller alternates it with storage maintenance. It runs only on a persistent store.
3. **How it is published, in two steps.** The first reads a bounded page at one read stamp, encodes it through the port and records the digests of source, policy and artifact. The second reads and encodes again, requires the same digests, writes `<store>/cold-history/<digest>.<format>` by stage, sync and rename, and commits the receipt and the new head together (`rrd/engine/src/engine/cold_history/maintain.rs`).
4. **How the format is chosen.** From the engram's installed `storage.cold_history.encoding`. A Vortex setting in a build without `cld-vortex` is refused at install and at reopen.
5. **How a generation is read back.** Only through the operation `cold-history-read`. It walks the chain of receipts, opens the file a receipt names, and decodes with the format that receipt recorded, not the current setting. The decoder checks the artifact digest, the header against the receipt, the budgets and deadline, the order of cursors, and that every row equals its change.
6. **No query and no context read uses it.** rrflowQL has no dependency on this crate.
7. **Nothing is reclaimed.** The engine's own words: "Source history remains authoritative; publication never reclaims or replaces it."

Two names in the engine say rrflowCLD and are not this: `RrflowCldSnapshot` and the "rrflowCLD vector trigger" count cold loads of vector indexes.

## Settings

Set at install, in the engram's configuration (`rrd/engine/assets/install/default-engram-configuration-v3.toml`):

| Setting | Installed default |
|---|---|
| `interval_ms` | 1,000 |
| `max_changes` a page | 512 |
| `max_input_bytes`, `max_output_bytes` | 64 MiB each |
| `max_memory_bytes` | 2.5 GiB |
| `max_elapsed_ms` | 30,000 |
| `row_group_rows` | 64 |
| `encoding` | Parquet, Zstandard level 3, dictionary and statistics on |

None of these can be changed after install: the cold format is not among the eleven settings `project-configuration-apply` changes. The crate has no `config.rs`.

## What it is compared with

Parquet and Vortex, which are meant to be reference modules and are today its only formats.

| | Parquet | Vortex |
|---|---|---|
| Feature | `cld-parquet` | `cld-vortex` |
| In the default build | yes | no |
| Written by an installed engine | yes, by default | only in a build made with the feature, when the engram is set to it |

The two conditions the [reference-module record](../../roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md) sets, off by default and in no product build, do not hold for Parquet. The architecture test records `default = cld-parquet` as "pending workload qualification".

**Measured** (`examples/columnar_comparison.rs`, the comparison port only, in memory, Windows, release build, seven trials, 2026-11-20; [journal](../../evidence/change-journals/gate-f/columnar-port-reference-modules-20261120.md)):

| Rows | Format | Share of raw bytes | Encode | Decode all | Decode 2 of 10 columns |
|---|---|---|---|---|---|
| 100,000 | Parquet | 9.0% | 89.7 ms | 66.0 ms | 14.6 ms |
| 100,000 | Vortex | 15.8% | 248.1 ms | 49.7 ms | 8.1 ms |
| 1,000,000 | Parquet | 7.1% | 851.9 ms | 701.5 ms | 131.4 ms |
| 1,000,000 | Vortex | 15.7% | 1,941.7 ms | 482.2 ms | 61.3 ms |

Vortex decodes faster; Parquet is smaller and encodes faster. The compression settings were not equal. The program does not exercise the port the engine uses, and has nothing of RRFlow's own to compare.

## How it is proven

- **`tests/stamped_history.rs`:** for each format, real commits are encoded and decoded; encoding twice gives the same bytes; tampering, a wrong scope, a corrupt digest and a spent budget are refused.
- **`tests/columnar_backends.rs`:** each module answers exactly what a table holds, whole and by column, and refuses an unknown column, a truncated artifact and the other module's artifact.
- **`tests/parquet_export.rs`:** the query export round-trips and never returns a partial file.
- **In the engine:** fourteen tests of publication and readback, including termination at each publication boundary, and an installed test that publishes, restarts the process and reads back.
- **CI:** every candidate that touches the crate runs its tests with default features, then again with each format alone, then the installed restart test with Vortex. The both-formats test runs only in the full matrix, on dispatch.

## Not built

| Gap | Owner |
|---|---|
| A format of rrflowCLD's own, so that Parquet and Vortex are what it is tested against | [POAM-090](../../poam/rrflow-1.0-alpha/poam-090.md); Gate F, F-06 |
| Both formats offered together in the internal version, and chosen from the UI | [owner direction, 2026-12-03](../../roadmap/engine-identity-owner-direction-20261130.md); engine first |
| A stamped read across hot and cold that a query or a context read can use | Gate F, F-06 |
| Reclaiming hot space once history is cold; removing orphan files; cold artifacts in backups | [POAM-004](../../poam/rrflow-1.0-alpha/poam-004.md) |
| A warm tier and an object store, from the owner's table | not assigned |
| Whether cold history is a copy or becomes the canonical store: the owner decided the second on 2026-11-11 and sent back the first on 2026-11-14 | the owner |

## Read for this page

Read: every file of `rrflow/cld`; the engine's cold-history modules and the contract's cold-history settings; the feature declarations in three manifests; the install configuration; POAM-090 and POAM-004; the three result files and two journals.

Not read: the bodies of the engine's cold-history tests, the server's maintenance module, and the earlier F-06 journals. Nothing was built or run.
