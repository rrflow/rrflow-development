# POAM-102 — rrflowQL reads every number literal as unsigned, so an integer field cannot be compared

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-102`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2026-12-08 on `main` at `a724c89` against a served engram. After `TABLE t document (n integer, …)`, the query

```text
FROM record:t AT VALID 2000 KNOWN HEAD WHERE tag = "t3" AND n > 500 PROJECT id, n
```

is refused with `RRD query engine binding error: filter value for "n" does not match accepted types [Null, Integer]`.

`rrflow/ql/src/syntax/parser.rs` turns every number token into `RuntimeValue::Unsigned` (`TokenKind::Number`), and `rrflow/core/src/schema/types.rs` matches an `Integer` field only to `RuntimeValue::Integer`, so a literal never matches an `integer` field. Declaring the field `unsigned` works; the internal build does that.

## Impact

The ordinary filter on an `integer` field, the type a person reaches for first, fails. A negative literal cannot be written at all.

## Owning gates

H-08b owns canonical relational values; the rrflowQL schema work owns the literal's type.

Roadmap owner: [Gate H](../../roadmap/rrflow-1.0/gate-h.md).

## Closure evidence

Closure needed `n > 500` and `n > -5` to bind and return the right rows on an `integer` field, in an rrflowQL test.

Closed on 2026-12-12. A whole-number literal now takes the field's number type when the query is bound (`literal_for` in `rrflow/ql/src/plan/fields.rs`, used by `bind_value` in `rrflow/ql/src/plan/binding.rs`), and a leading minus is read as a negative whole number (`value_expr` in `rrflow/ql/src/syntax/parser.rs`). A parameter keeps the type its caller gave it.

`a_whole_number_literal_filters_an_integer_field_and_may_be_negative` (`rrflow/ql/tests/query/grouping.rs`) was written first and failed with the refusal quoted above. It now passes on the in-memory and the persistent engine: `units > 2`, `units > -5`, `units = -3`, `units < 0`, `units IN (-3, 4)` and `units <= -6` each return the rows a plain Rust filter over the same sales returns; an unsigned field still takes a whole number and refuses a negative one.

That first change left two places untyped, and the owner asked on 2026-12-12 why they were not part of it. Both were done the same day ([journal](../../evidence/change-journals/gate-h/rrflowql-literals-everywhere-20261212.md)): an `EDGE WHERE` filter takes the relation property's type and the edge is compared by value, and the filters inside a query index's definition are typed as a query's are, so a view filtered on a signed field is chosen for the same filter. Every place rrflowQL binds a literal was listed first; none is left as written.

The parent ledger row is closed in the same pull request.
