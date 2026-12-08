# rrflowQL groups rows and computes exact totals in the engine

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/group-by-in-rrflowql-20261205`

**Owner:** F-03 mixed analytical operators in [Gate F](../../../roadmap/rrflow-1.0/gate-f.md); progress on [POAM-066](../../../poam/rrflow-1.0-alpha/poam-066.md); increment I8 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `660237c`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now"; the coverage list is to show rrflowQL "fully established to compete".
- The coverage list marked `read.group` missing, and POAM-066 records that grouping and sums finished in the client in the 2026-11-08 dogfood run. Reading the code confirmed it: `Projection` had `All`, `Fields` and `Count`, and the parser refused `GROUP BY`.

## Files read

- **Syntax:** `rrflow/ql/src/syntax/{ast,parser}.rs`.
- **Planning:** `rrflow/ql/src/plan/{binding,fields,planner}.rs`.
- **Execution:** `rrflow/ql/src/fusion.rs`, `rrflow/ql/src/execute/{run,read_path,bm25}.rs`, `rrflow/arrow/src/batch.rs` (how values become Arrow columns: integers `Int64`, unsigned `UInt64`, decimals and strings `Utf8`, mixed types a canonical `Binary` union).
- **Engine:** `rrd/engine/src/engine/query.rs` (data-policy field checks), `rrd/engine/src/engine/query/index.rs` (index definitions).
- **DataFusion 55:** `datafusion-functions-aggregate/src/sum.rs`: `SUM` adds with `add_wrapping`, so a sum over `Int64` can wrap silently. That decided the widening below.

## Change brief

| | |
|---|---|
| Current behaviour | `PROJECT COUNT(*)` only; `GROUP BY` refused by the parser |
| Target behaviour | `PROJECT k, COUNT(*), COUNT(f), SUM(f), MIN(f), MAX(f), AVG(f) [AS n] GROUP BY k [ORDER BY …] [LIMIT] [OFFSET]`, and totals without `GROUP BY` as one row, executed in DataFusion at the read stamp |
| Failure oracle | on rrflowMX and rrflowKV, grouped rows equal a plain Rust restatement over the same committed sales, including a null key, null values, negative values and two `i64::MAX` values whose sum leaves `i64`; ordering by a total ties back to keys; empty input gives one row of zero and nulls; every refusal names what it cannot answer |
| Stop conditions | no change to rows of a non-grouped query; no SurrealDB names; no wrapping or lossy arithmetic |

## Implementation

- **One projection path.** `Projection::Count` is gone. `Projection::Aggregate(Aggregation { group_by, outputs })` covers `COUNT(*)` (`Projection::count()`) and every total, in the new `rrflow/ql/src/syntax/projection.rs`, which also holds the PROJECT list parser and `GROUP BY`. `ast.rs` lost the enum and the count rules.
- **Grammar.** `GROUP BY` is a clause like the others. `PROJECT` must name every key once and no other plain field; `SUM(` begins a total while `sum` alone is still a field. Default names are `count` and `function_field`; `AS` renames. Canonical text puts keys first and omits default names, so `PROJECT COUNT(*)` reads as before.
- **Validation** (`Aggregation::validate`): at most 8 keys and 16 totals; unique names; `COUNT` alone takes `*`; without `GROUP BY` no `ORDER BY`, `LIMIT` or `OFFSET`; `ORDER BY` names a key or a non-`AVG` total; with `MATCH` only `COUNT(*)` without groups.
- **Binding** (`bind_aggregation` in `rrflow/ql/src/plan/fields.rs`): each key and field exists; `SUM` and `AVG` need one integer or unsigned type, `MIN` and `MAX` one orderable type. A schemaless field is admitted like a projected one and checked at execution from its column.
- **Execution** (`rrflow/ql/src/fusion/aggregate.rs`): DataFusion aggregates the filtered snapshot. `SUM` and `AVG` cast each value to `Decimal128(38, 0)` first; a snapshot over 2^62 rows is refused, so no sum can leave 128 bits. A sum that fits its field's type keeps it, otherwise it is a decimal string. `AVG` is the exact sum over the count, long-divided to 12 places and rounded half away from zero. Keys and `MIN`/`MAX` columns read back under their input column's type metadata through `record_batch_to_rows`; `field_value_types` was added to `rrflow-arrow` to read that metadata. Groups sort by `ORDER BY` then their keys.
- **Identities.** One row without groups: `aggregate:all` (was `aggregate:count`). A group: `aggregate:group` then each key's value as tagged JSON, with `%` and `:` escaped. No result family in `rrflow-core` is labelled `aggregate`.
- **Plan contract.** `deterministic_order` is `single_row` or the order keys then `group_keys_ascending`.
- **Engine.** The data policy denies a key or total over a hidden field and lets `ORDER BY` name a total. Index definitions refuse groups and totals.

## Changed paths

- `rrflow/ql/src/syntax/{ast,parser,projection}.rs`, `rrflow/ql/src/syntax.rs`
- `rrflow/ql/src/plan/{binding,fields,planner}.rs`
- `rrflow/ql/src/fusion.rs`, `rrflow/ql/src/fusion/aggregate.rs`, `rrflow/ql/src/execute/{read_path,run}.rs`, `rrflow/ql/src/lib.rs`
- `rrflow/arrow/src/batch.rs`
- `rrd/engine/src/engine/query.rs`, `rrd/engine/src/engine/query/index.rs`, `rrd/engine/src/engine/tests/{index_foundation,security/policy}.rs`
- `rrflow/ql/tests/query.rs`, `rrflow/ql/tests/query/{grouping,ordering_and_counting}.rs`, `rrflow/ql/tests/{syntax_parser,relational_select}.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.{json,md}`, `docs/poam/rrflow-1.0-alpha/poam-066.md`

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql` | every target passes, including `grouped_totals_match_a_plain_reference_on_every_engine`, `grouped_rows_order_by_a_total_then_by_their_keys_and_page`, `totals_without_groups_return_one_row_even_when_nothing_is_admitted`, `grouping_refuses_what_it_cannot_answer_exactly`, `group_by_parses_canonically_with_default_and_given_names` and the unit test `averages_round_half_away_from_zero_at_twelve_places` |
| `cargo test -p rrd-engine --lib` | 531 passed, 10 ignored; the policy test now also refuses a hidden key and a hidden total and groups a visible field |
| `cargo clippy -p rrflow-ql -p rrflow-arrow -p rrd-engine --all-targets` | no warnings |
| `cargo check --workspace --all-targets` | clean |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py` | all OK after `workspace_map.py` regenerated the workspace map; `cargo fmt --check` clean |

Two test expectations changed, both to the language's existing meaning: `SELECT … GROUP BY id` now parses (the refusal case is `HAVING`), and `PROJECT COUNT(id)` is a valid total (the refusal case is an unclosed `COUNT(id`).

## Coverage after this step

rrflowQL against SurrealQL: 21 of 56 built, 14 partial, 19 missing, 2 rejected. `read.group` is partial.

This step also corrects the previous step: its coverage rows named `rrflow/ql/tests/graph_traversal.rs` as the proof file for `graph.patterns`, but the tests had moved to `rrflow/ql/tests/graph_traversal/patterns.rs`, and `check_capability_coverage.py` fails on that. The rows now name the right file, and `capability-coverage.md` carries the current counts (it still said 16, 15, 23).

## Not covered

- `HAVING`, grouping by a computed value, `SUM` or `AVG` of a decimal, `ORDER BY` an `AVG`, totals other than `COUNT(*)` over a `MATCH` ranking, and SurrealQL's other aggregate functions (median, standard deviation, distinct counts).
- The count and grouped-count indexes still do not answer a total; a grouped query reads the source family within `max_input_rows`.
- No test groups a traversal or pattern source or a join, though they reach the same DataFusion path.
