# The components running as one engine

**Status:** active component reference; describes `main` at `7125b5da2` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/one-engine`
**Owner:** how one request passes through every component, and where the components do not yet run as one; each [component page](README.md) owns its component, the [framework](../../architecture/code-structure-and-conventions.md) owns the component table, and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

Owner, 2026-12-03: "We need to have this understood that each of these parts of the engine are properly clearly running as one."

## The one engine

One process, the daemon, holds one `RrdEngine`. Every client reaches it through one catalogue of operations. Nothing else may write.

```text
Connectome / CLI / SDK / MCP
        |  HTTP, one catalogue of operations (rrd/contract)
        v
rrd/server      resolves the operation, authenticates, records the audit entry
        v
rrd/engine      RrdEngine: authorizes, takes the read stamp, validates, commits
        |
        +--> rrflowQL       parses, binds, plans and runs a query
        +--> vector search  exact and approximate nearest neighbours
        v
rrflowDB        records, relations, claims, indexes, the runtime log
        v
rrflowTX        the transaction contract: one snapshot, staged writes, one publish
        v
rrflowKV        today a module of rrflowDB over the hot tier only
        v
rrflowLSM       write-ahead log, memtable, segments (disk)
rrflowMX        the same contract in memory (tests only)

rrflowCLD       written by a background task; read by one operation; no query reads it
rrflowDS        contracts and a simulator; no request passes through it
```

## One query

`POST /v1/query`, from the request to the rows.

| Step | Component | What happens | File |
|---|---|---|---|
| 1 | daemon | The path is looked up in the catalogue, the caller is authenticated, and an audit entry is written before and after | `rrd/server/src/http/router.rs`, `http/envelope.rs` |
| 2 | daemon | `RrdEngine` authorizes the caller for the resource, applies the query limits and the data policy | `rrd/engine/src/engine/query.rs` |
| 3 | rrflowQL | The text is parsed | `rrflow/ql/src/syntax/` |
| 4 | rrflowDB | One read stamp is taken: the runtime cursor, the schema and catalogue revisions, and the digest of the log head | `rrflow/db/src/repository/runtime.rs`, `access/runtime_state.rs` |
| 5 | rrflowQL | The query is bound to the catalogue at that stamp, planned, and one way to read the rows is chosen | `rrflow/ql/src/pipeline.rs`, `execute/read_path.rs` |
| 6 | rrflowDB | The rows are read at the stamp: versions, adjacency, a scalar index, or BM25 postings | `rrflow/db/src/access/versioned_read/` |
| 7 | rrflowTX | Every read goes through the transaction contract | `rrflow/tx/src/transaction.rs` |
| 8 | rrflowKV, rrflowLSM | The store reads the memtable, then the segments | `rrflow/db/src/rrflow_kv/transaction.rs`, `rrflow/lsm/src/database/reads.rs` |
| 9 | rrflowQL | The rows become one Arrow table; the DataFusion library filters, sorts, pages and counts | `rrflow/ql/src/execute/run.rs`, `fusion.rs` |
| 10 | daemon | The answer carries the rows, the plan's digest and the evidence of what was read | `rrd/engine/src/engine/query.rs` |

Not on this path: rrflowCLD, rrflowDS, vector search and rrflowMX.

## One committed write

`POST /v1/transactions`, then `preview`, then `commit`.

| Step | Component | What happens | File |
|---|---|---|---|
| 1 | daemon | Begin: the caller is admitted and authorized, a read stamp is taken, and the transaction is saved with it | `rrd/engine/src/engine/transaction.rs` |
| 2 | daemon, rrflowDB | Preview: the mutations are validated and applied in memory over the rows at the stamp. Nothing is published | `transaction.rs`, `rrflow/db/src/repository/runtime/commits.rs` |
| 3 | daemon | Commit: the caller is authorized again, the intent to commit is saved, and a repeated commit returns the stored receipt | `transaction.rs` |
| 4 | rrflowDB | One plan holds everything the commit writes: the records and relations, both directions of every edge, scalar and BM25 index entries, vector versions, the runtime log entry, the audit entry | `rrflow/db/src/access/semantic_commit/plan.rs` |
| 5 | rrflowTX | The plan is staged as one write set and published as one step or not at all | `rrflow/tx/src/transaction.rs` |
| 6 | rrflowKV | The store takes its write lock for the whole commit | `rrflow/db/src/rrflow_kv/transaction.rs` |
| 7 | rrflowLSM | A write to a key changed after the snapshot refuses the commit. Otherwise one batch goes to the write-ahead log, is synced, and is applied to the memtable | `rrflow/lsm/src/database/transactions.rs`, `wal.rs` |
| 8 | daemon | The receipt is stored and returned | `transaction.rs` |

So one commit keeps the data, its graph, its text index, its vector versions and its audit entry together or publishes none of them.

Not in the commit: HNSW and TurboQuant indexes, which are built by their own operations and catch up by reading what changed since they were built.

Not on this path: rrflowCLD, rrflowDS, rrflowQL (except a transaction program, which calls the same begin and commit) and rrflowMX.

## The other paths

| Path | How it runs | Runs as one with the rest? |
|---|---|---|
| Vector search, `POST /v1/vector/search` | `RrdEngine` takes a read stamp, loads the collection, and calls `rrflow/vector`; candidates from an index are reranked with exact vectors read at the stamp (`rrd/engine/src/engine/vector/search/operations.rs`) | Yes for time and visibility: the same stamp. Partly for the language: rrflowQL has a `NEAREST` clause over a vector source (`rrflow/ql/src/syntax/nearest.rs`), which measures every vector exactly, refuses a join and does not use this index (read on 2026-12-26, not run) |
| Text with vectors and graph, `POST /v1/context/assemble` | One stamp; BM25, exact vector scores and graph expansion, fused by reciprocal rank (`rrd/engine/src/engine/context/`) | Yes, in the daemon. It does not go through rrflowQL |
| The retrieval query tree (nearest, keyword, fusion, rerank) | Built in `rrd/engine/src/engine/retrieval_query/`, at one stamp | No client can reach it: it has no operation in the catalogue |
| Cold history | A timer in the daemon reads settled changes from the runtime log, encodes them with rrflowCLD, and writes a file and a receipt (`rrd/engine/src/engine/cold_history/maintain.rs`) | Written from the same log. Read back only by `POST /v1/storage/cold-history/read`; no query reads it, and hot history is never reclaimed |
| Cluster | `RrdEngine` can plan who holds what and return route evidence (`rrd/engine/src/engine/distributed.rs`) | No. Only tests call it; the daemon has no cluster operation, and no request is routed |

## What scopes the data

- **One engine, one engram, one scope.** An installed engine has one storage root and one instance, and every key it writes carries the scope `instance:<id>` (`rrd/engine/src/engine/query.rs`, `rrflow/db/src/keyspaces/runtime.rs`).
- **Domains are labels.** A schema can place a kind or a collection in a domain (`rrflow/core/src/schema/organisation.rs`). No key holds the domain and nothing enforces it; the code says isolation "arrives with its enforcement in H-11d".
- **Namespace, database and tenant are names in the authorization list only** (`rrd/contract/src/identity.rs`). No storage code keys on them, and no operation creates or lists a namespace, a tenant or a domain ([POAM-020](../../poam/rrflow-1.0-alpha/poam-020.md)).
- **One daemon can serve several projects.** Each project has its own engine and its own storage directory, and a request names its project in the `x-rrd-project` header ([public contract](../protocol/public-contract.md#which-project-a-request-is-for)). `RrdHttpServer::bind_projects` builds that server and refuses two projects that would share a directory or a name (`rrd/server/src/http/server.rs`, `projects.rs`); every call into a project passes through one router (`rrd/engine/src/project_router.rs`), which holds the wall between projects ([security reference](../security/authority.md#the-wall-between-projects)). The `rrd-server` executable takes `--project` more than once, publishes a serving record for each, and ends on a stop request to any of them ([server reference](../protocol/server.md#several-projects-in-one-process)). Not built: no operation crosses projects, so nothing yet asks the wall; no operation creates, lists or drops a project or grants a crossing; a project in a process of its own; the global catalogue ([POAM-098](../../poam/rrflow-1.0-alpha/poam-098.md)).

## Where it is not yet one

| The framework's table says | On `main` | Component page |
|---|---|---|
| rrflowKV routes across memory, hot and cold | rrflowKV is a module of rrflowDB over rrflowLSM only. Nothing routes | [rrflowKV](rrflowkv.md) |
| rrflowDB is the coordinator on top, using all the others | Five crates sit above rrflowDB and use it, rrflowQL among them | [rrflowDB](rrflowdb.md) |
| rrflowCLD is the cold tier | A copy of the log that no query reads. It has a format of its own; the installed engine still writes Parquet | [rrflowCLD](rrflowcld.md) |
| rrflowMX is in-memory working state | The daemon never runs on it; tests do | [rrflowMX](rrflowmx.md) |
| rrflowTX owns timestamps and read stamps | The read stamp is issued by rrflowDB, and the client supplies transaction time | [rrflowTX](rrflowtx.md) |
| rrflowDS is the cluster | No request passes through it | [rrflowDS](rrflowds.md) |
| rrflowQL reaches the vector index | Vector search is its own operation | [rrflowQL](rrflowql.md), [vector search](vector-search.md) |

Two costs of the present path, read from the code and not measured:

- **One public commit is at least three physical commits** (the intent, the data, the receipt) **and two audit entries**, each a separate publish.
- **One query opens a storage snapshot for each read it makes.** The reads agree because each checks the read stamp, not because they share a snapshot.

## Read for this page

Read by a delegated reader, file by file, with the hops named above: the query, transaction, cold-history, vector-search, retrieval and distributed modules of `rrd/engine`; the router and envelope of `rrd/server`; the catalogue of `rrd/contract`; the repository, semantic commit, versioned read and store modules of `rrflow/db`; the pipeline and read path of `rrflow/ql`; and the commit and read paths of `rrflow/lsm`. Checked again by search for this page: `rrflow_cld` is called only from the cold-history and query-export modules; `rrflow/ql` has no dependency on `rrflow/vector`; `rrd/server` names no cluster type; the catalogue has no retrieval operation; the domain lookups have no caller outside tests; and no product code constructs the engine on rrflowMX.

Not read: what consumes the commit's outbox. The two costs above are counted from the code; nothing was built, run or measured.
