# Agent branches, time travel, filtered vectors and the storage baselines: engineering plan

**Status:** active proposed engineering plan; changes no gate or POA&M status. Every increment waits for the owner's decisions in [section 8](#8-decisions-the-owner-makes)
**Coordinate:** `rrflow://rrflow-instance/data/work-package/agent-branches-time-travel-filtered-vectors`
**Owner:** the [owner direction of 2026-12-05](storage-features-owner-direction-20261205.md); carries kernel packages K1, K10 and K12 of the [kernel contract](kernel-contract.md) for these subjects. The [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority
**Verified against:** `main` at `bea3c2c` on 2026-12-05, and branch `claude/project-thread-iuckna` (PR #563) for the capability coverage list. Nothing was built or measured for this plan; every number is quoted from the record named beside it

## 1. What the owner asked for

Three features, each "fully implemented as a true senior dev would", measured in "an internal build that has quality visuals that make it easy to identify performance and optimizations, so we can get a real baseline":

1. **Branch per AI agent:** a cheap copy of a project's state per agent session, thrown away or merged.
2. **Time travel:** query or roll back to any moment, on rrflowTX ("rrflowTX for our tt time transactions").
3. **First-class filtered vector search**, learned from Qdrant and authored natively.

And two baselines: **rrflowLSM** "aiming to beat fjall first benchmark", and **rrflowCLD** with "paraquet/vortex interchangeable so we can determine the best one to absorb and make native".

Rules that bind every increment: one increment is one pull request and one decision; Qdrant and fjall are studied, never depended on or copied, and their names stay out of engine product files; vectors are evidence, not truth; RRFlow has its own accounts and access ([owner, 2026-12-07](access-and-query-owner-direction-20261207.md)); pre-release means the old path is replaced, not kept beside the new one.

## 2. What exists today, per crate

Built means a test exercises it on `main`. Partial means part of the behaviour exists. Missing means no code does it.

| Crate | Built | Partial | Missing, for these features |
|---|---|---|---|
| **rrflowTX** (`rrflow/tx`, 691 lines) | `StorageTransaction` trait: snapshot reads, ordered scans, reverse scans, staged writes, commit with `Durability::{Authoritative, Buffered}`, rollback (`src/transaction.rs`); `MxTransaction` over rrflowMX (`src/mx.rs`); snapshot isolation with first-committer-wins | — | No commit timestamp: transaction time is supplied by the client ([POAM-096](../poam/rrflow-1.0-alpha/poam-096.md)). No read stamp, no named or long-lived transaction, no savepoints, no serializable isolation, no `config.rs` |
| **rrflowMX** (`rrflow/mx`, `src/store.rs` 137 lines) | Ordered in-memory multi-version store: `get`, `scan`, `publish` at a snapshot sequence; refuses a publish whose key changed after the snapshot | — | One `Mutex` over every read and write; versions are never removed, so memory grows with every write. PR #563's list: 10 of 29 SurrealMX rows built, 3 partial, 16 missing |
| **rrflowLSM** (`rrflow/lsm`, about 39,700 lines) | WAL, memtable with copy-on-write generations, segment format v6 (row groups of 2,048 rows or 64 KiB, Bloom filters at 10 bits and 7 hashes, SHA-256 per page, adaptive LZ4), leveled compaction, page cache, named checkpoints that pin a content-addressed manifest (`Database::checkpoint`, `src/database/flush.rs:139`; `src/manifest/publish.rs:85`), snapshot bundle export and atomic install (`src/snapshot_bundle.rs`) | Fjall parity: 43 of 84 Fjall capabilities, 22 partial, 19 absent ([parity list](../reference/storage/rrflowlsm-fjall-parity.md), 2026-11-20). Page cache under one global lock | Fjall's own published workloads have never been run against it. No background flush or compaction thread, no compaction strategy choice, no key-value separation, no tree per keyspace (parity rows 48, 52, 53, 56, 68, 69, 78, 1 to 5) |
| **rrflowCLD** (`rrflow/cld`, about 3,500 lines) | One port, `ColdStorageBackend` (format, encode, decode); `HistoryFormat::{Rrflow, Parquet, Vortex}`: native `RRCLD001` always, Parquet in the default build, Vortex behind `cld-vortex` (pinned `=0.93.0`). Measured 2026-11-20: Vortex decodes faster, Parquet is smaller and encodes faster | A second comparison port, `columnar::ColumnarFormat`, with `ParquetReference` and `VortexReference`; `examples/columnar_comparison.rs` has no native arm | The native format has never been measured. Installed default is Parquet, zstd level 3 ([POAM-090](../poam/rrflow-1.0-alpha/poam-090.md)). No query reads cold data |
| **rrflowKV** (still inside `rrflow/db`) | Ordered keyspaces, bitemporal histories, snapshot handles with a TTL and retention pins (`src/repository/runtime/snapshots.rs`: `open_snapshot`, `release_snapshot`, `retention_pins`, `read_versioned`) | Reads at a past cursor work, but read every stored version of a key (`src/access/versioned_read/reads.rs`) | One engine-wide commit cursor: writers on unrelated rows cannot both commit ([POAM-071](../poam/rrflow-1.0-alpha/poam-071.md)). No branch or fork of any kind |
| **rrflowQL** (`rrflow/ql`) | Every query requires `AT VALID <millis> KNOWN <cursor\|HEAD>`; a known cursor past the captured head is refused (`src/plan/binding.rs`); the schema in force at the known cursor is used; indexes newer than `KNOWN` are not used (`tests/index_catalogue.rs`); results are stable across reopen (`tests/query.rs`, `valid_time_and_known_at_are_stable_across_profiles_and_rrflow_kv_reopen`) | Historical reads replay retained changes, so their cost grows with history. PR #563 adds exact nearest-neighbour search (4 metrics) and hybrid search | `KNOWN` takes a log cursor only, never a clock time. Claims read on valid time only (`as_of`, `claim_as_of`) |
| **Rollback** (`rrd/engine/src/engine/rollback.rs`, 219 lines) | — | `plan_forward_rollback` builds a forward compensation (records, relations and retirements only) from a graph-snapshot diff, with a `historical-rollback` evidence claim; contract types in `rrd/contract/src/commit.rs` | Not wired to any operation; no test runs it; it replays every change from cursor 0, so its cost is the whole history |
| **Vector** (`rrflow/vector`) | Exact search by default; HNSW with AVX2 and NEON kernels; TurboQuant at 4, 2, 1.5 and 1 bit; payload index definitions (`src/collection/catalogue.rs:70-96`) | The filter is checked during the layer-0 walk: a node that fails it is still expanded but never returned (`src/hnsw/graph.rs:281`, `eligible`). The visited set is a `BTreeSet` per search | Search never reads a payload index. No cardinality estimate, no filter-first path, no extra graph links per filter value, no two-hop expansion. Measured 2026-11-11 at 20,000 x 384: Qdrant 0.89 ms and 3,872 queries a second with 8 clients, RRFlow HNSW 5.92 ms and 310; on 113,000 x 512 real embeddings with 8 clients, Qdrant 9,420 and RRFlow 284 ([vector search page](../reference/components/vector-search.md)) |
| **Lab** (`lab/`) | LabReport v1 (`lab/core/src/report.rs`): systems, dimensions, metrics with a direction, observations with low and high, verdicts, and `Curve`, `Bars` and `Table` views; the runner's `studies` and `compare` commands | 61 result files in `eval/results/`, written by several harnesses in more than one shape | No stored baseline per revision, no delta or regression view, no gate definitions, no renderer. No crate has the framework's `dev` feature |

**Branch per agent: nothing exists.** The foundations do: immutable content-addressed segments, checkpoints that pin a manifest, copy-on-write memtable generations, snapshot handles with a TTL and retention pins.

**Time travel: reads are built but slow; rollback is a plan nobody calls.** A read at any past cursor is correct and tested, and costs the whole retained history. There is no wall-clock "as known at", no retention horizon, and no wired rollback.

**Filtered vectors: correct but unplanned.** The filter is honoured, but the engine walks the graph the same way at 1% selectivity as at 90%, which is where graph search loses recall (section 3).

## 3. What Qdrant does for filtered search, and what RRFlow takes from it

Read on 2026-12-05: Qdrant's indexing and search documentation, its filterable-HNSW article (`qdrant.tech/articles/filterable-hnsw/`, 2019) and its ACORN measurements (Qdrant v1.18.2). Qdrant's source was not read: this session can reach only this repository. Nothing is copied; each technique is re-authored on RRFlow's types, transaction authority and budgets, and only after its increment's gate shows it is needed.

| Technique | How Qdrant does it | Measured by Qdrant | RRFlow increment |
|---|---|---|---|
| Payload indexes | Typed per field: keyword, integer (lookup, range), float, bool, geo, datetime, uuid, full text; flags for tenant and principal fields; memory placement per index | — | V1 |
| Cardinality estimate and filter-first | The planner estimates how many points pass the filter from the payload indexes. Below a threshold (`full_scan_threshold`, default 10,000 KB, where "1 KB = 1 vector of 256 dims") it scores the passing points exactly; above it, it walks the graph and skips failing points | — | V2 |
| Extra graph links per filter value | While building HNSW, add links among points that share an indexed field value, so the graph stays connected inside each value's subset. Links are per field, not per combination of fields. `payload_m` sets their degree; default M is 16 | 1M points: at 1% single-keyword selectivity, plain graph search recall 0.1%, with extra links 99.8% at 1.0 ms. Build time 116 s rises to 507 to 652 s (4.4 to 5.6 times) | V4 |
| Two-hop expansion at query time (ACORN-1) | When a neighbour fails the filter, also look at its neighbours. Opt-in per query; used only below `max_selectivity` 0.4 | 4% two-keyword intersection: extra links alone 63.7% recall; planner plus two-hop 99.9% at 13.9 ms. 20% single keyword: plain 62.9%, two-hop 98.9% at 4.4 ms, extra links 94.8% at 1.2 ms | V5 |
| Why graphs fail under filters | Percolation: a random graph falls apart when the kept fraction drops below about 1 over its average degree. Numeric ranges are bucketed into equal-count ranges, geo into geohash cells, so each gets links like a keyword value | — | V4 design note |

What this means for RRFlow: today's walk (rejected nodes expanded, never returned) behaves like the "plain" row, so recall at low selectivity is expected to collapse. That is a prediction, not a measurement; V0 measures it first.

## 4. What fjall publishes, and what rrflowLSM must beat first

Read on 2026-12-05: the fjall 3.0 announcement (`fjall-rs.github.io/post/fjall-3`) and the older harness `rust-storage-bench` on GitHub. fjall's own code is not read or copied.

fjall's published setup: AMD Ryzen 9 9950X3D, memory capped at 8 GB with systemd, ext4 on a Kingston DC2000B NVMe drive, the mimalloc allocator. It compares fjall 3, sled, ReDB, SQLite, LMDB (heed) and RocksDB. Its workloads, in the order published:

1. **Eventually durable writes with point reads (YCSB-A-like).** 10 million key-value pairs loaded first; then 50% random point reads and 50% random updates; 16-byte keys, 100-byte values; 2 GB of cache. Reported: memory, write amplification, space amplification, write rate, point read latency.
2. **Synchronous writes with point reads (YCSB-B-like):** 95% reads, 5% writes, each write synced.
3. **4 KB random values with point reads:** Zipfian keys, key-value separation on.
4. **Medium database, YCSB-B-like:** 100 million pairs, 200-byte values.
5. **Feed:** prefix scans over recent items.

**Decided 2026-12-06 (D1): "fjall first benchmark" is fjall's published workload 1.** The owner's words: "fjall's published one". It is fjall's own first published number, so anyone can check a win. RRFlow's existing comparison (`rrflow/db/examples/storage_comparison.rs`) is a different, semantic workload: claims with indexes, through rrflowKV ([journal](../evidence/change-journals/gate-c/rrflowkv-vs-fjall-comparison-20261120.md)). On it rrflowKV led on write rate, recovery and bytes, and trailed on reads after maintenance (0.64 to 0.81 of Fjall at first; after fixes, level up to 70,000 claims and 23% behind at 1 million), with peak memory 1.43 times Fjall's at 1 million. That semantic comparison stays as a second measurement; it is not the bar for Phase 1.

## 5. Benchmark rules for every gate

A gate names: the metric, the baseline (a reference system on the same machine, or the last accepted RRFlow revision), the pass bar, and the run shape. These rules hold for all of them:

- **Same machine, same run.** A reference system and RRFlow run back to back on the same host, same file system, same memory cap. A number from another machine is context, never a baseline.
- **Repeat and report the spread.** At least five trials; the gate compares medians, and fails as "inconclusive" when the two systems' low-to-high ranges overlap and the bar asks for a win. Five trials is the proposed default (decision D12).
- **Release build, named configuration.** Every report records the revision, build profile, configuration digest, host and kernel in LabReport `environment` and `identities`.
- **Regression gate on every later increment.** Once a gate passes, its result becomes that metric's baseline. A later increment that moves it the wrong way by more than the noise band fails, whatever else it improves (threshold: decision D12).
- **Correctness first.** Every speed gate has a differential check: the same answers as the slow path or the reference, on the same data. A faster wrong answer fails.

## 6. Phases and increments

Each increment is one pull request with one decision in it. The order inside a phase is fixed; phases can run side by side where the dependency column allows. "R" is the reference system named in the row.

### Phase 0: measure first (the dashboard and the baselines)

Nothing below can show a win until this exists. The dashboard design is in [its own plan](benchmark-dashboard-engineering-plan.md).

| # | Increment | Decision in it | Gate: metric, baseline, pass bar |
|---|---|---|---|
| B1 | Run store and gate verdicts: Lab writes each LabReport v1 to a run store keyed by revision and benchmark, and evaluates gate definitions into verdicts | where runs are kept and what a gate file holds | A gate run twice on one revision gives the same verdict; a planted 20% slowdown turns a pass into a fail |
| B2 | First dashboard view in the internal build: scorecard, trend over revisions, RRFlow beside the reference | which client renders first (D11) | Every view of B1's report renders from the report alone; no number is typed into the client |
| B0 | (Paths as of this plan's date; the baseline has since moved to `rrflow/kv`, see [the harness page](../reference/storage/rrflowkv-benchmark-harness.md).) Move the Fjall comparison arm out of `rrflow-db` into the Lab: `rrflow/db/src/fjall_baseline.rs` (353 lines), `rrflow/db/tests/fjall_baseline.rs` and `rrflow/db/examples/storage_comparison.rs` (647 lines) move to a Lab crate; the `fjall-baseline` feature and the optional `fjall` dependency leave `rrflow/db/Cargo.toml`; the architecture test in `rrd/engine/tests/workspace_architecture/storage.rs` changes from "only rrflow-db may declare Fjall" to "only the Lab may declare Fjall, and no product crate depends on that Lab crate"; `.github/workflows/rrflow-lsm-benchmark.yml` runs the moved comparison | D2, decided | `cargo tree` for every product crate shows no `fjall`; the moved comparison reproduces the 2026-11-20 `standard` profile ratios within its recorded spread; the architecture test fails when a product crate declares Fjall |
| B3 | Port fjall's workload 1 (YCSB-A-like) into `lab/benchmarks` as a native workload, run on rrflowLSM directly (no rrflowKV layer) and on Fjall through the existing comparison arm | none (D1 decided: workload 1; D2 decided: B0 lands first) | Not a pass bar: this increment records the first baseline. Done when five trials of both systems are in the run store with spread |
| B4 | Vector filter baseline (V0): filtered recall and speed on the 20,000 x 384 and 113,000 x 512 sets at 1%, 5%, 20% and 50% selectivity, single field and two-field intersection, RRFlow and Qdrant through the Lab's existing adapter | which selectivities and datasets count | Recorded baseline; done when every cell has recall@10, queries a second at 1 and 8 clients, and p50/p99 latency |

### Phase 1: rrflowLSM beats fjall's first workload

Which parity gap to close is decided by what B3 shows, not in advance. The parity list's build order and the measured 2026-11-20 gaps make these the likely first three.

| # | Increment | Decision in it | Gate (R = Fjall 3.1.8, workload 1) |
|---|---|---|---|
| L1 | Background flush and compaction off the write path (parity rows 52, 53, 56, 78) | thread count and budget, as configuration | Write rate at least R's; point-read p99 no worse than before L1 |
| L2 | Page cache without one global lock (sharded or lock-free) | sharding scheme | Point-read p50 and p99 at or below R's at 1 and 8 reader threads |
| L3 | Compaction strategy as configuration (row 48): leveled and tiered, chosen per keyspace | default strategy | Write amplification and space amplification at or below R's |
| L4 | The remaining four fjall workloads in the Lab, each with its own gate | none | Each recorded; a loss opens a POA&M item rather than blocking |

**Phase 1 is done** when rrflowLSM meets or beats Fjall on all five reported metrics of workload 1 (memory, write amplification, space amplification, write rate, point-read latency), in the median of five trials, outside the noise band, on one host. If a metric cannot be won without a format change, that change is its own increment with its own decision.

### Phase 2: rrflowCLD, Parquet against Vortex against native

| # | Increment | Decision in it | Gate |
|---|---|---|---|
| C1 | One port: fold `columnar::ColumnarFormat` into `ColdStorageBackend` and give the comparison a native `RRCLD001` arm, so all three formats run the identical workload | none (removes a duplicate) | All three formats encode and decode the same data set to identical rows; the comparison reports encode and decode MB/s, bytes, point-read and scan latency, and peak memory, five trials each |
| C2 | Owner picks the criteria and the winner | D3 | The decision is written into this plan and the owner direction record |
| C3 | Absorb: re-author the winning format's decisive techniques (per C1's per-column breakdown, not assumed in advance) into `RRCLD001`, one technique per pull request | which technique next | Native at least matches the winner on the criteria D3 picks, on C1's workload |
| C4 | The losing format, and then both, leave the product build if D4 says so; the comparison arm moves to the Lab | D4 | Product build has no Parquet or Vortex dependency; the Lab still runs all three |

### Phase 3: time travel on rrflowTX

| # | Increment | Decision in it | Gate |
|---|---|---|---|
| T1 | History index: a read at a past cursor seeks to the newest version at or before that cursor, instead of reading every version of the key | index layout in rrflowLSM segments or a side keyspace | Point read at a cursor 1,000, 100,000 and 1,000,000 changes back: p50 within 2 times of a head read at every depth (baseline: today's replay, recorded first). Differential: identical rows to today's path on the existing reopen test and a randomised history |
| T2 | Commit time owned by rrflowTX: the engine stamps each commit with a monotonic time, and `KNOWN AT <time>` resolves to the last cursor at or before it | D5 (closes POAM-096 if accepted) | Resolving a time to a cursor costs under 10 microseconds at 1 million commits; two engines replaying the same log resolve every time to the same cursor |
| T3 | Claims become bi-temporal on the transaction axis: `claim_as_of` takes valid time and known time | D6 | Every claim query in `rrflow/ql/tests/query.rs` gives the same answer at `KNOWN HEAD`; a claim corrected later reads its old value at the earlier known time |
| T4 | Retention horizon: versions older than the horizon and not pinned are reclaimed by compaction (also MX row "version cleanup", increment M3 of PR #563) | D7 | Space amplification after 10 updates per key falls to within 1.2 times of one version per key past the horizon; a pinned snapshot still reads correctly |
| T5 | Rollback wired as an operation, starting from the nearest checkpoint instead of cursor 0, covering every data family the store holds | D8 | Planning cost proportional to changes since the target, not total history: rollback of the last 1,000 changes plans in the same time at 10,000 and 1,000,000 total changes, within 1.5 times. Differential: a rolled-back store reads the same as the store at the target cursor, for every family |

### Phase 4: a branch per agent

The design that the foundations allow: a branch is a **pinned base** (a manifest checkpoint and its cursor) plus a **private overlay** that holds only the branch's own writes. Reads look in the overlay first, then the base. Nothing is copied when a branch opens, which is what makes it cheap. The overlay is the natural home for rrflowMX's in-memory store ("rrflowMX in memory"), spilling to rrflowLSM when it outgrows its budget; that placement is decision D10, because what MX is remains open conflict 1.

| # | Increment | Decision in it | Gate |
|---|---|---|---|
| A1 | Open and read a branch: pin a base, create an empty overlay, read through both | D9 (scope and lifetime) | Opening a branch costs under 1 ms at 100,000 keys and at 10 million keys, within 1.2 times of each other (the 2026-12-03 text says "microseconds"; this is the first bar). Branch reads within 1.1 times of main reads on B3's workload. An idle branch holds under 64 KB |
| A2 | Write and discard: writes stay in the overlay; discard drops it and releases the pin | D10 (overlay placement) | Main's write rate with 64 branches writing is within 10% of main alone (branches never touch main until merge). Discard frees every overlay byte, checked by the store's own accounting |
| A3 | Merge: replay the overlay onto main's head as one forward transaction; a key written on both sides since the base is a conflict, reported, never overwritten; the merge records an evidence claim naming the branch, its base and the resulting cursor | D9 (conflict rule) | Merge of 10,000 overlay writes completes as one commit; a randomised test of concurrent branches gives the same final state as running their transactions one after another in merge order, or reports a conflict |
| A4 | Branch from a past moment: the base is any retained cursor (needs T1 and T4) | none | Opening a branch at a cursor 1,000,000 changes back meets A1's bar |
| A5 | Many agents: N branches open, writing and merging (1, 8, 64) | none | Merge throughput and conflict rate recorded per N; main's read p99 within 10% of no branches |

Branches do not need the one engine-wide commit cursor to change (POAM-071), because branch writes never commit to main until merge; merges serialise through the existing single writer. If A5 shows merges queueing, POAM-071 is the next increment, not a branch workaround.

### Phase 5: native filtered vector search

| # | Increment | Decision in it | Gate (R = Qdrant on the same host, B4's matrix) |
|---|---|---|---|
| V1 | Payload indexes that search reads: keyword, integer, bool first; built inside the commit that writes the payload, from the declared schema | which index types first | Index lookups return exactly the points the filter would accept, on B4's data |
| V2 | Cardinality estimate and the filter-first path: below a configurable threshold, score the passing points exactly; above it, walk the graph | default threshold | Recall@10 at least 0.99 at 1% selectivity; at 5% and above, recall@10 at least 0.95. `EXPLAIN` names the chosen path, the estimate and the actual count |
| V3 | Search speed before filters: a reusable visited pool in place of the per-search `BTreeSet`, compact neighbour lists | none | Unfiltered 8-client queries a second at least 2 times today's 310 at 20,000 x 384, recall unchanged (bar: D13) |
| V4 | Extra graph links per indexed value, only for fields the schema marks filterable | D14 (which fields, build-time budget) | Recall@10 at least 0.95 at 5% single-field selectivity on the graph path; build time at most 5 times the plain build |
| V5 | Two-hop expansion for multi-field filters at low selectivity, chosen by the planner | D14 | Recall@10 at least 0.99 on the 4% two-field intersection; p99 recorded beside R |
| V6 | rrflowQL `NEAREST ... WHERE` pushes the filter into the vector plan instead of filtering after (builds on PR #563's exact nearest-neighbour operator) | none | The same rows as exact search with the filter applied, at the recall the query asks for; `EXPLAIN` shows the pushed filter |

**Phase 5 is done** when every cell of B4's matrix meets its recall bar and RRFlow's latency and throughput are recorded beside Qdrant's on the same host. Matching Qdrant's speed is the competitive bar the owner sets (D13); this plan does not assume it.

### Dependencies and proposed order

B0 and B1 first, side by side; then B2, B3 and B4 side by side. Then Phase 1 and Phase 5 can run in parallel (different crates). C1 can start any time. T1 before A4; T4 before A4; A1 to A3 need only B3's workload. Proposed overall order, owner to confirm (D15): B0, B1, B2, B3, B4, then L1 and V1 to V2 in parallel, then T1, A1 to A3, then the rest.

## 7. Coordination with other open work

- **PR #563** (rrflowQL coverage, rrflowMX coverage): this plan reads its coverage list and does not edit it. Its M1 to M3 increments overlap T4 (version cleanup) and A2 (overlay in rrflowMX); whichever lands first owns the shared code, and the other builds on it.
- **Kernel contract K10** already asks for identical Vortex and Parquet workloads; C1 is that work. **K12** owns Connectome's Lab routes; B2 is its first view. **K1** owns per-layer timing; the dashboard shows it once it exists.

## 8. Decisions the owner makes

D1 and D2 were decided by the owner on 2026-12-06; the rest are open.

| # | Decision | Options | Proposed | Blocks |
|---|---|---|---|---|
| D1 | What "fjall first benchmark" means | fjall's published workload 1 (YCSB-A-like); RRFlow's own semantic comparison; both | **Decided 2026-12-06:** fjall's published workload 1 ("fjall's published one") | B3, Phase 1 |
| D2 | Fjall as an optional dependency of `rrflow-kv` for comparison ([where it lives](../reference/storage/rrflowkv-benchmark-harness.md#fjall-comparison-baseline)) | keep behind `fjall-baseline`; move the arm into the Lab | move into the Lab | B3 |
| D3 | What decides rrflowCLD's winner | decode speed (AI reads), bytes on disk, encode speed, a weighted mix | decode speed and point-read latency first, bytes second | C2 |
| D4 | Whether Parquet and Vortex leave the product build after C3 | both leave; winner stays as an import format; both stay as features | both leave the product, both stay in the Lab | C4 |
| D5 | Who sets known time | rrflowTX stamps each commit (engine time); client supplies it (today) | engine time | T2 |
| D6 | Claims bi-temporal on the transaction axis | yes; valid time only (today) | yes | T3 |
| D7 | History retention horizon | keep everything; a time window; a version count; per keyspace | per keyspace, default a time window, as configuration | T4, A4 |
| D8 | Which data families rollback covers | records and relations (today's planner); every family the store holds | every family | T5 |
| D9 | Branch scope, lifetime and merge conflict rule | per agent session or per task; TTL or explicit close; conflict on any key written on both sides, or schema-aware | per agent session, TTL plus explicit close, any shared key is a conflict | A1, A3 |
| D10 | Where a branch overlay lives (touches open conflict 1, what rrflowMX is) | rrflowMX in memory, spilling to rrflowLSM; rrflowLSM only | rrflowMX with spill | A2 |
| D11 | Where the dashboard renders first | Connectome dev-only route (K12); a static page the Lab writes | Connectome, see the dashboard plan | B2 |
| D12 | Trials per run and the regression threshold | 3 or 5 trials; fixed 5% or each metric's measured noise | 5 trials, measured noise band | every gate |
| D13 | The competitive bar against Qdrant | match recall only; match recall and reach a fraction of its speed; match both | recall first, speed bar set after V3 | V3, Phase 5 |
| D14 | Which fields get extra graph links, and the build-time budget | every keyword field; schema-marked only; none (two-hop only) | schema-marked only, build at most 5 times | V4, V5 |
| D15 | Phase order | as proposed in section 6; time travel and branches before LSM | as proposed | all |

## 9. What this plan did not do

- It built and ran nothing. Every speed in it is quoted from an earlier record or from Qdrant's and fjall's own publications.
- Qdrant's and fjall's source code was not read (this session reaches only this repository); their published documentation was.
- The bodies of `rrflow/lsm`'s compaction and cache, rrflowKV's versioned-read internals beyond the read entry points, and the vector exact search, quantizers and catalogue were not read in full.
