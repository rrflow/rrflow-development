# rrflowQL: whole-number literals typed everywhere a literal is bound

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/rrflowql-literals-everywhere-20261212`

**Owner:** [POAM-102](../../../poam/rrflow-1.0-alpha/poam-102.md); package Q1 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#52-rrflowql-language-10-rows); the [owner direction of 2026-12-12](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-12-a-package-is-the-whole-subject-planned-first-with-no-regression)

**Starting revision:** `main` at `3c3ea814d` on 2026-12-12.

## Change brief

- **Outcome and roadmap item:** POAM-102; H-08b. The owner, 2026-12-12: EDGE WHERE "should of been included with the work"; "proper planning zero regression".
- **Current behavior:** pull request 612 typed a whole-number literal by its field in WHERE and IN. Two other places still used the literal as written.
- **The plan, made before any change:** every place `rrflow/ql/src` binds or evaluates a literal, from a search for the literal expression:

| Place | Before this package | Needed |
|---|---|---|
| WHERE and IN (`plan/binding.rs`, `bind_value`) | typed by pull request 612 | nothing |
| GraphQL `where` (`graphql/lowering.rs`) | lowers to a WHERE filter, so typed by 612 | nothing |
| Schema `ASSERT` checks (`syntax/schema/checks.rs`) | already parsed by the property's type | nothing |
| EDGE WHERE, check (`plan/fields.rs`, `bind_edge_filters`) | as written: `grade >= 0` on a signed property refused | type it |
| EDGE WHERE, walk (`physical/graph.rs`, `edge_admitted`) | compared only like with like | compare whole numbers by value |
| A query index's own filters (`plan/binding.rs`, index candidates) | as written, and compared for exact equality with the query's typed filters (`plan/planner.rs`) | type them the same way |

- **Target behavior:** no place takes a whole-number literal as written.
- **Scope:** `rrflow/ql/src/plan/fields.rs`, `plan/binding.rs`, `physical/graph.rs`; `rrflow/ql/tests/graph_traversal.rs` (a signed `grade` on the road fixture and five cases), `rrflow/ql/tests/index_catalogue.rs` (one test and its fixture); POAM-102; the owner direction record.
- **Failure oracle:** both tests written first and seen failing.
- **Stop conditions:** a fix changes what an existing query returns. Not met: the complete suites below pass unchanged.

## What the plan found

The index row was not known when pull request 612 landed. With 612 alone, a materialized view defined with `priority = 3` on a signed field could be created and built, and the planner never chose it, because the view's filter stayed unsigned while the query's became signed and the two are compared for equality. Results were still right, read by a scan. Before 612 such a view could not be defined, so nothing that existed regressed; anything new would have been slow without a word.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --test graph_traversal edge`, before the fix | failed: `EDGE WHERE grade >= 0 …: filter value for "grade" does not match accepted types [Integer, Null]` |
| `cargo test -p rrflow-ql --test index_catalogue a_view_filtered`, before the fix | failed: selected `versioned_source_read`, expected `index:urgent-tickets` |
| both, after the fix | passed. Edges: `grade >= 0`, `> -3`, `= -7`, `< 0`, `!= 4` reach the nodes worked out by hand, on every engine the test runs. Views: `priority = 3` and `priority = -1` each choose their view and return its rows |
| `cargo test --locked -p rrflow-ql` | 13 test binaries passed, none failed |
| `cargo test --locked -p rrd-engine --lib` | 545 passed, 12 ignored, none failed (340 s) |
| `cargo clippy --locked --all-targets -p rrflow-ql -- -D warnings`; `cargo fmt --check` | clean |

Not run here: the engine's integration tests outside its library suite, and the other crates; candidate CI runs them.

## Not proven

- STEP patterns use the same check and the same edge comparison as traversals; no pattern test with a signed property was added.
- Connectome's query editor has not been checked for `-5`; it is in the Connectome package that follows this one.

## Roadmap and POA&M

POAM-102 stays closed; its record now says the closure was completed here. No gate status changes.
