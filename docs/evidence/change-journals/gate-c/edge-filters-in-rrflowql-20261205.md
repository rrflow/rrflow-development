# rrflowQL traversals filter the edges they walk

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/edge-filters-in-rrflowql-20261205`

**Owner:** rrflowQL graph reads in [Gate C](../../../roadmap/rrflow-1.0/gate-c.md); second part of increment I6 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `70b1b1c`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now".
- The coverage list marked `graph.edge-filters` missing, and reading the code confirmed it: a traversal walked every relation of its kind, and a `WHERE` on the result rows could only drop rows after the walk. It could not stop the walk crossing an edge, so a node reachable only through an excluded edge still came back, at the depth and by the path of that edge.

## Change brief

| | |
|---|---|
| Current behaviour | `traverse:rel ... DEPTH n` walks every edge of the relation kind |
| Target behaviour | `traverse:rel ... DEPTH n EDGE WHERE f op v [AND ...]` walks only edges whose properties pass every comparison, during the walk |
| Failure oracle | on rrflowMX and rrflowKV, the reached nodes, depths and paths match a hand-computed graph for each filter, across valid times, with and without `TO`; binding refuses an undeclared field, a wrong value type and an ordering against null |
| Stop conditions | no change to rows or read evidence of a traversal without `EDGE WHERE`; no SurrealDB names |

## Implementation

- `Source::Traversal` gains `edge_filters: Vec<Filter>` (omitted from JSON when empty). The parser reads `EDGE WHERE field op value [AND ...]` after `DEPTH`; the canonical form writes it back. Validation allows at most 16 comparisons, refuses `MATCH`, and refuses parameters.
- Binding (`rrflow/ql/src/plan/fields.rs`) requires each field to be a declared property of the relation and checks the value type against that property, with `WHERE`'s comparison rules.
- `edge_admitted` in `rrflow/ql/src/physical/graph.rs` decides one relation: equality and inequality on the value, a missing property read as null, orderings only between values of the same integer, unsigned-integer or string type. `AdjacencyExpansion::advance` and `traversal_rows` skip a relation that is not admitted, so the walk neither reads beyond it nor returns a row through it.
- The daemon's query attributes leave the filters out of the source identity; the canonical query digest beside it already tells filtered walks apart. GraphQL lowering sets none.

## Changed paths

- `rrflow/ql/src/syntax/{ast,parser}.rs`, `rrflow/ql/src/plan/fields.rs`, `rrflow/ql/src/physical/graph.rs`, `rrflow/ql/src/physical/graph/tests.rs`, `rrflow/ql/src/execute/rows.rs`, `rrflow/ql/src/graphql/lowering.rs`
- `rrflow/ql/tests/{graph_traversal,syntax_parser,query,golden,graphql_equivalence}.rs`
- `rrd/engine/src/runtime/query/attributes.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.json` (`graph.edge-filters` built; I6 in progress)

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql` | every target passes, including `edge_filters_decide_which_edges_a_traversal_walks_on_every_engine` and `edge_filters_parse_canonically_and_take_only_literals` |
| `cargo test -p rrd-engine --lib` | 531 passed, 10 ignored |
| `cargo clippy -p rrflow-ql -p rrd-engine -p rrd-contract --all-targets --locked -- -D warnings` | no warnings |
| `cargo check --workspace --all-targets --locked` | clean |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py` | OK |

The integration test's road graph is a→b (toll), a→c, b→d, c→d, d→e, where a→c weighs 9 until valid time 200 and 1 after. `weight < 5` drops `c` at valid time 100 and keeps it at 300, so the filter reads each edge as of the requested valid time. `label != "toll"` drops `b`, and `TO node:e` with that filter returns the path `a, c, d, e`, never the equally short path through `b`. `weight >= 2` stops the walk at `d`, because the only edge into `e` weighs 1.

## Coverage after this step

rrflowQL against SurrealQL: 21 of 56 built, 12 partial, 21 missing, 2 rejected.

## Not covered

- Parameters, `OR`, `NOT`, `IN` and `MATCH` inside `EDGE WHERE`; decimal ordering, as in `WHERE`.
- Filters on the nodes reached during the walk.
- Paths weighted by an edge field, patterns, links in joins and fetching linked records remain in I6.
