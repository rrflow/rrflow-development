# Turso capability reference

**Status:** active external-system research; not RRFlow architecture, implementation status, or delivery authority
**Coordinate:** `rrflow://rrflow-instance/data/research/turso-capability-inventory`
**Owner:** what Turso's products do that is a reference input for RRFlow, with the source of each statement
**Reviewed:** 2026-12-21
**How it was read:** by a delegated reader through a fetcher that summarises pages. Wording is paraphrase unless quoted. The pages were not opened a second time, and no source code was read. Section 9 lists what was not verified

The owner named Turso a reference on 2026-12-20 and asked for this research on 2026-12-21 ([owner direction](../../../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)). It is a reference as SurrealDB, Qdrant and PostgreSQL are: no code, dependency or name of it enters RRFlow. The decisions that draw on it are [ADR-0007](../../../decisions/0007-rrflowdb-postgresql-compatibility.md), [ADR-0008](../../../decisions/0008-project-context-store-and-application-database.md) and [ADR-0009](../../../decisions/0009-agent-branches-and-merge.md).

## 1. Products

| Name | What it is | Source |
|---|---|---|
| Turso Database | a rewrite of SQLite in Rust, in-process, compatible with SQLite's SQL, file format and C interface; before its first major version. Announced as Limbo on 2024-12-10 | [repository](https://github.com/tursodatabase/turso), [announcement](https://turso.tech/blog/introducing-limbo-a-complete-rewrite-of-sqlite-in-rust) |
| libSQL | the same team's fork of SQLite in C; still the default engine of the managed service | [what is Turso](https://turso.tech/what-is-turso) |
| Turso Cloud | the managed service | the same |

The repository lists as experimental: a PostgreSQL front end, encryption at rest, incremental view maintenance, full-text search, and several processes sharing one write-ahead log.

## 2. A local copy and its remote

