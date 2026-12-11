# The conversion plan gains measurements, logs and models

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/plan-monitor-and-models-20261211`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-11-what-was-removed-is-represented); the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#9-changes-since-the-plan-was-written)

**Starting revision:** `main` at `186b7cbf7` on 2026-12-11; Connectome `main` at `630d1419`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-11: what was removed without being represented is represented. Gate H, H-06.
- **Current behavior:** the plan covers the 73 rows that were blocked on the engine when it was written. The monitor view had no ledger row, so it was in no group; the three model rows are "missing on both sides" and were outside the plan.
- **Target behavior:** the plan records package A1 as done, and gains group 9 (measurements and logs) and group 10 (models) with the boundary and packages of each.
- **Scope:** the plan record, the owner direction record, this journal. Documentation only.
- **Failure oracle:** every one of the 21 leftover declarations of Connectome pull request 161 belongs to a feature that has ledger rows and a group in the plan.
- **Stop condition:** a leftover belongs to no feature. Not met.

## Evidence

| Check | Result |
|---|---|
| The 21 leftovers by feature | authentication 3, functions 1, mini embed 1, tables and schema views 4, migration 9, monitor 3; table in Connectome's journal `removed-declarations-accounted-2026-12-11.md` |
| Connectome ledger after pull request 165 | 351 rows: 186 native, 59 partial, 71 the engine cannot do |
| Free space on the checkout's drive | 488 GB; nothing deleted |

## Not proven

- The files named for groups 9 and 10 were found by name; none was read.
- The migration rows stay "not applicable"; whether RRFlow needs its own check before an engine or storage-format upgrade is not decided.
- The work parked under `target` is not audited.

## Roadmap and POA&M

No status change.
