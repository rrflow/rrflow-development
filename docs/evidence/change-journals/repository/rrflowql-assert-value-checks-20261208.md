# rrflowQL ASSERT value checks, held at commit

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflowql-assert-value-checks-20261208`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md), section 4 (package 6); [owner direction of 2026-11-24 to 2026-11-29](../../../roadmap/engine-structure-owner-direction-20261129.md); follows [the schema travels as rrflowQL text](schema-as-rrflowql-text-20261208.md).

## Change brief

Baseline: `main` at `7d0ceeff0` (PR #570 merged). Current behavior: a field declares a type, `REQUIRED` and `UNIQUE`; nothing else about its values. The live run on #570 showed `score integer ASSERT score >= 0` does not parse.

Target: a field takes `ASSERT` clauses joined with `AND`: `name >= v`, `>`, `<=`, `<`, `name IN (v, ...)`, `name LENGTH <= n` and `LENGTH >= n`. rrflowQL parses and prints them; rrflowKV refuses a commit whose value fails one, naming the check; a revision that tightens a check is checked against current rows, as every schema revision is.

Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be". Owner, 2026-12-07: "rrflowQL" owns schema. Owner, 2026-12-07: "STOP FUCKING PROMISINMG AND BUILD THE FUCKING CODE".

Failure oracle: a value outside a check commits; a value inside one is refused; a catalogue with checks does not read back as the same catalogue; a catalogue without checks changes its encoded digest. Stop condition: the durable change-log format would change for catalogues without checks (it does not: bit 1 of the `required` byte marks checks, and is 0 when there are none).

Research decision: none. Trace and debugging decision: none; no trace target changes.

## Traceability

| Was | Is |
|---|---|
| `RuntimePropertySchema { value_type, required }` | adds `checks: Vec<RuntimeValueCheck>` (`rrflow/core/src/schema/types.rs`); encoded after the `required` byte only when present (`runtime/encoding.rs`) |
| No value checks in rrflowQL | `rrflow/ql/src/syntax/schema/checks.rs` parses and prints them; a check names its own field, takes a literal of the field's type, and order checks apply only to integer, unsigned, decimal and string fields |
| No value checks at commit | `rrflow/kv/src/access/semantic_commit/value_check.rs`, called from `validate_properties` |
| Value ordering (`compare_values`, `is_orderable`, exact decimal compare) private to `rrflow/vector/src/filter.rs` | one owner, `rrflow/kv/src/value_order.rs`; vector filters and `ASSERT` both use it, and rrflowQL uses it to accept a decimal literal |
| Five catalogue-rule tests in `rrflow/core/src/schema/tests.rs` | `rrflow/ql/tests/schema_registry.rs`, unchanged, so `rrflow-core` stays within its line limit |

## Defect found and fixed

The exact-decimal comparison gave zero a magnitude of one digit, so every decimal between -1 and 1 compared below zero: `0.01 > 0` was false and `-0.01 < 0` was false. It was in rrflowVector's filters before this package. The live run found it (`price decimal ASSERT price > 0` refused `0.01`). Zero now sits between the negatives and the positives; `value_order::tests` covers five zero cases.

## Verification (Linux, local)

- `cargo check --workspace --tests`: clean.
- `cargo test -p rrflow-core -p rrflow-kv -p rrflow-ql -p rrflow-vector`: 648 passed, 0 failed, before the zero fix.
- After the zero fix: `cargo test -p rrflow-core -p rrflow-kv -p rrflow-ql -p rrflow-vector -p rrd-engine --no-fail-fast`: 1251 passed, 0 failed.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `check_architecture` (core within 11834 lines), `check_code_shape`, `check_documentation`, `check_generated_surfaces` (OpenAPI unchanged), `check_workflow`, `check_capability_coverage` (`schema.value-checks` now partial: pattern checks not built), `check_read_closure`, `check_selected_tests`, `build_execution_inventory --check`, `render_navigation --check`: clean.
- Not run locally: the SDK conformance job, the installed-lifecycle and native jobs, macOS and Windows.
- New tests: `asserted_values_are_checked_at_commit` (rrflowMX store and the rrflowKV store: two refusals naming the check, the cursor unchanged, a passing write, a tightened check refused against a current row); `a_catalogue_reads_and_prints_as_the_same_catalogue` now carries a table with all seven check kinds; `refusals_name_what_is_wrong` gains six `ASSERT` refusals.
- Live RRD (fresh install, `rrflow serve`, HTTP only; script and output in the project folder `rrflow-audit/assert-20261208/`): the declaration and a valid write commit; `score -1`, `score 101`, `stage "retired"`, a 20-character title and `price 0.00` are each refused naming the check; a write at every bound (`score 100`, `price 0.01`, a 12-character title) commits; tightening to `score <= 50` while a row holds 100 is refused naming that row's value; an `ASSERT` naming another field is refused at parse; the catalogue reads back as rrflowQL text with every check.
- Still wrong, not in this package: refusals reach HTTP wrapped as `Query("...")`, a Rust debug form.
