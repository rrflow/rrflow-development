# POAM-097 — a live query does not apply the grant's data policy

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-097`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Read on 2026-12-02 at `main` `18892e5e6`, while adding field checks for ORDER BY and WHERE conditions ([journal](../../evidence/change-journals/gate-f/ql-order-offset-count-20261202.md)).

`RrdEngine::execute_query` (`rrd/engine/src/engine/query.rs`) authorizes the resource and applies the grant's `DataPolicy` with `apply_query_policy`:
- it appends the tenant and row predicates;
- it narrows the projection to the allowed fields;
- it refuses a filter or sort key on a hidden field.

`RrdEngine::poll_live_query` (same file) calls `authorize` for `QueryLivePoll` only, then `poll_live_query_page` parses and polls the query text as given. A role grant for `QueryLivePoll` can carry a `DataPolicy` (`ResourceGrant.data_policy`), and that policy is never applied.

## Impact

A principal whose live-poll grant restricts tenants, rows or fields receives every row and every field the query names, with deltas as they change. The restriction holds for one-shot queries and not for live ones.

## Owning gates

H-03 live-query delivery and the query authorization boundary in `rrd-engine`.

Roadmap owner: [Gate H](../../roadmap/rrflow-1.0/gate-h.md).

## Closure evidence

Closed when the live-poll path authorizes the resource and applies the same `apply_query_policy` as `execute_query`, and a test gives a live-poll grant a tenant, row and field policy and shows that rows, fields, filters and sort keys outside it are refused or withheld, on the first page and in later deltas.
