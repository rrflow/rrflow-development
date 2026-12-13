# rrflowQL: computed values, functions, HAVING, LEFT JOIN, subqueries and stored-function calls

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/rrflowql-expressions-and-clauses-20261212`

**Owner:** packages Q2 and Q3 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#52-rrflowql-language-10-rows); the [owner direction of 2026-12-12 and 2026-12-13](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-12-and-2026-12-13-finish-the-subject-go-on-to-the-next-and-only-then-wait-on-ci)

**Starting revision:** `main` at `e8466dcb6` on 2026-12-12.

## Change brief

- **Outcome and roadmap item:** Gate F, the query language. The owner, 2026-12-07: rrflowQL is to deliver every capability of the language the inherited client spoke. The owner, 2026-12-12: "get this fully implemented, and then continue after before wasting time on CI".
- **Current behavior:** a query projects stored fields and totals over stored fields. `WHERE` compares a field with a literal or a parameter. `HAVING`, a subquery, a `LEFT JOIN`, `points * 2`, a function call and a comment are each a parse error. A stored function runs only through `function-execute`.
- **The plan, made before any change:** every place the subject applies.

| Place | Before | In this package |
|---|---|---|
| Tokenizer (`rrflow/ql/src/syntax/parse.rs`) | no comments | `--` and `/* */` where a word would begin |
| Expressions (`syntax/expression.rs`, new) | none | the tree, its parser, its canonical text and its limits; `+ - / %` are split from words only where a value is read, because `task-1` is a legal identifier elsewhere |
| `PROJECT` and `SELECT` (`syntax/projection.rs`) | fields and totals | `expression AS name`, `field AS name`, `*, expression AS name`, `SUM(expression) AS name` |
| `WHERE` (`syntax/condition.rs`, new; the condition type and its parser moved here from `ast.rs` and `parser.rs`, which were near the 800-line limit) | field, operator, value | an expression on either side; `IN (subquery)`; a subquery as a value |
| `HAVING` | none | a condition over keys and totals |
| `JOIN` | inner | `LEFT JOIN` |
| `ORDER BY`, `GROUP BY` | fields | a computed column's name |
| `EDGE WHERE`, `JOIN ON`, index definitions | literals and fields | unchanged |
| Validation and canonical text (`syntax/ast.rs`, `syntax/subquery.rs`, new) | | every new part is checked and reads back as the same query |
| Binder (`plan/binding.rs`, `plan/expression.rs`, new) | | computed columns typed before filters; a condition that compares computed values lowered whole into a hidden boolean column; a total over an expression lowered into a hidden column; no index when anything is computed |
| Plan (`plan/types.rs`, `plan/planner.rs`) | | `Compute` and `Having` operators, added only when used so every existing plan keeps its digest; the join's kind |
| Executor (`execute/run.rs`, `execute/shape.rs`, `execute/expression.rs`, new) | | computed values after the join and before the snapshot; `HAVING`, then `OFFSET` and `LIMIT`; hidden columns removed; the left join |
| Pipeline (`pipeline.rs`, `pipeline/subquery.rs`, new) | | subqueries run first at the same read stamp, inside the same storage budget |
| Paths that bind without the pipeline (live queries, index definitions, GraphQL) | | refuse a subquery and a stored function, and say so |
| Engine query entry (`rrd/engine/src/engine/query.rs`) | the data policy read filters, conditions, order and projection of one query | it reads every field any expression names and is applied to every subquery; vector-search and function-execute authorization look inside subqueries |
| Stored functions (`rrd/engine/src/engine/function/query_call.rs`, new) | `function-execute` only | `fn:name(argument)` per row |
| Records | | the component page, the query reference, capability coverage, the conversion plan, POAM-104, the owner direction |

- **Target behavior:** as the third column, with the meanings in the [query reference](../../../reference/query/multi-model.md#computed-values-left-join-and-subqueries).
- **Design decision, and why:** computed values are evaluated by RRFlow's own evaluator over each row before the Arrow snapshot is built, not lowered into the DataFusion plan. One evaluator then owns the arithmetic (checked, exact, errors that name the row) and null handling, and everything after it (`WHERE`, `ORDER BY`, `GROUP BY`, totals) reads a computed value as an ordinary typed column with no second code path. The cost is recorded in POAM-104: values are computed for rows `WHERE` later removes, and no index is used.
- **Failure oracle:** `rrflow/ql/tests/query/expressions.rs`: five orders and three customers, every expected value worked out by hand in the test, each query run on the in-memory and the persistent engine, and each query's canonical text parsed back and compared with the query.
- **Research decision:** none; no external source was read.
- **Trace and debug decision:** none added. An evaluation error carries the row's identity.
- **Stop conditions:** an existing query returns different rows or its plan digest changes. Not met: the complete suites below pass, and the two plan fixtures (`golden`, `syntax_golden`) are unchanged.

## Files read

Complete: `rrflow/ql/src/syntax/{ast,parser,parse,projection,walk}.rs`, `rrflow/ql/src/plan/{binding,types}.rs`, `rrflow/ql/src/execute/{run,shape}.rs`, `rrflow/ql/src/pipeline.rs`, `rrflow/ql/src/pipeline/evidence.rs`, `rrd/engine/src/engine/tests/security/policy.rs` (the policy test), `rrd/engine/src/engine/tests/function.rs`. In part: `rrflow/ql/src/fusion.rs` (lines 140 to 540), `rrflow/ql/src/fusion/aggregate.rs` (60 to 250), `rrflow/ql/src/plan/{fields,planner}.rs`, `rrflow/arrow/src/batch.rs` (84 to 330), `rrd/engine/src/engine/query.rs` (1 to 140 and the policy), `rrd/engine/src/engine/function/execution.rs`, `rrd/contract/src/function/definition.rs`. Not read: `rrflow/ql/src/execute/read_path.rs`, `rrflow/ql/src/index/`, `rrflow/ql/src/graphql/` beyond the two places a query and a join are built, `rrflow/ql/src/live.rs`.

## What building it found

- **An inner join on an optional field failed.** A left row with no value in its join field stopped the query with "left join row lacks bound field", an integrity error, because a row omits an absent optional property. The fixture's order with no customer showed it on the first inner join. An absent value is now a null key, which pairs with nothing (`exact_join_rows` in `execute/shape.rs`).
- **`NOT` over a lowered comparison was two-valued.** The first design put each comparison of computed values into its own hidden column and left `AND`, `OR` and `NOT` to the existing evaluator, which treats every comparison as true or false. `NOT discount + 0 >= 1` would then have returned rows whose discount is null. The whole condition is now evaluated by the one evaluator, three-valued (`ExpressionBinder::condition`, and the test `where_compares_computed_values_and_null_is_unknown`).
- **`coalesce(discount, 0)` was refused.** The literal is unsigned and the field an integer: the same mismatch POAM-102 closed for filters. Integer and unsigned arguments now meet as integers.
- **A null from a subquery after `IN` was refused** when the field can never be null. A null in an `IN` list is now always accepted: it matches a null field and nothing else.
- **A yes-or-no function alone was refused.** Found on 2026-12-13 by Connectome's live query corpus, which runs each query on a real engine: `WHERE starts_with(title, "Doc")` stopped with "expected comparison operator". A value now stands alone as a condition where a condition can end, and means the same as comparing it with `true` (`ends_a_condition` in `syntax/condition.rs`). The whole `rrflow-ql` suite passed again after it (13 binaries).
- **A shape rule.** `scripts/ci/check_code_shape.py` counts `#[path]` attributes and lets the count only fall; the new pipeline module is declared without one.
- **One existing test asserted `HAVING` is refused** (`relational_select`). It now asserts what is still refused (`HAVING` without groups, a query as a source, a computed column with no name) and a new test asserts `SELECT` takes each new clause.

