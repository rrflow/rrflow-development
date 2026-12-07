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

## Correction, 2026-12-05

The impact above is wrong, and the deficiency is narrower. `authorize` calls
`authorize_resource_without_data_policy`, which refuses any grant that carries
a data policy (`rrd/engine/src/engine/session/authorization.rs`, added in
`40a668243` on 2026-09-04, before this record). Live subscriptions do the same
through `authorize_session_policy`. So a principal whose live-poll grant has a
tenant, row or field policy was refused with `PermissionDenied`; it did not
receive rows or fields outside the policy. This was confirmed by running the
closure test below against the old authorization call: the first poll fails
with `PermissionDenied`.

What remains true: a live query does not apply the grant's data policy, so a
policy-restricted principal cannot use live queries or live subscriptions at
all, while the same grant works for one-shot queries.

## Repair

On branch `claude/project-thread-iuckna` (pull request #563, increment I9):

- `poll_live_query` authorizes with policy support and passes the grant's data
  policy to `poll_live_query_page`, which rewrites the query with the same
  `apply_query_policy` as `execute_query`.
- A live subscription takes the policy at open, connect, delivery,
  acknowledgement and renewal; a query the policy refuses fails at open. A
  changefeed subscription with a data policy is still refused, because a
  changefeed cannot withhold rows or fields.
- `a_live_poll_holds_only_the_rows_and_fields_its_policy_admits` and
  `a_live_subscription_takes_its_policy_and_a_changefeed_still_refuses_one`
  (`rrd/engine/src/engine/tests/security/live_policy.rs`) cover the first
  page, later deltas, a hidden-field change that yields no delta, a row that
  leaves the policy, and a refused filter, sort key and projection. With the
  rewrite removed, both fail with rows outside the policy.

The parent ledger row is closed in the same pull request, which lands only
through the merge queue on a green `pipeline / ci-gate`
([journal](../../evidence/change-journals/gate-h/live-query-data-policy-20261205.md)).
