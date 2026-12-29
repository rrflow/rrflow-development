# rrflowLSM

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowlsm`
**Owner:** what rrflowLSM is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

Hot disk persistence: the log-structured store every durable byte passes through first.

- **Crate:** `rrflow/lsm`, package `rrflow-lsm`.
- **The crate's own words:** "Native storage substrate for RRD. This crate begins at the durable boundary. One accepted atomic batch is one checksummed WAL frame. Recovery accepts only a contiguous valid prefix; incomplete tail bytes are reported for explicit repair, while corruption in a complete frame fails closed." (`src/lib.rs`)
- **The owner's table, 2026-11-26:** "Hot disk persistence (custom LSM-tree, segment v6, compaction)", depending on "None (Leaf crate)".
- **The owner, 2026-11-26:** "I should be able to have rrflowKV rrflowQL rrflowDB work so they then properly take the rrflowTX rrflowLSM rrflowCLD these all trigger in ms".

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | hot disk persistence | the write-ahead log, the memtable, immutable segments, manifests, compaction, recovery |
| May use | none, besides `rrflow-core` | `rrflow-core` only, for SHA-256 digests |
| Used by | rrflowTX, rrflowKV, rrflowDB | `rrflow-tx` and `rrflow-db`. `rrflow-ds` also reaches it through an optional feature, which `architecture.toml` records as pending removal |

The crate does not yet follow the framework's shape in three places: its settings are in `database/options.rs`, not `config.rs`; five modules use `#[path]`; and `lib.rs` holds two functions and a test module.

## Public surface

| Purpose | Names |
|---|---|
| The store | `Database`, `DatabaseOptions`, `Snapshot` |
| Writes and the log | `WriteBatch`, `Mutation`, `Durability`, `WalWriter`, `recover`, `repair_torn_tail` |
| Transactions | `Transaction`, `TransactionLimits` |
| Bounded reads | `ProjectedReadRequest`, `ProjectedReadBudget`, `ProjectedReadStream` |
| Persistent objects | `Segment`, `Manifest`, `ManifestStore`, `Checkpoint`, `SnapshotBundle` |
| Operations | `ReadOnlyDatabase`, `DatabaseInspection`, `TailRepair` |
| Resource admission | `MutableLimits`, `CompactionLimits`, `ReclamationLimits`, `RecoveryLimits`, `PageCachePolicy`, `SegmentIoPolicy`, `SegmentCompressionPolicy`, `SegmentRowGroupBudget` |
| Diagnostics and failure injection | `MaintenanceStats`, `PageCacheStats`, `SegmentIoStats`, `WritePathDiagnostics`, `FailureMode` and its boundary types |

`Database` reads with `get`, `get_many`, `contains_key`, `size_of`, `scan`, `scan_prefix`, `scan_reverse`, `first_key_value` and `last_key_value`; writes with `write` and transactions; and maintains itself with `flush_memtable`, `compact`, `maintenance_step`, `garbage_collect`, `clear`, `drop_range`, `checkpoint` and snapshot export and install.

## How a write and a read pass through it

1. A writer calls `Database::write`, or commits a `Transaction`, which checks conflicts on the keys it wrote (`database/transactions.rs`).
2. The write is charged against the hard mutable limits and encoded as one batch (`mutable.rs`, `batch.rs`).
3. Before the append, the writing call does maintenance that is due: one compaction step when level 0 has reached its trigger, or a flush when the log or the memtable has passed its target. At the hard level-0 cap the write is refused.
4. The log writer appends one CRC32C-checksummed frame. With `Authoritative` durability it syncs the file. A failed write or sync poisons the writer (`wal.rs`).
5. The batch enters the memtable with the sequences the log assigned (`memtable.rs`).
6. A flush partitions the memtable by key, syncs the log, writes version 6 segments with row groups, Bloom filters and adaptive LZ4 pages, creates the successor log, and publishes a new manifest by renaming one pointer (`database/flush.rs`, `segment/write.rs`, `manifest/`). Compaction and collection later merge and remove files.
7. A point read answers from the memtable when it can. Otherwise it walks an index of segments by key range, and each segment checks its key bounds, finds the row group, probes that group's Bloom filter and loads the key columns through the page cache. Only the winning version's value is read (`database/reads.rs`, `segment/read.rs`).
8. A range read merges the memtable and the segments under a budget, forward or in reverse (`segment/reader/`, `segment/reverse.rs`).
9. On open, the layout and the current manifest are validated, each segment is authenticated against its descriptor, and the active log is replayed. A torn log tail is reported and only an explicit repair truncates it (`database/open.rs`, `tail_repair.rs`).

One writer at a time: every write method takes the database exclusively, and flush and compaction run inside the writing call.

## Settings

Open-time options in `DatabaseOptions` (`database/options.rs`), with their defaults:

