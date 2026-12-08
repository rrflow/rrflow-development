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

None yet. Closure needs `n > 500` and `n > -5` to bind and return the right rows on an `integer` field, in an rrflowQL test.
