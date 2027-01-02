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
[SELECT <fields, computed columns and totals>]
FROM <record|relation|event|series|geo|vector>:<type>
   | traverse:<relation> START <kind>:<id> [TO <kind>:<id>] DIRECTION OUTGOING|INCOMING|BOTH DEPTH <n>
   | claim[:<predicate>]
[[LEFT] JOIN <source> ON a = b
   | JOIN traverse:<relation>|pattern START EACH <kind> … ON id = start_id]
AT VALID <time|NOW> KNOWN <cursor|HEAD>
[WHERE …] [NEAREST TO $q|<kind>:<id> [METRIC …] [FUSE <field> MATCH [ALL] … [RRF k]]] [PROJECT …] [GROUP BY …] [HAVING …] [ORDER BY …] [OFFSET n] [LIMIT n] [EXPLAIN CONTRACT|ANALYZE]
-- a comment to the end of the line        /* a comment between marks */
```

| Clause | State |
|---|---|
| `AT VALID … KNOWN …` | required on every query |
| `AT VALID NOW`: the engine's own clock, one moment for the statement and its subqueries; the answer carries it as `valid_at` | built on 2027-01-01 (refused in a live query, an index definition and GraphQL) |
| `WHERE` with `=`, `!=`, `<`, `<=`, `>`, `>=`, `MATCH` | built |
| `AND`, `OR`, `NOT`, `IN`, parentheses | built on 2026-12-02 |
| `ORDER BY` (ascending, descending, nulls first or last, up to 16 keys) | built on 2026-12-02 |
| `OFFSET`, `COUNT(*)` | built on 2026-12-02 |
| One equality `JOIN` | built |
| `LEFT JOIN`: every left row is kept, and one with no pair holds null in each `right.` field | built on 2026-12-12 |
| Traversal, depth 1 to 32, one relation, one start | built |
| A walk from each row: `FROM record:<kind> JOIN traverse:… START EACH <kind> … ON id = start_id`, one walk per current record, each row naming its `start_kind` and `start_id` | built on 2026-12-05 for traversals and patterns (the left side's `WHERE` filters rows after the walks, so every record of the type is walked) |
| Shortest path: traversal `TO` a target, fewest hops, stops at the target's level | built on 2026-12-05 |
| Edge filters: traversal `EDGE WHERE` on declared relation properties, literal values joined with `AND` | built on 2026-12-05 |
| Graph patterns: `pattern START ... STEP rel dir ...`, every path of 1 to 8 steps over different relations, no edge twice | built on 2026-12-05 (linear chains only) |
| `BEGIN; MUTATE …; COMMIT` transaction program | built |
| Write statements in a transaction program: `PUT record`, `PUT relation` and `RETIRE record\|relation`, each lowered into the mutation a typed binding carries and committed through the same list; `MUTATE $binding` stays as the parameter form ([reference](../query/transactions-and-joins.md#write-statements)) | built on 2026-12-29 (record and relation tables of the project only; one whole version per `PUT`) |
| `TABLE …` and `DROP TABLE …` schema statements in a transaction program | built on 2026-12-05 |
| Stored parameters: `PARAM name VALUE value [DESCRIPTION "…"]` and `DROP PARAM name` in the schema; `FROM schema:parameter` lists them; a `$name` the caller sends no value for is the stored one, as the schema at the query's known cursor holds it; a parameter that holds a list gives its members after `IN` | built on 2026-12-13 |
| `GROUP BY` up to 8 keys; `COUNT(*)`, `COUNT(f)`, `SUM`, `MIN`, `MAX`, `AVG` with `AS` names; totals without `GROUP BY` | built on 2026-12-05 (exact `SUM` and `AVG` over integer and unsigned fields) |
| `HAVING` over the keys and totals of a grouped query, before `ORDER BY`, `OFFSET` and `LIMIT` | built on 2026-12-12 |
| Computed columns: `expression AS name` in `PROJECT`, also after `*`; `+ - * / %` over integer and unsigned values, exact, with overflow and division by zero refused; the name stands in `WHERE`, `GROUP BY` and `ORDER BY`; a total takes an expression, `SUM(qty * price) AS gross` | built on 2026-12-12 (no decimal arithmetic) |
| Functions: `lower`, `upper`, `trim`, `length`, `concat`, `substring`, `replace`, `starts_with`, `ends_with`, `contains`, `abs`, `coalesce` | built on 2026-12-12 |
| A comparison of computed values in `WHERE` and `HAVING`, on either side, unknown when a side is null; a true-or-false value alone as a condition | built on 2026-12-12 |
| A subquery of one column: after `IN` and `NOT IN`, or in parentheses where a value stands (at most one row). It does not read the outer row; it runs first at the same read stamp. Up to 8 in a query, nested 3 deep | built on 2026-12-12 |
| A stored function called on each row: `fn:name(argument)`; several arguments reach the function as a list | built on 2026-12-12 (functions with no capability; needs the function-execute permission) |
| Comments: `--` to the end of the line and `/* … */`, where a word would begin | built on 2026-12-12 |
| `MATCH` (any word) and `MATCH ANY`; `MATCH ALL` (every word) through the scan and the commit-time index | built; `MATCH ALL` on 2026-12-05 |
| `MATCH` under `OR` or `NOT`; more than one `MATCH`; `ORDER BY` with `MATCH` | refused |
| `NEAREST TO` over a `vector:` source: `COSINE`, `DOT`, `EUCLIDEAN`, `MANHATTAN`, `LIMIT` as k, `_distance` and `_rank` | built on 2026-12-05 (exact over every admitted vector; the HNSW index is used only by the separate vector-search operation) |
| Hybrid search: `NEAREST … FUSE <field> MATCH … [RRF k]` fuses the distance ranking and the BM25 ranking of the same admitted vectors by reciprocal rank (k from 1 to 10,000, 60 by default), adding `_fused`, `_vector_rank`, `_text_rank` and the BM25 evidence | built on 2026-12-05 (exact; equal weights; one vector kind and the words it holds) |

The owner-direction record of 2026-11-30 says `ORDER BY`, `OFFSET` and `COUNT` are missing in its dated entries of 2026-12-01; they were built the next day.

## How a query passes through it

1. The parser builds a `Query` (`src/syntax/`).
2. Binding checks it against the catalogue: the types, the fields, the indexes.
3. The planner chooses one exact way to read the rows and records every way it rejected and why. The ways are a versioned source read, a read by identity or identity range, an adjacency read or traversal, a ready materialized index, and, only when the query asks for what is known now, an index kept at commit, the table's current copies, or the number of rows commits keep for the table (`src/plan/`).
4. The whole statement, its subqueries and its stored functions run on one snapshot of the store, so what was planned is what is read while others commit (`src/pipeline.rs`).
5. A statement about the newest state of one record or relation table is evaluated while the table's current copies are read in pages of 64 to 1,024: the library asks for a page when it needs one, and reading ends when the statement has its rows (`src/execute/current_rows.rs`, `src/fusion/stream.rs`). A filter that the identity range cannot express is evaluated over the pages, not pushed into the store. Each row that is returned is then read as its authenticated version and compared. A total or a group reads every copy once and compares what it met with what commits counted.
6. Every other statement loads its rows within a budget of storage keys, joins them exactly, and scores BM25 over the source (`src/execute/`). The rows become one stamped Arrow table in memory, and the library evaluates the remaining filter, the sort, the projection, the limit, the offset and the count over it, in one partition (`src/fusion.rs`).
7. `MATCH` is not given to the library: BM25 ranking keeps its own order, offset, limit and count.
8. A live query runs the query at the cursor a client last saw and again at the head, and returns the difference.

The GraphQL adapter parses one query and lowers it to the same `Query`. Nothing in the daemon calls it, so there is no GraphQL endpoint.

When does a statement ask for the newest state? At `KNOWN HEAD`, when its valid time is not before the times commits keep for the table: its newest start, its newest end and its newest retirement (`src/plan/current_rows.rs`). A statement about an earlier moment, a join, a walk over relations, and an event, series, geo, vector or claim source still read the whole source family before the library trims it.

A statement that must read every copy of a table its key budget cannot hold is refused before it reads, and says what would help: a filter on an indexed field, a `LIMIT` without `ORDER BY`, or a larger budget.

### Schema authoring

`src/syntax/schema/` parses individual statements. `src/schema.rs` binds them to one candidate revision, and `src/schema/description.rs` renders the catalogue for the wire and schema queries. RRD binds a schema edit at its authorized transaction read stamp before publishing the open lease. rrflowKV still validates the candidate against stored data at commit.

## Settings

`src/execute/config.rs` holds the page sizes of the current read.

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
| A statement over the current copies equals the one over every version, at each time named in the commits; it reads the keys it needs; an altered or missing copy is refused | `current_rows`; `rrd-engine` tests `current_state`, `security::policy` |
| Live queries; GraphQL equals the native form | `live_query`, `graphql_equivalence` |
| A stored parameter is written, listed, read at the known cursor, replaced by the caller's value, and dropped | `query`, submodule `parameters`; `rrd-engine` test `query_parameters` |
| Computed columns, functions, `HAVING`, `LEFT JOIN`, subqueries and comments return values worked out by hand, the same on rrflowMX and rrflowKV, and each query's canonical text reads back as the same query | `query`, submodule `expressions` |
| A stored function runs once per use per row; a data policy denies a computed value or a subquery over a hidden field, and a subquery sees only admitted rows | `rrd-engine` tests `function::query_call`, `security::policy` |

- **CI:** the engine lane on every candidate that touches the crate; the query suite of the full matrix, on dispatch.
- No benchmark exists.

## Not built

| Gap | Owner |
|---|---|
| `SUM` and `AVG` of a decimal; arithmetic on decimals; a decimal literal; phrase and proximity `MATCH` | Gate F |
| A subquery that reads the outer row; a query as a source (`FROM (…)`); `RIGHT` and `FULL` joins; more than one join | Gate F |
| An index used by a query that computes a value (it reads its source); a subquery or a stored function in a live query, an index definition or GraphQL | Gate F |
| Date, time, math and list functions; a comment inside a transaction program | Gate F |
| A statement that changes some fields of a record, writes many records from a query, or writes an event, a vector, a series sample, a geospatial value or an object reference | not assigned to a gate |
| A paged or counted query that does not read the whole family, about an earlier moment or over a join, a walk, or a source that is not a record or relation table | Gate F |
| `NEAREST` through the HNSW index; weighted fusion, and fusion of a record's words with its vectors; `NEAREST` in a live query | Gates E and F |
| Refusals a client can act on; checking a query without running it ([POAM-044](../../poam/rrflow-1.0-alpha/poam-044.md)) | Gates E and H |
| BM25 changes written at commit are never applied ([POAM-075](../../poam/rrflow-1.0-alpha/poam-075.md)) | Gate E |
| A read that spans hot and cold history | Gate F, F-06 |
| The dependency on `rrflow-db` removed | framework, section 4, package 6 |

## Read for this page

Read: the syntax modules, the planner, `fusion.rs` to line 400, the execution entry and budget, `live.rs`, `bm25.rs`, `graphql.rs`, the head of every source file, and test names.

Not read: binding, the catalogue, the read path, the GraphQL lowering, the body of the graph reader, the query reference pages under `docs/reference/query/`, and test bodies. Nothing was built or run.
