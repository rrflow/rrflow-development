# rrflowQL matches graph patterns over different relations

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/graph-patterns-in-rrflowql-20261205`

**Owner:** rrflowQL graph reads in [Gate C](../../../roadmap/rrflow-1.0/gate-c.md); third part of increment I6 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `0f9111c`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now".
- The coverage list marked `graph.patterns` missing. Reading the code confirmed it: a traversal walks one relation kind, keeps only the first path to each node, and its start is a literal, so no query could ask for "the cities of the companies Ann works at" (`works_at` then `located_in`), or for every path rather than one per node. A join of two traversals cannot express it either, because the second traversal cannot start from the first one's rows.

## Change brief

| | |
|---|---|
| Current behaviour | a graph read walks one relation kind, one path per reached node |
| Target behaviour | `FROM pattern START k:id STEP rel dir [EDGE WHERE ...] STEP ...` returns every path that takes one edge per step, in order, over 1 to 8 steps, never the same edge twice |
| Failure oracle | on rrflowMX and rrflowKV, rows equal an independent restatement over the complete change log for random temporal graphs with two relation kinds, self-loops, revisions and retirements, at several valid times and known cursors; a typed company graph returns the hand-computed paths; binding refuses a step that cannot follow; a match count over the input-row budget fails |
| Stop conditions | no change to rows or read evidence of a traversal; no SurrealDB names |

## Implementation

- `Source::Pattern { start, steps }` with `PatternStep { relation, direction, edge_filters }` in `rrflow/ql/src/syntax/pattern.rs`, which also now holds the edge-filter canonical form and validation shared with traversals. `Source::walks_graph` replaces the traversal-only checks in the parser (no SELECT source), the planner, the index definition and the catalogue.
- The parser reads `pattern START ... STEP ...`; traversal and pattern share `walk_start`, `direction` and `edge_filters`.
- Binding (`bind_pattern` in `rrflow/ql/src/plan/fields.rs`) requires a record-like start, a registered relation per step, valid edge filters, and that each step's relation leaves, in its direction, from a kind the previous step reaches.
- `TraversalPlan` (`rrflow/ql/src/physical/graph.rs`) now holds steps: a traversal repeats its one step and skips visited nodes; a pattern takes step *i* at depth *i* and may reach a node again. The adjacency reader requests each level's adjacency for that level's relation.
- `pattern_rows` (`rrflow/ql/src/physical/graph/pattern.rs`) enumerates paths depth first in relation-reference order and returns a budget error once the paths exceed the input-row budget, which `load` now passes down to `rows_for_source`. Row identities use the traversal family with an even number of components, so they never collide with a traversal's seven.
- GraphQL does not lower to a pattern; its schema admits none. The daemon's query attributes name the start and steps.

## Changed paths

- `rrflow/ql/src/syntax/{ast,parser,pattern}.rs`, `rrflow/ql/src/syntax.rs`
- `rrflow/ql/src/plan/{fields,planner,sources}.rs`, `rrflow/ql/src/catalog.rs`, `rrflow/ql/src/index/types.rs`
- `rrflow/ql/src/physical/graph.rs`, `rrflow/ql/src/physical/graph/{pattern,tests}.rs`
- `rrflow/ql/src/execute/{read_path,rows,run}.rs`, `rrflow/ql/src/graphql/{lowering,schema}.rs`
- `rrflow/ql/tests/{graph_traversal,syntax_parser}.rs`, `rrflow/ql/tests/graph_traversal/patterns.rs`
- `rrd/engine/src/runtime/query/attributes.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.json` (`graph.patterns` partial; I6 in progress)

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql` | every target passes, including `patterns_match_every_path_of_the_exact_graph_oracle_on_every_engine`, `patterns_chain_steps_over_different_relations_on_every_engine` and `patterns_parse_canonically_and_take_one_to_eight_steps` |
| `cargo test -p rrd-engine --lib` | 531 passed, 10 ignored |
| `cargo clippy -p rrflow-ql -p rrd-engine --all-targets --locked -- -D warnings` | no warnings |
| `cargo check --workspace --all-targets --locked` | clean |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py` | OK |

The typed test proves, among others: `works_at` then `located_in` from Ann gives three paths at valid time 100 and two at 200, after `acme`'s second location ends; `works_at OUTGOING` then `works_at INCOMING` gives Bob but not Ann back over the same edge; two `knows` steps return to Ann over two different edges.

## Coverage after this step

rrflowQL against SurrealQL: 21 of 56 built, 13 partial, 20 missing, 2 rejected. `graph.patterns` is partial, not built, because SurrealQL patterns can branch and filter nodes.

## Not covered

- Branching patterns, filters on the nodes a step reaches, variable-length steps (`STEP knows BOTH 1..3`) and a pattern target.
- No test checks read evidence for a pattern beyond its operator being the adjacency traversal.
- Links in joins and fetching linked records remain in I6.
