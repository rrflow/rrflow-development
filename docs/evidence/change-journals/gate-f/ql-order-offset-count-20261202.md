# rrflowQL orders, pages, counts and combines conditions in the engine

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/ql-order-offset-count-20261202`

**Owner:** F-03 mixed analytical operators in [Gate F](../../../roadmap/rrflow-1.0/gate-f.md); progress on [POAM-066](../../../poam/rrflow-1.0-alpha/poam-066.md); direction in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entries of 2026-12-02

**Starting revision:** `main` at `18892e5e6`.

## Why

- On 2026-12-02 the owner said: "you need to change the engine i fucking knew it i knew you where not building this faithfully".
- The Explorer (Connectome pull request 129) had shipped paging, sorting and counting over one 1,000-row read (`READ_LIMIT` in `connectome/src/features/explorer/services/row-query.ts`), because rrflowQL had no ORDER BY, OFFSET or COUNT.
- The owner direction record already said: "Where the engine lacks the capability, the engine is built first."
- The owner then sent back, as the order of work: "the rrflowQL engine change — ORDER BY, OFFSET, COUNT and OR/NOT/IN — planned in the scratch pad first. After that, the Explorer drops its 1,000-row workaround."

## Files read

- **Syntax:** `rrflow/ql/src/syntax/{ast,parse,parser}.rs`.
- **Plan:** `rrflow/ql/src/plan/{binding,fields,commit_index,planner,types}.rs`.
- **Execution:** `rrflow/ql/src/execute/{run,shape,rows}.rs`, `read_path.rs` lines 300–330 and 405–560, and `rrflow/ql/src/fusion.rs`.
- **Arrow:** `rrflow/arrow/src/batch.rs` (`Representation`).
- **Daemon:**
  - `rrd/engine/src/engine/query.rs` lines 60–110, 190–215 and 435–700 (`apply_query_policy`, `query_index_definition`);
  - `rrd/contract/src/query.rs` (`ExecuteQuery.query` is text).
- **Tests:** `rrflow/ql/tests/{query,syntax_parser}.rs` and the security and index tests extended below.
- **Records:** [POAM-066](../../../poam/rrflow-1.0-alpha/poam-066.md), the query references.

## Change brief

- **Current behavior.**
  - WHERE is a flat AND of comparisons. There is no ORDER BY, OFFSET, COUNT, OR, NOT or IN.
  - An optional property's catalogue type has no `Null`, so `owner = null` is refused at binding.
  - The field policy restricts the projection but not the fields a caller filters on.
- **Target behavior:**

  | Feature | Behavior |
  |---|---|
  | Grammar | The grammar in the [multi-model reference](../../../reference/query/multi-model.md#conditions-ordering-paging-and-counting), evaluated by DataFusion at the read stamp. Plain AND comparisons parse exactly as before, so existing queries keep their plans and digests. |
  | Conditions | Two-valued. Each comparison lowers to `IS TRUE`; `NOT` is exact. |
  | ORDER BY | Keys, then identity. PostgreSQL null placement by default. A key must have one bool, integer, unsigned, string or digest type: decimals are text in Arrow, and mixed types have no order. |
  | OFFSET | After ordering, before LIMIT. With MATCH, after the BM25 ranking. |
  | COUNT(\*) | One row, `aggregate:count`, counted from the filtered snapshot's batch sizes without building rows. |
  | Optional properties | Accept `null`. |
  | Policy | With allowed fields, a WHERE or ORDER BY naming a hidden field is `PermissionDenied`. |
  | Index definitions | Refuse the new clauses. |
- **Plan.** `scratchpad/rrflowql-order-offset-count-plan.md`, written before the implementation; this journal states its content.
- **Failure oracle.** The new parser and query tests fail on the previous engine. ORDER BY, OFFSET, OR, IN and `COUNT(` are not grammar there, and `owner = null` on an optional property is a binding error.
- **Stop conditions.** An existing plan's digest changes for a query that uses none of the new clauses, or an existing test changes its result.

## Change

- **Syntax.**
  - Tokens `(` and `)`.
  - `Query.conditions` holds the non-plain conjuncts; `Condition` is `Compare | In | Any | All | Not`.
  - Also `OrderKey`, `Query.offset` and `Projection::Count`.
  - The parser climbs `OR` < `AND` < `NOT`, splits the top-level AND into `filters` and `conditions`, and flattens an OR inside an OR.
  - Validation bounds nodes (256), depth (32), IN values (1,024) and ORDER BY keys (16).
  - The canonical form round-trips: a 4,096-mutation fuzz corpus asserts it.
- **Plan.**
  - `BoundCondition`, and `BoundQuery.{conditions, order, offset}`.
  - Logical operators `Condition`, `Sort` and `Offset`, emitted only when used.
  - `deterministic_order` names the keys.
  - `ensure_orderable` and `property_types` (optional → `[Null, type]`).
  - `select_commit_index`: a BM25 top-k is LIMIT + OFFSET, refused under conditions or COUNT.
- **Execution.**
  - `fusion::Evaluation` replaces six arguments.
  - `condition_expression` lowers conditions; sort keys then identity; `limit(offset, limit)`; COUNT counts batch rows.
  - The MATCH path drains the offset, then truncates, then attaches evidence only to kept rows.
  - `read_path.rs` pushes a LIMIT into artifact decoding only when nothing after the read filters, reorders or counts.
- **Count identity.** `rrflow_ql::COUNT_IDENTITY` is `aggregate:count`. No `rrflow_core` result family is labelled `aggregate`, so it cannot equal a stored row's identity. `rrflow-core` is unchanged: a first version added an `Aggregate` family there, and `check_architecture.py` refused the four lines because core does not grow. Its ceiling was not raised.
- **Daemon.** `apply_query_policy` checks filter, condition and order fields against allowed fields before appending its own predicates. `query_index_definition` refuses the new clauses.
- **Records.** The [multi-model reference](../../../reference/query/multi-model.md), [joins reference](../../../reference/query/transactions-and-joins.md) and [POAM-066](../../../poam/rrflow-1.0-alpha/poam-066.md) progress.

## Verification (Windows, local)

- `cargo test -p rrflow-ql --locked`: every target passes:
  - 17 unit tests;
  - `query` 35, of which 7 are new in `ordering_and_counting`;
  - `syntax_parser` 13, of which 4 are new;
  - the golden, GraphQL, index, live and traversal suites unchanged.
- **The 7 new query tests against `main`** (`git archive main`, with only the test file added): all 7 fail, each on the missing grammar (`unexpected token "ORDER"`, `"OR"`, `"OFFSET"`, `invalid field or parameter name "COUNT("`).
- `cargo test -p rrd-engine --lib --locked`: 532 passed, 0 failed, 12 ignored (the same ignored set as `main`). This includes the extended `compiled_role_policy_injects_tenant_rows_and_fields_before_query_planning` and `public_engine_owns_every_index_family_and_enforces_unique_commits`.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `cargo fmt --all -- --check`: clean.
- **No pinned plan digest changed.** A search of `fixtures/` and `eval/lab/` found none.

## Not covered, and still open

- **Performance.** A paged or counted query still reads the source family at its stamp. The count and materialized-view indexes, and an ordered index scan, are not used yet.
- **Other syntax.** GROUP BY, SUM and multi-word MATCH (the rest of POAM-066). Decimal ordering, an `IN $list` parameter, and GraphQL `orderBy`/`offset`.
- **Live queries.** The live-query path does not apply the grant's data policy at all, so neither the existing row and field restrictions nor these checks reach it. That is pre-existing, is recorded as [POAM-097](../../../poam/rrflow-1.0-alpha/poam-097.md), and was not changed here.
- **Next packages:**
  - the Explorer conversion (Connectome), with the count and every page at one known cursor;
  - retire-by-kind (TX);
  - line and polygon geometry.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** POAM-066 records progress and stays Open; POAM-097 is added.