- **Embedded replicas (the older design):** reads from a local file, writes sent to the remote first, replication by 4 kB page frames. Stated costs: one changed byte ships a frame. ([embedded replicas](https://docs.turso.tech/features/embedded-replicas/introduction))
- **Turso Sync (beta since 2025-10-08):** every read and write is local; `push` and `pull` are explicit. A push sends changes row by row; a pull brings pages down. The remote is the truth; there is no sync between peers. ([announcement](https://turso.tech/blog/introducing-databases-anywhere-with-turso-sync), [usage](https://docs.turso.tech/sync/usage))
- **Conflicts:** the default is "last push wins". A pull with local changes not yet pushed rolls back to the last synced state, applies the remote's changes, then replays the local ones, as one step. A hook can rewrite a change before it is pushed, for example sending a counter's difference and not its value. ([conflict resolution](https://docs.turso.tech/sync/conflict-resolution))

## 3. Several writers in one database

- One writer by default. With multi-version concurrency switched on, `BEGIN CONCURRENT` lets writers proceed together. ([concurrent writes](https://docs.turso.tech/tursodb/concurrent-writes))
- Optimistic: versions of rows are kept in memory and conflicts are checked for each row at commit. SQLite's own branch of the same statement checks by page. ([post, 2025-10-06](https://turso.tech/blog/beyond-the-single-writer-limitation-with-tursos-concurrent-writes))
- Snapshot isolation. The writer that loses gets a busy or conflict error and retries in its own code.
- Stated limits: a whole copy of a row for each version; with foreign keys on, a concurrent commit can leave a child row with no parent.

## 4. Many small databases, and agents

- A database is files, not a process: an idle one "costs only storage". A branch is metadata: "New branches share existing segments until they diverge". Branches cannot be merged back. ([what is Turso](https://turso.tech/what-is-turso), [branching](https://docs.turso.tech/features/branching))
- A database for each agent: made by one call, removed by one. Stated drawbacks: queries across databases, and no transaction across agents. ([guide, 2026-07-20](https://turso.tech/blog/a-complete-guide-to-database-per-agent-architecture))
- **AgentFS (beta):** an agent's files in one database file; the host's tree as a read-only base and the database as what was written over it; every tool call recorded in a table with its parameters, result and duration. There is no merge: a command shows the difference, and it is applied by hand. ([introduction](https://docs.turso.tech/agentfs/introduction), [overlay](https://docs.turso.tech/agentfs/guides/overlay), [auditing](https://docs.turso.tech/agentfs/guides/auditing))

## 5. Search

- The Rust engine's vector search is an exact scan; an approximate index is planned. libSQL has an approximate index kept at each write. ([vectors](https://docs.turso.tech/features/ai-and-embeddings))
- Full-text search, experimental, uses the Tantivy library with BM25 scoring; changes are not visible until commit. ([full-text](https://docs.turso.tech/sql-reference/functions/fts))

## 6. PostgreSQL

- An experimental PostgreSQL front end, announced 2026-07-16: PostgreSQL's SQL is parsed into a syntax tree shared with the SQLite front end and compiled to the same bytecode, over the same storage and concurrency. "Today this is a foundation, not a finished product". ([post](https://turso.tech/blog/a-new-modern-version-of-postgres-in-rust))
- Its compatibility list: wire protocol 3, parameters in text form, an emulated system catalogue, unsupported constructs refused. Not supported: views, `MERGE`, `FOR UPDATE`, `LISTEN` and `NOTIFY`, `EXPLAIN`. ([list](https://raw.githubusercontent.com/tursodatabase/turso/main/postgres/COMPAT.md))
- Others that speak PostgreSQL's protocol over their own storage: CockroachDB and YugabyteDB ("the majority of PostgreSQL syntax", each with a list of what is missing). ([CockroachDB](https://docs.cockroachlabs.com/docs/stable/postgresql-compatibility), [YugabyteDB](https://docs.yugabyte.com/stable/reference/configuration/postgresql-compatibility/))

## 7. Storage and testing

- SQLite's file format with a write-ahead log; asynchronous input and output; a deterministic simulator, and a separate fault injector that found a partial-write fault the simulator could not, because the simulator replaces the real input and output. ([announcement](https://turso.tech/blog/introducing-limbo-a-complete-rewrite-of-sqlite-in-rust))
- Change capture: rows written to a table at commit, grouped by transaction. ([change capture](https://docs.turso.tech/tursodb/cdc))

## 8. An agent's memory

One guide: a local file with `memories` and `tasks` tables; each retrieval updates a memory's last-retrieved time and count; memories never retrieved are pruned by age; a correction is a delete and an insert. "There is no single best approach". No source separates a memory store from an application's database. ([guide](https://docs.turso.tech/guides/ai-memory))

## What it gives RRFlow

| Turso does | RRFlow boundary | Reading |
|---|---|---|
| One compiler and execution under a SQLite and a PostgreSQL front end; unsupported syntax refused | rrflowQL, rrflowDB | the shape of [ADR-0007](../../../decisions/0007-rrflowdb-postgresql-compatibility.md) |
| Writers checked by row at commit, the loser told and retrying | rrflowTX, rrflowKV | RRFlow's rule for a late writer already checks by identity; this is the way past the single writer slot |
| A copy that shares storage with its origin until it diverges | rrflowLSM, rrflowKV | a worker's store is a whole copy today ([ADR-0009](../../../decisions/0009-agent-branches-and-merge.md)) |
| Local work replayed on top of what was pulled | rrflowDB fold | how a worker would catch up with the project |
| A hook that rewrites a change so that it merges | rrflowDB fold | one way to resolve a conflict instead of refusing it |
| Tool calls recorded in the same store as the work | the engine's host sessions | RRFlow records that a session's events happened; not yet the files they changed |
| Memories carrying when and how often they were retrieved | the building store ([ADR-0008](../../../decisions/0008-project-context-store-and-application-database.md)) | the owner's "refreshing old neurons" |
| A simulator and a fault injector below it | rrflowLSM tests | RRFlow has crash tests; no simulator |

Not taken: replication by page frames; SQLite's file format, journal modes and busy errors; "last push wins"; any of its dependencies.

## 9. Not verified

- Turso's site says it "has been part of Supabase since October 2026"; the other company's announcement was not opened.
- The last fifth of the PostgreSQL compatibility list was not read.
- Where the full-text index is stored; whether both front ends can open the same file.
- Every statement here rests on one reading of the page it cites.
