# rrflowQL

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowql`
**Owner:** what rrflowQL is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

The query language: RRFlow's own, not SQL. Every query names the time it asks about and what was known when.

- **Crate:** `rrflow/ql`, package `rrflow-ql`.
- **The crate's own words:** "rrflowQL syntax, deterministic binding, planning, and execution. The implementation begins from exact, typed semantic version ranges at one authenticated read stamp. […] DataFusion evaluates the resulting rows but never owns transactional state." (`src/lib.rs`)
- **The owner's table, 2026-11-26:** "Lexer, parser, AST, DataFusion logical/physical planner, and graph/relational query execution", depending on rrflowKV, rrflowTX and rrflowMX.
- **The owner, 2026-11-30:** "the relationships, the vectorDB all working with rrflowQL graph reasoning".
- **The owner, 2026-12-02,** when Connectome had to page, sort and count for itself: "you need to change the engine".

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | lexer, parser, planner, execution | all four, plus the index catalogue, BM25 artifacts, live queries and a GraphQL adapter |
| May use | rrflowKV, rrflowTX, rrflowMX | `rrflow-db`, `rrflow-tx`, `rrflow-arrow`, `rrflow-core`. The dependency on `rrflow-db` is recorded as pending removal; rrflowKV is not a crate yet |
| Used by | rrflowDB | `rrd-engine` |

## Public surface

| Purpose | Names |
|---|---|
| Syntax | `parse`, `parse_transaction_program`, `Query`, `Source`, `Condition`, `OrderKey`, `Projection` |
| Binding and planning | `Catalog`, `bind`, `BoundQuery`, `plan`, `PhysicalPlan`, `PlanExplanation`, `CandidatePath` |
| Execution | `execute`, `ExecutionBudget`, `QueryExecution`, `StampedQueryPipeline` (the engine's entry) |
| Live queries | `poll_live_query`, `LiveQueryBudget`, `LiveQueryDelta` |
| GraphQL | `bind_graphql`, `lower_graphql`, `derive_graphql_schema` |
| Indexes and BM25 | `IndexCatalogue`, `IndexDefinition`, `IndexKind`, `Bm25Artifact` |

## The language today

```
[SELECT <fields and totals>]
FROM <record|relation|event|series|geo|vector>:<type>
   | traverse:<relation> START <kind>:<id> [TO <kind>:<id>] DIRECTION OUTGOING|INCOMING|BOTH DEPTH <n>
   | claim[:<predicate>]
[JOIN <source> ON a = b
   | JOIN traverse:<relation>|pattern START EACH <kind> … ON id = start_id]
