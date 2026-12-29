# rrflowCX

**Status:** active component reference; describes `main` on 2026-12-20 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowcx`
**Owner:** what rrflowCX is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

Knowledge paths: how a project reaches knowledge held in another store, read-only, and keeps what it took current.

- **Crate:** `rrflow/cx`, package `rrflow-cx` (the crate was `rrflow/knowledge` until 2026-12-20).
- **The crate's own words:** "Project-scoped external operator knowledge. RRD owns policy, evidence, and freshness decisions. An adapter owns its external transaction and returns bounded identities plus plan evidence. No type in this crate claims a transaction spanning RRD and the external system."
- **The owner, 2026-12-19:** "rrflowCX - knowledge paths i.e you are migrating from surrealDB or have pinecone nexus, qdrant, you can conect these and extend your reasoning/RAG capabilities and reach while still having it perform in a faster manner".
- **The owner, 2026-12-20:** "rename to DS and then create the knowledgepaths as CX". Until that day the name rrflowCX meant the cluster, which is now [rrflowDS](rrflowds.md).

## What it owns and may use

| | The owner's direction | The code today |
|---|---|---|
| Owns | paths to other stores, used to extend reasoning and retrieval | the model of an external knowledge source, its synchronisation plan and its search plan |
| May use | not stated | `rrflow-core`, `rrflow-vector` |
| Used by | the engine, for a query that needs it | `rrd-engine`, as an optional dependency (`rrd/engine/src/runtime/operator_knowledge.rs`) |

## Public surface

The source model (`model.rs`), synchronisation (`sync.rs`), search over a source (`search.rs`), and, behind the `pgvector-postgres` feature, one adapter with its plan and catalogue (`pgvector_postgres/`, `pgvector_plan.rs`).

## How a read passes through it

Not written from a run: nothing was run through this crate on 2026-12-20. The engine's context assembly, run on a clone of this repository on 2026-12-19, chose among seed, text, vector and graph stages and has no stage that reads an external source.

## Settings

None of its own.

## What it is compared with

The connectors a retrieval product ships for other stores.

## How it is proven

Its own tests: `tests.rs`, `tests/golden.rs`, `tests/sync.rs`, and with the feature `tests/pgvector_golden.rs`; `tests/pgvector_live.rs` needs a live database. Candidate CI builds and tests the feature in its own job.

## Not built

- A path to any store but one kind (pgvector over PostgreSQL), and that one is not in the default build.
- Any connector the owner named. How an outside system is reached, by a definition or by an adapter outside the product, is owned by [ADR-0013](../../../.ai/decisions/0013-adapters-for-outside-systems.md).
- Crawling, or any read of a source that is not a store.
- A stage of context assembly that chooses an external path for a query.
- The "rotation soaks" and the improving of links the owner describes.

## Read for this page

`rrflow/cx/src/lib.rs` (the head), `rrflow/cx/Cargo.toml`, the folder listing, and `rrd/engine/Cargo.toml`. The modules were not read in full.
