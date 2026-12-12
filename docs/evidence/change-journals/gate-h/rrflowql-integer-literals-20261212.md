# rrflowQL: a whole-number literal filters an integer field, and may be negative

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/rrflowql-integer-literals-20261212`

**Owner:** [POAM-102](../../../poam/rrflow-1.0-alpha/poam-102.md); package Q1 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#52-rrflowql-language-10-rows); [Gate H](../../../roadmap/rrflow-1.0/gate-h.md), H-08b

**Starting revision:** `main` at `a426dda26` on 2026-12-12.

## Change brief

- **Outcome and roadmap item:** POAM-102; H-08b. Owner, 2026-12-12: continue the conversion to native RRFlow. Package Q1.
- **Current behavior:** the parser turns every number into an unsigned value, and the binder accepts a filter value only if it is exactly the field's type. So `WHERE units > 2` on an `integer` field is refused with "filter value for \"units\" does not match accepted types [Null, Integer]", and a negative number cannot be written at all.
- **Target behavior:** a whole-number literal takes the number type of the field it is compared with; `-5` is a negative whole number. A parameter is left as its caller typed it. A value the field cannot hold is still refused.
- **Scope:** `rrflow/ql/src/plan/fields.rs` (`literal_for`), `rrflow/ql/src/plan/binding.rs` (`bind_value` and its two callers), `rrflow/ql/src/syntax/parser.rs` (`value_expr`), `rrflow/ql/tests/query/grouping.rs` (one test); POAM-102 and its ledger row; the plan's Q1 row.
- **Failure oracle:** the new test, written first and seen failing with the refusal above.
- **Research decision:** none.
- **Trace and debugging decision:** none.
- **Stop conditions:** the fix needed a value's stored type to change, or a parameter's. Not met.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrflow-ql --test query a_whole_number_literal`, before the fix | failed: `WHERE units > 2 PROJECT id, units: RRD query engine binding error: filter value for "units" does not match accepted types [Null, Integer]` |
| the same, after the fix | passed, on the in-memory and the persistent engine, six filters against a plain Rust reference |
| `cargo test --locked -p rrflow-ql` | 13 test binaries passed, none failed |
| `cargo test --locked -p rrd-engine --lib query` | 10 passed |
| `cargo clippy --locked --all-targets -p rrflow-ql -- -D warnings`; `cargo fmt --check` | clean |

Not run here: the whole `rrd-engine` suite and the whole workspace; candidate CI runs them.

## Not proven, and not changed

- **`EDGE WHERE`.** Its filters are checked but not rewritten (`rrflow/ql/src/plan/fields.rs`, the edge-filter check), so a whole number there must still match the relation property's type exactly. Not fixed here.
- **Connectome's editor.** Whether its rrflowQL highlighting marks `-5` as valid was not checked.
- **Decimals.** `2.5` is not a literal in rrflowQL; unchanged.

## Roadmap and POA&M

POAM-102 closed on the evidence its own record names. No gate status changes.