AT VALID <time> KNOWN <cursor|HEAD>
[WHERE …] [NEAREST TO $q|<kind>:<id> [METRIC …] [FUSE <field> MATCH [ALL] … [RRF k]]] [PROJECT …] [GROUP BY …] [ORDER BY …] [OFFSET n] [LIMIT n] [EXPLAIN CONTRACT|ANALYZE]
```

| Clause | State |
|---|---|
| `AT VALID … KNOWN …` | required on every query |
| `WHERE` with `=`, `!=`, `<`, `<=`, `>`, `>=`, `MATCH` | built |
| `AND`, `OR`, `NOT`, `IN`, parentheses | built on 2026-12-02 |
| `ORDER BY` (ascending, descending, nulls first or last, up to 16 keys) | built on 2026-12-02 |
| `OFFSET`, `COUNT(*)` | built on 2026-12-02 |
| One equality `JOIN` | built |
| Traversal, depth 1 to 32, one relation, one start | built |
| A walk from each row: `FROM record:<kind> JOIN traverse:… START EACH <kind> … ON id = start_id`, one walk per current record, each row naming its `start_kind` and `start_id` | built on 2026-12-05 for traversals and patterns (the left side's `WHERE` filters rows after the walks, so every record of the type is walked) |
| Shortest path: traversal `TO` a target, fewest hops, stops at the target's level | built on 2026-12-05 |
| Edge filters: traversal `EDGE WHERE` on declared relation properties, literal values joined with `AND` | built on 2026-12-05 |
| Graph patterns: `pattern START ... STEP rel dir ...`, every path of 1 to 8 steps over different relations, no edge twice | built on 2026-12-05 (linear chains only) |
| `BEGIN; MUTATE …; COMMIT` transaction program | built |
| `TABLE …` and `DROP TABLE …` schema statements in a transaction program | built on 2026-12-05 |
| `GROUP BY` up to 8 keys; `COUNT(*)`, `COUNT(f)`, `SUM`, `MIN`, `MAX`, `AVG` with `AS` names; totals without `GROUP BY` | built on 2026-12-05 (exact `SUM` and `AVG` over integer and unsigned fields; no `HAVING`) |
| `MATCH` (any word) and `MATCH ANY`; `MATCH ALL` (every word) through the scan and the commit-time index | built; `MATCH ALL` on 2026-12-05 |
| `MATCH` under `OR` or `NOT`; more than one `MATCH`; `ORDER BY` with `MATCH` | refused |
| `NEAREST TO` over a `vector:` source: `COSINE`, `DOT`, `EUCLIDEAN`, `MANHATTAN`, `LIMIT` as k, `_distance` and `_rank` | built on 2026-12-05 (exact over every admitted vector; the HNSW index is used only by the separate vector-search operation) |
| Hybrid search: `NEAREST … FUSE <field> MATCH … [RRF k]` fuses the distance ranking and the BM25 ranking of the same admitted vectors by reciprocal rank (k from 1 to 10,000, 60 by default), adding `_fused`, `_vector_rank`, `_text_rank` and the BM25 evidence | built on 2026-12-05 (exact; equal weights; one vector kind and the words it holds) |

The owner-direction record of 2026-11-30 says `ORDER BY`, `OFFSET` and `COUNT` are missing in its dated entries of 2026-12-01; they were built the next day.

## How a query passes through it

1. The parser builds a `Query` (`src/syntax/`).
2. Binding checks it against the catalogue: the types, the fields, the indexes.
3. The planner chooses one exact way to read the rows and records every way it rejected and why. The ways are a versioned source read, a read by identity or identity range, an adjacency read or traversal, a ready materialized index, or an index kept at commit (used only when the query asks for what is known now) (`src/plan/`).
4. Execution loads the rows within a budget of storage keys, joins them exactly, and scores BM25 over the source (`src/execute/`).
5. The rows become one stamped Arrow table in memory, and the DataFusion library evaluates the remaining filter, the sort, the projection, the limit, the offset and the count over it (`src/fusion.rs`). Filters are not pushed into the read, and one partition is used.
6. `MATCH` is not given to the library: BM25 ranking keeps its own order, offset, limit and count.
7. A live query runs the query at the cursor a client last saw and again at the head, and returns the difference.

The GraphQL adapter parses one query and lowers it to the same `Query`. Nothing in the daemon calls it, so there is no GraphQL endpoint.

A paged or counted query still reads the whole source family before the library trims it.

## Settings

The crate has no `config.rs`.

| Budget | Default in the crate |
|---|---|
| Storage keys, input rows | 100,000 each |
| Rows returned | 10,000 |
| Output | 8 MiB |
| Memory, spill | 64 MiB, 256 MiB |
| Elapsed | 30 seconds |

The daemon builds the budget from its own contract, whose default output is 512 KiB, so that default has two owners with two values. Fixed bounds: 256 condition nodes, depth 32, 1,024 `IN` values, 16 sort keys, a 64 KiB transaction program.

## What it is compared with

- **PostgreSQL** is the stated bar; the SQL profile is not started ([rrflowDB](rrflowdb.md#what-it-is-compared-with)).
- **A dogfood run of 2026-11-08** on thirteen questions about this repository: RRFlow answered 9 by default and 10 at maximum limits, SurrealDB 11 and ArangoDB 12. Both were ahead. That run predates `ORDER BY` and `COUNT`.
- No inventory of rrflowQL's capabilities against another language exists in this repository.

## How it is proven

| What is proven | Tests |
|---|---|
| The grammar round-trips, with precedence and refusals, against a fixture | `syntax_parser`, `syntax_golden`, `relational_select` |
| Plans match a fixture | `golden` |
| Queries are right at each valid time and known cursor, and equal on rrflowMX and rrflowKV | `query` and its submodules, including `ordering_and_counting` |
| Traversal equals an exact graph | `graph_traversal` |
| An index read equals a full scan | `commit_index_read`, `index_catalogue` |
| Live queries; GraphQL equals the native form | `live_query`, `graphql_equivalence` |

- **CI:** the engine lane on every candidate that touches the crate; the query suite of the full matrix, on dispatch.
- No benchmark exists.

## Not built

| Gap | Owner |
|---|---|
| `HAVING`; `SUM` and `AVG` of a decimal; phrase and proximity `MATCH` | Gate F |
| A paged or counted query that does not read the whole family | Gate F |
| `NEAREST` through the HNSW index; weighted fusion, and fusion of a record's words with its vectors; `NEAREST` in a live query | Gates E and F |
| Refusals a client can act on; checking a query without running it ([POAM-044](../../poam/rrflow-1.0-alpha/poam-044.md)) | Gates E and H |
| BM25 changes written at commit are never applied ([POAM-075](../../poam/rrflow-1.0-alpha/poam-075.md)) | Gate E |
| A read that spans hot and cold history | Gate F, F-06 |
| The dependency on `rrflow-db` removed | framework, section 4, package 6 |

## Read for this page

Read: the syntax modules, the planner, `fusion.rs` to line 400, the execution entry and budget, `live.rs`, `bm25.rs`, `graphql.rs`, the head of every source file, and test names.

Not read: binding, the catalogue, the read path, the GraphQL lowering, the body of the graph reader, the query reference pages under `docs/reference/query/`, and test bodies. Nothing was built or run.