| Setting | Default |
|---|---|
| Page cache | 64 MiB, scan-resistant, 80 percent protected |
| Segment row group | 2,048 rows or 64 KiB |
| Segment compression | adaptive LZ4, when it saves at least 12.5 percent |
| Segment I/O | automatic (io_uring on Linux, otherwise bounded reads), 16 MiB requests, 128 open files |
| Flush targets | 64 MiB of log payload or 524,288 memtable versions |
| Hard mutable limits | 128 MiB and 1,048,576 versions |
| Compaction | level-0 trigger 8, 16 input segments, 8 MiB target segment, 6 levels |
| Compaction limits | 1 GiB input, 256 output segments, 30 seconds, 64 level-0 segments |
| Transactions | 64 active, 64 MiB buffered |
| Recovery | 256 MiB of log, 1,048,576 frames, 120 seconds |

Fixed in code, not options: 1 MiB keys, 8 MiB values, a 16 MiB log frame, six pages a row group, a 1 GiB segment, and a Bloom filter of 10 bits and 7 hash functions.

Whether an installed engine exposes any of these was not read for this page. [POAM-077](../../poam/rrflow-1.0-alpha/poam-077.md) says the engine's configuration cannot be tuned after install.

## What it is compared with

Fjall, as a reference module: an optional backend behind the same storage port, never in a product build ([reference modules](../../roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md)).

- **Where:** in `rrflow/kv`, behind the feature `fjall-baseline`: a store, a test that compares answers line for line and an example that compares cost. Paths and commands are owned by [the benchmark harness](../storage/rrflowkv-benchmark-harness.md#fjall-comparison-baseline).
- **What is compared:** rrflowKV over rrflowLSM against Fjall, through the storage port. It is not rrflowLSM alone.
- **Capabilities:** 43 of Fjall's 84 present, 22 partial, 19 absent ([parity list](../storage/rrflowlsm-fjall-parity.md)).
- **Speed, latest run, 2026-11-20, one WSL2 machine** ([journal](../../evidence/change-journals/gate-c/rrflowlsm-page-cache-hit-20261120.md)), as rrflowKV divided by Fjall:

| | Up to 70,000 claims | 1,000,000 claims |
|---|---|---|
| Reads after maintenance | 0.98 to 1.03 | 0.77 |
| Peak memory | 0.64 to 0.84 | 1.43 |
| Write rate | 1.02 to 1.40 | 1.02 |
| Recovery time | 0.14 to 0.23 | 0.16 |

Level with Fjall on reads up to 70,000 claims, behind at one million on reads and memory, ahead on writes and recovery. No hosted-runner result is recorded.

## How it is proven

- **`tests/`:** 35 files, 227 tests. They cover the log and its torn-tail repair; the frozen batch, manifest and segment encodings; compaction and maintenance under budgets; a failure matrix that crashes at every write, flush and compaction boundary; transactions; bounded reads against a model; the page cache and the three I/O modes; hard limits that refuse before any effect; snapshot bundles; the read-only inspector; the filesystem layer; and the Fjall-parity operations.
- **In the crate:** 67 unit tests, including an I/O fault model.
- **Examples:** `rrflowkv_stress.rs` and `rrflowkv_physical_policy.rs`.
- **CI:** every candidate that touches `rrflow/lsm` runs `cargo test -p rrflow-lsm` and clippy in the engine lane. The full matrix, run on dispatch, adds all features, native ARM64, Windows and macOS portability, and installed crash tests.
- **Not run by any workflow:** the two fuzz targets under `fuzz/`.

## Not built

| Gap | Owner |
|---|---|
| Flush and compaction off the write lock; today they stall every reader's writer and every search ([POAM-087](../../poam/rrflow-1.0-alpha/poam-087.md)) | parity list, step 8 |
| Serializable multi-writer transactions | parity list, step 7 |
| A segment-format revision: configurable filters, key prefix truncation, smaller read units, weak delete | parity list, step 5 |
| Physical keyspaces, key-value separation, bulk ingestion | parity list, steps 9 to 11 |
| Installed storage failure and growth qualification ([POAM-035](../../poam/rrflow-1.0-alpha/poam-035.md)) | Gate C, C-07 |
| A physical write batch is capped at 16 MiB ([POAM-065](../../poam/rrflow-1.0-alpha/poam-065.md)) | Gates C and D |
| Settings that can be changed after install ([POAM-077](../../poam/rrflow-1.0-alpha/poam-077.md)) | Gate D |

## Read for this page

Read: `lib.rs`, `database.rs`, `database/options.rs`, `flush.rs`, the relevant parts of `transactions.rs`, `reads.rs` and `open.rs`, every default and constant, the test names, the Cargo and architecture files, the CI workflow, and the parity, journal and POA&M records named above.

Not read: compaction internals, the segment encoder and decoder, test bodies, and the engine configuration that would show which options an installed engine exposes.
