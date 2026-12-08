# The cap on open pull requests removed

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/remove-open-pr-count-limit-20261208`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-messages-of-2026-12-08); [CI operations](../../../operations/ci.md#pull-request-limits); Gate J, J-01

**Starting revision:** `main` at `a724c89b5`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-08: "THAT IS THE DUMBEST FUCKING LIMIT EVER", "I NEVER REQUESTED IT", "GET IT THE FUCK OUT OF MY CODEBASE". Gate J, J-01.
- **Current behavior:** `scripts/ci/check_pr_governance.py` fails the newest pull request when more than five are open, or more than three by one author, unless it carries the `integration` label. Drafts count. On 2026-12-06 it refused pull request #566, finished and verified, because three drafts from other sessions were open under the owner's account, and a merge alarm (#567) opened for it.
- **Target behavior:** how many pull requests are open is not checked. The check no longer reads the list of open pull requests, the label, or a pull request's creation date. It still fails a pull request that changes no files, that targets a branch other than `main`, or whose merge base is older than three days; size stays an advisory.
- **Scope:** `scripts/ci/check_pr_governance.py`, `scripts/ci/test_pr_governance.py`, `AGENTS.md` (one paragraph), `docs/operations/ci.md` (the table and its text), one sentence in a roadmap plan, the owner direction record.
- **Failure oracle:** `python scripts/ci/test_pr_governance.py`: the check's facts hold no count, label or creation date, and reading a pull request makes one request, for the pull request itself.
- **Research, trace and debug decisions:** none.
- **Stop condition:** removing the cap would need a workflow change. Not met: the workflow calls the script and nothing else names the cap.

## What was read

`scripts/ci/check_pr_governance.py` whole; `scripts/ci/test_pr_governance.py` whole; `docs/operations/ci.md` lines 230 to 262; `AGENTS.md` lines 204 to 224; the workflow line that calls the script; by search, every other mention of the cap or the label outside evidence.

## Changed behavior

- A pull request is no longer refused for the number of others open.
- The `integration` label has no meaning to the gate.
- The exemption for pull requests opened before 2026-11-10 is gone with the cap it exempted them from; the empty, stacked and stale checks apply to every pull request alike, as they already did.

## Evidence

| Command | Result |
|---|---|
| `python scripts/ci/test_pr_governance.py` | 9 passed. It failed to parse once on a string literal in the rewritten test, which was corrected |
| `python scripts/ci/test_ci_lanes_policy.py`, `test_select_ci_lanes.py`, `test_selected_tests.py` | passed |
| `python scripts/ci/check_workflow.py` | passed |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

- That this pull request passes its own gate while four others are open. The gate runs the script from the candidate's checkout, so it should; that is seen when it runs.
- The remaining checks (empty, stacked, stale) were not asked about and are unchanged.

## Roadmap and POA&M

No status change.
