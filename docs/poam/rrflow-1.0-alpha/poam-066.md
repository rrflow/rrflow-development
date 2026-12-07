# POAM-066 — rrflowQL has no GROUP BY or SUM and MATCH takes one word

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-066`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Found by the 2026-11-08 dogfooding run of RRFlow on its own repository against
SurrealDB 4.0.0 and ArangoDB 3.12.13 (harness and results retained outside the
repository at `D:/localdev/devlabs/dogfood-corpus`; RRFlow 9 of 13 by default
and 10 of 13 at maximum limits against 11 and 12). Verified still present on
main `ab32ec16` on 2026-11-11. Grouping, sorting and sums finished in the client; a MATCH of several words means any of them, so the three-word text question took 3,845 ms with a client-side filter.

## Progress

On 2026-12-02 ORDER BY moved into the engine, with OFFSET, `COUNT(*)` and WHERE conditions combining `AND`, `OR`, `NOT` and `IN` ([journal](../../evidence/change-journals/gate-f/ql-order-offset-count-20261202.md)). Each executes in DataFusion at the read stamp and reports the query's read evidence. GROUP BY, SUM and multi-word MATCH remain, so this item stays open.

On 2026-12-05 GROUP BY moved into the engine with `COUNT`, `SUM`, `MIN`, `MAX` and `AVG`, ordered and paged by key or total, executing in DataFusion at the read stamp ([journal](../../evidence/change-journals/gate-f/group-by-in-rrflowql-20261205.md)). Multi-word MATCH remains, so this item stays open.

On 2026-12-05 the text part was found already half built: a MATCH of several words was accepted and ranked every document holding any of them, so the record's "takes one word" overstated it. `MATCH ALL` now ranks only documents holding every word, through the scan and the commit-time index, with the same scores; `MATCH ANY` names the existing rule ([journal](../../evidence/change-journals/gate-f/match-all-in-rrflowql-20261205.md)). With GROUP BY, ORDER BY and SUM in the engine, the closure evidence below is met on branch `claude/project-thread-iuckna`; this item closes with that branch's pull request.

## Impact

Aggregation and multi-word text questions finish in the client, so timings and correctness for them are not the engine's.

## Owning gates

F-03 mixed analytical operators and E-03 lexical access; D-02 plan P5 for MATCH, F-03 for aggregates.

Roadmap owner: [Gate F](../../roadmap/rrflow-1.0/gate-f.md), [Gate E](../../roadmap/rrflow-1.0/gate-e.md), [Gate D](../../roadmap/rrflow-1.0/gate-d.md).

## Closure evidence

Closed when multi-word MATCH with explicit AND and OR is native, and GROUP BY, ORDER BY and SUM execute in the engine with read evidence.

## Closure

Closed in pull request #563 (branch `claude/project-thread-iuckna`), which lands only through the merge queue on a green `pipeline / ci-gate`; the ledger row changes in the same pull request as the repair. The evidence meets the closure line above:

- GROUP BY with `COUNT`, `SUM`, `MIN`, `MAX` and `AVG`, ordered and paged by key or total, executes in DataFusion at the read stamp and reports read evidence ([journal](../../evidence/change-journals/gate-f/group-by-in-rrflowql-20261205.md)); ORDER BY did so from 2026-12-02.
- Multi-word MATCH is native with both rules: `MATCH ANY` (or plain `MATCH`) for any word and `MATCH ALL` for every word, through the scan and the commit-time index, narrowed before the top-k cut ([journal](../../evidence/change-journals/gate-f/match-all-in-rrflowql-20261205.md)).
- Not claimed: a timing rerun of the 2026-11-08 dogfooding corpus, which is retained outside the repository.
