# rrflowDB

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowdb`
**Owner:** what rrflowDB is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

The database: where a commit of records, relations, claims, vectors and the rest becomes one atomic set of keys, and where a read is taken at one stamp.

- **Crate:** `rrflow/db`, package `rrflow-db`, since 2026-12-20 ([first journal](../../evidence/change-journals/repository/rrflow-db-coordinator-20261220.md), [second](../../evidence/change-journals/repository/rrflow-db-backup-archive-20261220.md)). It holds the storage coordinator (`coordinator.rs`: a record and the immutable objects it names made visible by one commit), logical archives (`archive/`) and backups (`backup/`). The crate that was `rrflow/db` moved whole to `rrflow/kv` on 2026-12-08; the semantic commit, the repositories and the read paths this page describes are still there.
- **How it restores:** through `RrflowKvStore::restore_target()`, the store's named doors for replaying an archived commit and the control journal. Nothing else may use them, and rrflowDB writes no key itself.
- **The crate's own words:** "The semantic storage boundary shared by persistent rrflowKV and volatile rrflowMX. rrflowKV is the only durable implementation. rrflowMX is the non-durable conformance and embedded-memory profile. Both expose the same stamped transactions, temporal claims, snapshots, audit chain, and projection work". (`src/lib.rs`)
- **The owner's table, 2026-11-26:** "Top-level multimodal coordinator uniting document, graph, relational, BM25, and ANN/TurboQuant engines", depending on "All crates above".
- **The owner, 2026-11-25:** "a true database port running the ability to create new instances new ports while having it optimzied acid, concurrent writes, dynamically triggers bm25, ANN, turboquant".
- **The owner, 2026-11-30:** "We are taking postgres, and deconstructing it while maintaining its fully capabilities."
- **The owner, 2026-12-02:** "we are suppose to have postgres deconstructed where we can even have it work as postgres optimized for AI and sql scripts while having it properly ACID".
- **The owner, 2026-11-17:** "I should be able to fully control it like pgadmin for postgres, but layman friendly UI".

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | the multimodal coordinator | the semantic commit, the repositories, the key grammar and keyspaces, snapshots, backup and archive, and rrflowKV itself |
| May use | all the other components | `rrflow/db` uses `rrflow-core` and `rrflow-kv`; the code still in `rrflow/kv` uses `rrflow-core`, `rrflow-lsm`, `rrflow-mx`, `rrflow-tx` |
| Used by | the daemon | `rrd-engine`, and also rrflowQL, vector search, rrflowDS, the engram and security crates |

**The layering is upside down against the table.** rrflowDB is meant to sit on top and use everything. Today it sits near the bottom and five crates that should be beneath it depend on it. `architecture.toml` records those as six dependencies pending removal. It also still holds the code that is to become rrflowKV.

## Public surface

| Purpose | Names |
|---|---|
| The storage port | `StorageEngine`, `StorageProfile` (rrflowMX or rrflowKV, chosen at the root), `PhysicalStoreEvidence` |
| The repositories every store gets | `Repositories`, with `ClaimRepository`, `RuntimeRepository`, `ControlRepository`, `FunctionCatalogueRepository`, `InvocationRepository`, `ProjectionRepository` |
| Reads | `RuntimeVersionedRead`, `RuntimeReadBudget`, `IndexLookup`, `LexicalSearch`, `VectorSourceDelta` |
| A planned commit | `SemanticCommitPlan` |
| Backup and archive | `create_logical_backup`, `restore_catalogued_backup`, `verify_backup_catalogue`, `export_logical_archive`, `restore_logical_archive_to_new_root` |
| A worker's store folded into the store it forked from | `record_fork`, `fork_of`, `check_fold`, `fold`, `fold_progress`; in rrflowKV, `RuntimeRepository::fold` |
| Objects | `LocalObjectStore`, `MemoryObjectStore`, `S3CompatibleObjectStore` |
| The coordinator of a running store | `DataRuntime` |
| rrflowKV | see [rrflowKV](rrflowkv.md#public-surface) |

## How a commit and a read pass through it

1. The engine holds one store profile. Whatever the profile, the same six repositories run over it.
2. A commit enters the runtime repository, which validates it and makes up to sixteen attempts.
3. Each attempt begins a transaction on the store, which captures one snapshot.
4. The commit is planned through that transaction: the read stamp, schema, references, constraints and conflicts are checked, and the whole effect is encoded as one write set. That set holds the current head and the version of each row, both directions of each edge, the scalar, unique and BM25 index entries, vector and projection changes, the runtime log, the audit entry, the outbox entry, the cursor and the outcome (`access/semantic_commit/`).
5. Every key comes from a keyspace builder and is decoded again to confirm it stays in its space.
6. The plan is applied to the open transaction and committed at `Authoritative` durability. On rrflowKV that is one log frame in rrflowLSM.
7. A conflict on a written key is retried only when the commit carries a read stamp and the cursor has reached where the commit planned to start; otherwise the commit is refused as a conflict.
8. A read first takes a read stamp: the cursor, the digest and the schema revision.
9. A versioned read then scans typed ranges of versions in pages of 1,024 rows under the caller's budget, checks each key against its value, and authenticates the values against the stamp's root.

**The families** and where each kind of row is kept:

| Family | Current head | Every version |
|---|---|---|
| Records, relations, series, geo, objects | yes | yes |
| Events | no | yes |
| Vectors | yes | yes |
| Claims | by the claim repository | yes |

Edges, scalar and unique indexes, BM25 postings, projection changes, the catalogue, the runtime log, the outbox and the audit chain have families of their own.

## Settings

The crate has no `config.rs`. What can be set:

| Setting | Default | Where |
|---|---|---|
| Claim batch writer | 5 ms delay, 512 a batch, a queue of 4,096 | `writer.rs` |
| BM25 | k1 1.2, b 0.75, tokens of 1 to 40 characters, no stemmer | `lexical.rs` |
| S3 transfer | 5 MiB parts, 1 MiB ranges, 3 attempts | `s3/client.rs` |

Fixed in code: sixteen commit attempts, a 16 MiB physical batch, and the limits on indexes, postings and backups. The physical store's options belong to [rrflowLSM](rrflowlsm.md#settings).

## What it is compared with

PostgreSQL, which the owner says RRFlow deconstructs.

- **No PostgreSQL protocol and no SQL exist in the code.** No crate depends on a wire-protocol library; an SQL parser is present only inside the query library rrflowQL uses, and no product source calls it. The [PostgreSQL core profile](../protocol/postgresql.md) is a target: its own words are "Every row below is required target work, not implemented compatibility."
- **Against PostgreSQL's properties**, from the [capability record](../data/rrflowdb-capability.md), eleven rows:

| State | Rows |
|---|---|
| Implemented | time travel; typed schema; roles and grants |
| Implemented, with work named as pending | vector search; full-text search |
| Partial | transactions and ACID; snapshot reads; B-tree and unique indexes; graph |
| Planned | SQL over the wire |
| Out of scope | extensions, procedural languages, triggers, logical replication |

- **ACID today:** one commit at a time for each store, and snapshot isolation only, so write skew is not prevented ([rrflowTX](rrflowtx.md#what-it-is-compared-with)).

Fjall is the reference for the physical store beneath it ([rrflowLSM](rrflowlsm.md#what-it-is-compared-with)).

## How it is proven

Forty-three integration test files, about 190 tests, and about 119 unit tests.

| What is proven | Tests |
|---|---|
| The same answers from rrflowMX and rrflowKV, and from rrflowKV after a reopen | `engine`, `storage_profile_conformance`, `semantic_repository_conformance`, `grounding`, `trace` |
| A commit is all or nothing across families | `semantic_commit_atomicity`, `unified_data`, `unified_catalogue`, `runtime`, `native_index_commit`, `write_admission` |
| Indexes written at commit equal a rebuild | `scalar_lookup`, `lexical_postings` |
| Reads are exact | `direct_read_paths`, `adjacency_reads`, `cold_history_paging`, `bitemporal` |
| Snapshots pin what they read; no lost update | `snapshot`, `control_journal` |
| Backup and archive resume after interruption and refuse tampering | `backup_catalogue`, `logical_archive`, `logical_archive_resilience` |
| Durability under a killed process | `durability`, `writer` |

- **CI:** every candidate that touches the crate runs its tests with default features. The full matrix, on dispatch, adds all features (the Fjall module and the crash tests), named tests on Windows, macOS and native ARM64, and a standalone client example.
- **Examples:** `engine_benchmark`, `ai_hotset_benchmark`, `storage_comparison`, `throughput`, `sparse_latency`, `ground_cost`. No `benches/` folder.

## Not built

| Gap | Owner |
|---|---|
| rrflowDB as the coordinator on top; the six pending dependencies removed | framework, section 4, packages 6 and 7 |
| rrflowKV moved out into its own crate | framework, section 4, package 5 |
| The PostgreSQL core profile: protocol, SQL, transaction semantics | Gate H, H-08 |
| A worker's store created, served and folded by the engine; a fold of objects, of claims appended outside a commit, or of a worker that should go on after the first store moved | [fold journal](../../evidence/change-journals/gate-h/fold-worker-store-20261221.md), not done |
| Proof of ACID against PostgreSQL's capabilities | framework, section 4, package 11 |
| Which PostgreSQL capabilities the first version claims | the owner; framework, section 5, decision 4 |
| Independent writes to different models conflict ([POAM-071](../../poam/rrflow-1.0-alpha/poam-071.md)) | Gate C |
| A rejected commit keeps an intent that cannot be aborted ([POAM-033](../../poam/rrflow-1.0-alpha/poam-033.md)) | Gates C and H |
| Schema constraints at commit load the whole scope ([POAM-034](../../poam/rrflow-1.0-alpha/poam-034.md)) | Gate E |
| BM25 changes written at commit are never applied ([POAM-075](../../poam/rrflow-1.0-alpha/poam-075.md)) | Gate E |
| Retiring a referenced row leaves its relation live ([POAM-072](../../poam/rrflow-1.0-alpha/poam-072.md)) | Gate H |

Two records name a file that no longer exists: the PostgreSQL profile and Gate H cite `rrflow-db/src/transaction.rs`, and the contract is now `rrflow/tx/src/transaction.rs`.

## Read for this page

Read: `lib.rs`, `engine.rs`, `repository.rs`, the runtime repository's commit path and the head of its reads, the keyspace and key grammar modules, the head of every access module and every test file, the capability record in full, the first 150 lines of the PostgreSQL profile, Gate C and Gate H's H-08 rows.

Not read: the bodies of the versioned read, the commit's conflict and constraint modules, the claim, control, function and projection repositories, the archive, backup, object and S3 modules, and test bodies. Nothing was built or run.
