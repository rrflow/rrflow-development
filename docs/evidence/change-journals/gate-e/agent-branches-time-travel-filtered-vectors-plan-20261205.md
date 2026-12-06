# Plan for agent branches, time travel, filtered vectors and the storage baselines

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-e/agent-branches-time-travel-filtered-vectors-plan-20261205`

**Owner:** the [agent branches, time travel and filtered vectors plan](../../../roadmap/agent-branches-time-travel-filtered-vectors-engineering-plan.md), the [benchmark dashboard plan](../../../roadmap/benchmark-dashboard-engineering-plan.md) and the [owner direction of 2026-12-05](../../../roadmap/storage-features-owner-direction-20261205.md). Filed under Gate E because filtered vector search is its largest part; it also spans Gates C (rrflowLSM, rrflowCLD) and F (time travel)

**Starting revision:** `main` at `bea3c2c`.

## Why

- Owner, 2026-12-05, relayed from their own chat: "Lets get these fully planned out so they are fully implemented as a true senior dev would where we have an internal build that has quality visuals that make it easy to identify performance and optimizations, so we can get a real baseline put together for the user." The full words are in the owner direction record.

## Change brief

- **Current behaviour:** no record plans branch per agent, wall-clock time travel or filtered vector search, and no record says which fjall benchmark rrflowLSM must beat or how a Parquet, Vortex and native rrflowCLD comparison decides a winner.
- **Target behaviour:** one owner direction record, one phased plan in which each increment is one pull request with one decision and a benchmark gate (metric, baseline, pass bar), and one design for the first dashboard increment. Fifteen decisions are listed for the owner. D1 answered 2026-12-06: "fjall's published one" (fjall's published workload 1 is rrflowLSM's first bar). D2 answered 2026-12-06: "Move it to the Lab" (new increment B0 moves the Fjall arm out of `rrflow-db`; not done in this pull request, which stays records only).
- **Scope:** three new files under `docs/roadmap/`, three rows in `docs/roadmap/README.md`, this journal and its generated index. No code. No file that PR #563 changes.
- **Failure oracle:** `check_documentation.py` refuses a record without its header fields or with a broken link.
- **Research decision:** read Qdrant's indexing and search documentation, its filterable-HNSW article and its ACORN measurements; the fjall 3.0 announcement and the `rust-storage-bench` harness. Reference only; no source read or copied, and neither name enters a product file.
- **Trace and debugging decision:** none; nothing runs.
- **Stop conditions:** a claim about the code that no file read supports is written as not read.

## Findings

- **Branch per agent:** no code. Foundations: content-addressed manifests and named checkpoints in `rrflow/lsm` (`src/database/flush.rs:139`, `src/manifest/publish.rs:85`), copy-on-write memtable generations, snapshot handles with a TTL and retention pins (`rrflow/db/src/repository/runtime/snapshots.rs`).
- **Time travel:** reads at past cursors are tested and correct but read every stored version (`rrflow/db/src/access/versioned_read/reads.rs`); `KNOWN` takes a cursor, never a time (`rrflow/ql/src/plan/binding.rs`); the client supplies transaction time (POAM-096); claims read on valid time only. `plan_forward_rollback` (`rrd/engine/src/engine/rollback.rs`) is called by no operation and run by no test, and replays from cursor 0.
- **Filtered vectors:** the filter is checked in the layer-0 walk, where a rejected node is still expanded but never returned (`rrflow/vector/src/hnsw/graph.rs:281`); payload index definitions exist (`rrflow/vector/src/collection/catalogue.rs:70-96`) and search never reads them; the visited set is a `BTreeSet` per search.
- **rrflowLSM and fjall:** the existing comparison is a semantic claim workload; fjall's own first published workload (YCSB-A-like, 10 million keys) has not been run.
- **rrflowCLD:** two comparison ports exist (`ColdStorageBackend` and `columnar::ColumnarFormat`); the comparison example has no native arm, so the native format has never been measured.
- **Lab:** LabReport v1 can carry every gate result without a schema change; there is no run store, baseline or renderer.
- **Fjall dependency:** `rrflow/db/Cargo.toml` pins `fjall = "=3.1.8"` behind `fjall-baseline`. The move touches about 1,000 lines in the store, its test and the comparison example, plus the architecture test that pins Fjall to `rrflow-db` and the benchmark workflow, so it is its own package (B0), not part of this records-only pull request.

## Verification

| Command | Result |
|---|---|
| `python3 scripts/knowledge/render_navigation.py` | see the pull request |
| `python3 scripts/ci/check_documentation.py` | see the pull request |
| `python3 scripts/ci/check_architecture.py` | see the pull request |

## Not run

- No build, test or benchmark: the change is records only.
