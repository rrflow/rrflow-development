# The merge queue removed, and the owner's answers of 2026-12-09 recorded

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/no-merge-queue-rebuild-natively-20261209`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-answers-of-2026-12-09); [CI operations](../../../operations/ci.md); Gate J, J-01

**Starting revision:** `main` on 2026-12-09, after pull request #578.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-09: "CANCEL THIS DOUBLE BULLSHIT", and "REBUIOLD THEM NATIVELY". Gate J, J-01.
- **Current behavior:** each repository's ruleset required a merge queue. A pull request ran its checks as a candidate and again in the queue, and the queue removed a pull request stacked on another with `INVALID_MERGE_COMMIT`; three such alarms were open in Connectome.
- **Target behavior:** no merge queue. A pull request merges when its one run of the gate is green. The other rules stand: a pull request is required, the gate check is required, no deletion, no force push.
- **Scope:** a repository setting in two repositories (not a file): the `merge_queue` rule removed from ruleset `25439032` (`rrflow/rrflow-development`) and `25803168` (`rrflow/connectome-development`). In this repository: `AGENTS.md` (five sentences), `docs/operations/ci.md` (one invariant, with what is given up), the owner direction record.
- **Failure oracle:** a pull request merges after one green run with no queue entry.
- **Stop condition:** removing the rule would also remove another rule. Not met: each ruleset was read back and holds `deletion`, `non_fast_forward`, `pull_request` and `required_status_checks`.

## What was done outside the repository

- Each ruleset was saved as it was before the change (kept in the session's scratch folder, not committed) and written back without its `merge_queue` rule.
- Connectome pull requests #144 to #148, green and thrown out of the queue or waiting, were read for deletions and stylesheet changes (none of either; they are stacked on each other) and merged in order. #149, #150 and #153 were set to merge when green.

## Evidence

| Check | Result |
|---|---|
| Ruleset read back, both repositories | `deletion, non_fast_forward, pull_request, required_status_checks` |
| Connectome #144, #145, #146, #147, #148 | each merged on its one green run; alarms #151, #152 and #154 closed |
| Desktop capture of Connectome `d3f23945` over an engine built from `72630086` | dark teal and burnt orange, as on 2026-12-08 and in the stored baseline |
| `python scripts/ci/check_documentation.py`, `check_workflow.py`, `test_ci_lanes_policy.py` | passed |

## Not proven, and given up

- Two pull requests that each pass alone and break together now reach `main`. The `Main is red` alarm reports it after the fact.
- The workflows still declare a `merge_group` trigger and cache rules for it. They no longer fire and were not removed here.
- Most of `docs/operations/ci.md` still describes the queue; one invariant says it is gone and dates the rest.

## Follow-up, 2026-12-09

Removing the queue left Connectome `main` untested after a merge, because its CI ran only on pull requests and queue candidates. The owner answered "YES" to a run on each push to `main`; Connectome pull request #158 adds it and drops the unused `merge_group` trigger there. `python scripts/ci/test_merge_alarm.py` in Connectome passed.

## Roadmap and POA&M

No status change.