## Evidence

Commands and results, on Windows, from this checkout:

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --test query expressions` | 12 passed on the second run; the first run had 10 passed and the two failures described above (inner join on an optional field, null after `IN`) |
| `cargo test -p rrflow-ql` | every binary passed: 30 unit, `commit_index_read` 2, `golden` 1, `graph_traversal` 13, `graphql_equivalence` 5, `index_catalogue` 9, `live_query` 2, `query` 62, `relational_select` 3, `schema_registry` 5, `syntax_golden` 1, `syntax_parser` 22 |
| `cargo test -p rrd-engine --lib -- a_query_calls_a_stored_function compiled_role_policy_injects` | 2 passed |
| `cargo clippy -p rrflow-ql --all-targets -- -D warnings` | clean after one fix (a needless lifetime) |
| `python scripts/ci/check_code_shape.py`, `check_architecture.py`, `check_capability_coverage.py` | passed |

The whole suites, run before anything was pushed:

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib` | 547 passed, 0 failed, 12 ignored, twice (342 s and 359 s) |
| `cargo test -p rrd-engine --tests` | every integration binary passed, `workspace_architecture` (36) among them |
| `cargo clippy -p rrflow-ql -p rrd-engine -p rrflow-cli --all-targets -- -D warnings` | clean |
| `cargo fmt --all --check` | clean |
| `python scripts/dev/refresh_contract.py` | 96 HTTP operations, OpenAPI digest unchanged (`886469e7`): the public contract did not change |
| `check_generated_surfaces.py`, `check_selected_tests.py`, `check_documentation.py` | passed; the documentation check first refused POAM-104's priority, which the ledger does not use, and passed once it was one the ledger has |

## Not proven

- No real-HTTP test runs a query with the new clauses; the engine test calls `execute_query` directly. The public contract did not change: a query is text.
- No measurement. How much slower a query is when it computes a value and so reads its source was not measured.
- A stored function written in WebAssembly was not called from a query; the test's three functions are JavaScript. Both run through the same `execute_definition`.
- `rrflow/ql/src/execute/read_path.rs` was not read; the claim that no index path is taken rests on the bound query holding no index candidate, which the test `a_plan_names_what_it_computes_and_reads_its_source` asserts.

## Roadmap and POA&M

Packages Q2 and Q3 of the conversion plan are marked done. [POAM-104](../../../poam/rrflow-1.0-alpha/poam-104.md) is opened for what rrflowQL still refuses or pays. No objective or roadmap gate changes status.
