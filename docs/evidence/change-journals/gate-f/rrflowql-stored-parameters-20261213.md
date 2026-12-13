# rrflowQL: stored parameters, and any value as a query parameter

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/rrflowql-stored-parameters-20261213`

**Owner:** package Q4 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#52-rrflowql-language-10-rows); the [owner direction of 2026-12-12 and 2026-12-13](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-12-and-2026-12-13-finish-the-subject-go-on-to-the-next-and-only-then-wait-on-ci)

**Starting revision:** branch `ql/expressions-clauses-20261212` at `3b79a0308` (pull request 615), itself on `main` at `e8466dcb6`.

## Change brief

- **Outcome and roadmap item:** Gate F. The owner, 2026-12-07: a named parameter is kept by the engine, not in Connectome's configuration.
- **Current behavior:** a `$name` exists only for the one request that sends its value, and a request sends only a scalar or a flat list of numbers. Nothing in the engine holds a named value.
- **The plan, every place it applies:**

| Place | Before | In this package |
|---|---|---|
| The schema registry (`rrflow/core/src/schema/registry.rs`, `types.rs`) | tables, organisation | `parameters`, its name rule and count limit; serialized only when not empty |
| The canonical schema encoding (`rrflow/core/src/runtime/encoding.rs`) | | an appended section only when a parameter exists, so every committed schema keeps its digest |
| Schema statements (`rrflow/ql/src/syntax/schema.rs`, `schema/parse.rs`, `schema/apply.rs`, `schema/parameter.rs` new) | `TABLE`, `DROP TABLE`, organisation | `PARAM`, `DROP PARAM`, the value grammar, canonical text that reads back |
| Describing the schema (`execute/rows/schema.rs`, `plan/fields.rs`) | table, domain, category | `schema:parameter` |
| Binding a query (`plan/binding.rs`) | the request's parameters | the stored ones for names the request leaves out, from the schema at the known cursor; a list parameter's members after `IN` |
| A subquery, HAVING, computed columns, NEAREST, the valid time | read the same parameter set | nothing more: each takes it from the binder |
| The known cursor | the request's | unchanged on purpose: it selects the schema the stored values come from |
| The query request (`rrd/contract/src/query.rs`, `protocol.rs`) | scalars and a flat list of numbers | any value, nested at most 8 deep, inside the existing 64 KiB |
| The engine's schema write and read | carry the schema as statement text | nothing to change: `PARAM` is a statement |
| Live queries, export, subscriptions | bind through the same binder | take stored parameters with no change |
| Records | | the component page, the query reference, capability coverage, the operation's description, the conversion plan |

- **Target behavior:** as the third column.
- **Failure oracle:** `rrflow/ql/tests/query/parameters.rs` on both engines, and `rrd-engine` test `query_parameters` through transactions and `execute_query`.
- **Stop conditions:** a schema with no parameter changes its digest or its serialized form. Checked by the test `parameter_statements_read_back_and_refuse_what_they_cannot_hold` and by every existing suite passing unchanged.

## Files read

Complete: `rrflow/ql/src/syntax/schema/{parse,words}.rs`, `rrflow/ql/src/execute/rows/schema.rs`. In part: `rrflow/ql/src/syntax/schema.rs` (1 to 210, 383 to 406), `schema/apply.rs` (18 to 200, 279 to 366), `schema/checks.rs` (140 to 193), `rrflow/core/src/schema/registry.rs` (1 to 185), `rrflow/core/src/runtime/encoding.rs` (20 to 60, 268 to 420), `rrd/contract/src/query.rs` (100 to 160). Not read: how the engine turns a schema write into a registry (`rrd/engine`), on the evidence that the engine test writes `PARAM` through it and reads it back.

## What building it found

- **`rrflow-core` has a size limit** (`architecture.toml`, 11,834 lines) and stood 80 lines under it. The registry is core's, so the parameter type lives there; it was kept to a struct, a name rule and a count limit, and the value grammar and its limits live in `rrflow-ql`.
- **One expectation of mine was wrong, not the code:** `qty * $factor` with a stored `7` is unsigned, because both sides are; the test first expected an integer.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --test query parameters` | 4 passed after the expectation above was corrected (first run: 3 passed, 1 failed on it) |
| `cargo test -p rrflow-ql` | all 13 binaries passed |
| `cargo test -p rrd-engine --lib -- a_stored_parameter_is_written` | passed on its first run |
| `cargo clippy -p rrflow-core -p rrflow-ql --all-targets -- -D warnings` | clean |
| `python scripts/dev/refresh_contract.py` | 96 operations; the OpenAPI digest changes to `db9ec467` because the description of `query-execute` changed |

The whole suites, run before anything was pushed:

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib` | 548 passed, 0 failed, 12 ignored |
| `cargo test -p rrflow-core -p rrd-contract` | passed after one test was rewritten: `query_contract_is_transport_neutral_bounded_and_strict` asserted that an empty list, a list of strings, a nested list, a decimal and a map are refused as parameters. It now asserts each is accepted and that nesting past 8 is refused |
| `cargo test -p rrd-client -p rrd-server --lib --tests` | 86 passed. With examples included the `rrflowdb` example does not link on Windows in a debug build, which is [POAM-100](../../../poam/rrflow-1.0-alpha/poam-100.md) and not this change |
| `cargo clippy -p rrflow-core -p rrflow-ql -p rrd-contract -p rrd-engine --all-targets -- -D warnings`, `cargo fmt --all --check` | clean |
| `check_code_shape.py`, `check_architecture.py` (core within its limit), `check_generated_surfaces.py`, `check_selected_tests.py`, `check_documentation.py`, `check_capability_coverage.py` | passed; the coverage check first refused a built capability that still named an increment to close in |

## Not proven

- No real-HTTP test sends a list or a map as a query parameter; the engine test calls `execute_query` with them.
- Connectome does not yet list or edit stored parameters; that is the other half of this package.

## Roadmap and POA&M

Package Q4's engine half is marked done in the conversion plan. No POA&M row changes.
