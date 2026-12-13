# POAM-104 — rrflowQL computes only whole numbers, a subquery cannot read the outer row, and a computed query uses no index

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-104`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2026-12-12 while building computed values, `HAVING`, `LEFT JOIN` and subqueries into rrflowQL ([journal](../../evidence/change-journals/gate-f/rrflowql-expressions-and-clauses-20261212.md)). Each item below is a refusal or a cost the new code has, read from the code and seen in its tests.

| What | Where it is decided | What a person sees |
|---|---|---|
| Arithmetic takes integer and unsigned values only | `whole_numbers` in `rrflow/ql/src/plan/expression.rs` | `rate * 2` on a decimal field: "arithmetic on decimal values is not built". No decimal literal can be written: `1.5` is not a number to the tokenizer |
| A plain `field > 1` on a decimal field is refused | `ensure_value_type` in `rrflow/ql/src/plan/fields.rs`, older than this work | "filter value does not match accepted types"; written as `1 < field` it is compared by value and works |
| A subquery cannot name a field of the outer row | `resolve_subqueries` in `rrflow/ql/src/pipeline/subquery.rs` runs each subquery once, before the outer query is bound | the outer field is "not present in the selected source" of the subquery |
| A query cannot be a source | `source` in `rrflow/ql/src/syntax/parser.rs` | `FROM (...)` is a parse error |
| A query that computes any value reads its source | `reads_source` in `rrflow/ql/src/plan/binding.rs` drops every index candidate | correct rows; a filter an index could have answered is a full read of the type |
| Every computed value is worked out for every row before `WHERE` | `materialize` in `rrflow/ql/src/execute/expression.rs` | a stored function in `PROJECT` runs for rows `WHERE` then removes |
| A live query, an index definition and GraphQL take no subquery and no stored function | they bind without the pipeline that runs one | a binding error that says so |
| One join for each query; no `RIGHT` or `FULL` join | `Query.join` holds one | a parse error |
| No date, time, math or list function | `ScalarFunction` in `rrflow/ql/src/plan/expression.rs` holds twelve | "unknown function", with the twelve listed |

## Impact

A person coming from SQL meets the first four within an hour of real use. The index and evaluation costs do not change an answer; they grow with the table.

## Owning gates

F owns the query language and its planner.

Roadmap owner: [Gate F](../../roadmap/rrflow-1.0/gate-f.md).

## Closure evidence

Each row closes with a test in `rrflow/ql/tests/query/expressions.rs` that runs the refused form and compares its rows with values worked out by hand; the two cost rows close with a plan that names an index, or evaluates after the filter, for a query that computes a value.
