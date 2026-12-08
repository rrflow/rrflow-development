# rrflowQL walks a traversal or a pattern from each record of a join

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/each-record-walks-in-rrflowql-20261205`

**Owner:** rrflowQL graph reads in [Gate C](../../../roadmap/rrflow-1.0/gate-c.md); fourth part of increment I6 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `14f8a00`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now"; the coverage list is to show rrflowQL "fully established to compete".
- The coverage row `graph.into-joins` was partial: a traversal could sit in a join, but it began at one named record, so "who does each person know" needed one query per person.

## Files read

- **Syntax:** `rrflow/ql/src/syntax/{ast,parser}.rs` (`Source::Traversal`, `Query::validate`, `traversal_source`, `walk_start`).
- **Planning:** `rrflow/ql/src/plan/{binding,fields,sources,planner}.rs`, `rrflow/ql/src/catalog.rs` (`version_sources_for_source`, `normalize_version_sources`).
- **Execution:** `rrflow/ql/src/execute/{read_path,rows,run,shape}.rs`, `rrflow/ql/src/physical/graph.rs`, `rrflow/ql/src/physical/graph/{state,pattern}.rs`.
- **Other users of the start:** `rrflow/ql/src/graphql/lowering.rs` (GraphQL already refuses a traversal with a join), `rrd/engine/src/runtime/query/attributes.rs` (trace attribute).

## Change brief

| | |
|---|---|
| Current behaviour | a traversal on a join's right side starts at one named record |
| Target behaviour | `FROM record:k JOIN traverse:rel START EACH k DIRECTION d DEPTH n ON id = start_id` walks once from every current record of `k`; each row is the single-start row for that record plus `start_kind` and `start_id`. `JOIN pattern START EACH k STEP …` does the same for a pattern |
| Failure oracle | on seeded temporal graphs, for every direction, two depths, three valid times and two known cursors, the joined rows equal one independent oracle traversal per current record joined by hand, on rrflowMX and rrflowKV, and both engines return the same executions; the same for three pattern shapes against the pattern oracle |
| Stop conditions | no change to single-start traversal rows or identities; `EACH` only where every walk pairs with the record it began at |

## Implementation

- **Syntax.** `WalkStart { One(RuntimeRef), Each { each } }` in the new subject file `rrflow/ql/src/syntax/walk.rs`, with its join rules, which keeps `ast.rs` under the 800-line limit, serialised untagged so a one-record start keeps its JSON form. `START EACH person` parses to `Each`; `START each:ann` is still a record named by a type called `each`, told apart by the colon. Canonical text is `START EACH person`.
- **Validation.** `EACH` is refused in `FROM`. In a join it needs `FROM record:<same type>`, `ON id = start_id`, and no `TO`.
- **Binding.** The start type must be a record-like endpoint of the relation, as before. `EACH` rows add `start_kind` and `start_id` to the field catalogue.
- **Read.** The read source for `EACH` is the record family of the type, the same family the left side already reads, so the plan has one source. The adjacency read accepts a traversal whose start type that family covers.
- **Expansion.** `AdjacencyExpansion::begin` opens one walk per current record of the type (`GraphState::records_of`), each reading only the adjacency it visits.
- **Patterns.** `Source::Pattern` takes the same `WalkStart` and the same join rules; `pattern_rows` builds each step's edges once and matches from each start in record order, with one input budget across all starts.
- **Rows.** `traversal_rows` builds the incident edges once and a `Walker` walks from each start in record order. Rows past the input-row budget stop the read with a budget error, the same outcome the run's input check gives, only earlier.

## Changed paths

- `rrflow/ql/src/syntax.rs`, `rrflow/ql/src/syntax/{ast,parser,walk}.rs`, `rrflow/ql/src/plan.rs`, `rrflow/ql/src/plan/{fields,sources}.rs`, `rrflow/ql/src/execute.rs`, `rrflow/ql/src/execute/{read_path,rows}.rs`, `rrflow/ql/src/physical/graph.rs`, `rrflow/ql/src/physical/graph/{state,pattern,tests}.rs`, `rrflow/ql/src/graphql.rs`, `rrflow/ql/src/graphql/lowering.rs`
- `rrflow/ql/tests/{graph_traversal,syntax_parser,query,golden,graphql_equivalence}.rs`, `rrflow/ql/tests/graph_traversal/patterns.rs`
- `rrd/engine/src/runtime/query/attributes.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.json`

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --test graph_traversal` | 13 passed, including `each_start_joins_every_record_to_its_own_walk_on_every_engine` and `patterns_from_each_record_join_every_record_to_its_own_paths_on_every_engine` |
| Same, with the expansion opening only the first record's walk | failed in `each_start_joins_every_record_to_its_own_walk_on_every_engine` |
| Same, with `pattern_rows` matching only from the first record | failed in `patterns_from_each_record_join_every_record_to_its_own_paths_on_every_engine` |
| `cargo test -p rrflow-ql --lib physical::graph` | 5 passed, including `a_walk_from_each_record_opens_one_walk_per_current_record` and `rows_from_each_record_name_their_start_and_stay_within_the_input_bound` |
| `cargo test -p rrflow-ql --test syntax_parser` | 21 passed, including `a_join_walks_from_each_left_record_and_refuses_every_other_pairing` (canonical and JSON round trips for a traversal and a pattern, and eight refusals) |
| `cargo test -p rrflow-ql` | every target passes |
| `cargo test -p rrd-engine --lib` | 535 passed, 10 ignored |
| `cargo clippy -p rrflow-ql -p rrd-engine --all-targets -- -D warnings` | no warnings |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py`, `test_capability_coverage.py` | OK. The first `check_code_shape.py` run failed: `ast.rs` over 800 lines, a `Result<_, String>` and a second allowed `too_many_arguments`; the start moved to `walk.rs`, the error became `Error::Budget` and the walk became a `Walker` |

## Coverage after this step

Counts are unchanged: 21 of 56 built, 15 partial, 18 missing, 2 rejected. `graph.into-joins` stays partial: per-record traversals and patterns are built, but a traversal inside `WHERE`, a list of reached nodes nested in each record's row, and a left `WHERE` that narrows which records are walked are not.

## Not covered

- Every current record of the type is walked even when the left side's `WHERE` keeps few of them; the rows are right, the work is not yet narrowed.
