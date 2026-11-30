# POAM-096 — the client supplies a claim's transaction time

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-096`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Read on 2026-11-30 at `main` `a47fd00a3`. In a bi-temporal store, transaction time is when the database recorded a fact, so the database assigns it. Here the caller does:

- The public `AssertClaim` mutation carries `tx_time` from the caller (`rrd/contract/src/transaction.rs`, `TransactionMutation::AssertClaim`). Validation requires only that it is greater than zero.
- The engine passes it unchanged into the stored claim (`public_claim` in `rrd/engine/src/engine/model/lower.rs`).

The owner direction of 2026-11-30 asks for "a true bi-temporal memory engine".

## Impact

- A claim's transaction time decides which of two corrections at one valid time wins (`rrflow_core::temporal::resolve_claim_versions`), and `changed_since` filters on it. A caller can therefore backdate a correction under an older one, or future-date one so it wins over every later correction.
- The runtime log cursor is assigned by the engine and is the "known at" axis of rrflowQL, so a query bounded by a cursor still excludes changes recorded after it. The claim's own `tx_time` field is not that cursor and can disagree with it.

## Remediation

rrflowTX assigns the transaction time at commit and the public mutation stops accepting one. A test shows that a caller cannot choose the transaction time of a stored claim, and that two corrections at one valid time resolve in commit order. Stored claims and recorded fixtures that carry caller-chosen times are re-read under the new rule, not rewritten.

## Owning gates

C-02 owns the snapshot transaction primitives and C-03 the canonical commit that stamps a claim.

Roadmap owner: [Gate C](../../roadmap/rrflow-1.0/gate-c.md).

## Closure evidence

Not yet produced.
