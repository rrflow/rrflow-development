# rrflowQL traversals search for a shortest path to a target

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/shortest-path-in-rrflowql-20261205`

**Owner:** rrflowQL graph reads in [Gate C](../../../roadmap/rrflow-1.0/gate-c.md); first part of increment I6 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `ac84f54`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now".
- The coverage list marked `graph.shortest-path` missing. Reading the code first: the breadth-first traversal (`rrflow/ql/src/physical/graph.rs`) already returns the first deterministic fewest-hops path to every node it reaches, and `docs/reference/query/multi-model.md` says so. A shortest path between two records could already be read by filtering the traversal on the target. The list undercounted that; what was missing was a search that stops once it reaches the target instead of reading the whole neighbourhood to the depth.

## Change brief

| | |
|---|---|
| Current behaviour | `traverse:rel START k:id DIRECTION d DEPTH n` reads every level to `n` |
| Target behaviour | `traverse:rel START k:id TO k:id DIRECTION d DEPTH n` returns only the target's row and reads no level past the one that reaches it |
| Failure oracle | the target row equals the full traversal's row for that node on rrflowMX and rrflowKV, across valid and known times; read evidence shows fewer relation and adjacency keys |
| Stop conditions | no change to rows or read evidence of a traversal without `TO`; no SurrealDB names |

## Implementation

- `Source::Traversal` gains `target: Option<RuntimeRef>` (omitted from JSON when absent, so existing serialized queries are unchanged). The parser reads `TO <kind>:<id>` after `START`, rejects a target equal to the start, and the canonical form writes it back.
- Binding (`rrflow/ql/src/plan/fields.rs`) requires the target type to be an endpoint of the relation, as for the start.
- `AdjacencyExpansion::advance` ends a walk at the level that reaches its target, so no further adjacency or relation identity range is requested. `traversal_rows` returns only the row that first reaches the target, in the same breadth-first, relation-reference order.
- The daemon's query attributes (`rrd/engine/src/runtime/query/attributes.rs`) include the target in the source identity. GraphQL lowering does not offer a target; it sets none.

## Changed paths

- `rrflow/ql/src/syntax/{ast,parser}.rs`, `rrflow/ql/src/plan/fields.rs`, `rrflow/ql/src/physical/graph.rs`, `rrflow/ql/src/physical/graph/tests.rs`, `rrflow/ql/src/execute/rows.rs`, `rrflow/ql/src/graphql/lowering.rs`
- `rrflow/ql/tests/{graph_traversal,syntax_parser,query,golden,graphql_equivalence}.rs`
- `rrd/engine/src/runtime/query/attributes.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.json` (`graph.shortest-path` built; I6 in progress)

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --locked` | every target passes, including `shortest_path_is_the_traversal_row_of_its_target_on_every_engine`, `shortest_path_reads_no_level_past_its_target`, `traversal_targets_parse_canonically_and_must_differ_from_the_start` and the unit test `a_target_stops_expansion_at_the_level_that_reaches_it` |
| `cargo test -p rrd-engine --lib --locked` | 531 passed, 10 ignored |
| `cargo clippy -p rrflow-ql -p rrd-engine --tests` | no warnings |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py` | OK |

On the chain a→b→c→d, the full walk to depth 8 reads three relation histories; the search for b reads one, and fewer adjacency keys.

## Coverage after this step

rrflowQL against SurrealQL: 20 of 56 built, 12 partial, 22 missing, 2 rejected.

## Not covered

- Paths weighted by an edge field (a cheapest path rather than a fewest-hops path) are not built.
- No test checks the binding refusal of a target whose type is not an endpoint of the relation.
- Edge filters while walking, patterns, links in joins and fetching linked records remain in I6.
