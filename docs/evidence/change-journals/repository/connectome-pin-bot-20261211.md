# The engine's Connectome pin is moved by a bot

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-pin-bot-20261211`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-11-the-pins-and-the-ledger-are-managed-by-a-tool-not-by-hand); [CI operations](../../../operations/ci.md#the-connectome-pin-moves-by-itself); Gate J, J-01

**Starting revision:** `main` at `68151188a` on 2026-12-11.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-11: "THER EHAS TO BE A WAY WE HAVE AN EXTENSION […] MANAGE THAT FOR US". Gate J, J-01.
- **Current behavior:** a session moves the `connectome/` pin by hand: a branch, a one-line pointer change, a journal, an index line, a pull request and a gate. Three of the engine's 17 pull requests between 2026-12-10 and 2026-12-11 did only this (#595, #604, #605).
- **Target behavior:** GitHub's dependency bot opens the pin pull request; a workflow sets it to merge when `pipeline / ci-gate` is green; no journal per pin.
- **Scope:** `.github/dependabot.yml` (new), `.github/workflows/pin-auto-merge.yml` (new), `docs/operations/ci.md` (one section), the owner direction record.
- **Files read:** `.gitmodules`, `.github/workflows/merge-alarm.yml`, commit `9dc2813a0` (a hand-made pin), Connectome commit `b78a99fe` (its pin of the engine), the direction record's 2026-12-11 sections.
- **Failure oracle:** after a Connectome merge, a pull request by `dependabot[bot]` appears here, has auto-merge on, and merges on a green gate with no session involved.
- **Trace and research decision:** none; the pattern (a `pull_request` workflow with `pull-requests: write` that runs `gh pr merge --auto` for the bot's pull requests) is GitHub's documented one.
- **Stop condition:** the workflow policy check rejects the new workflow. Not met.

## Evidence

| Check | Result |
|---|---|
| `python scripts/ci/check_workflow.py` | `CI policy OK: 9 workflows, 16 substantive jobs` |
| `python scripts/ci/check_documentation.py` | see the pull request's gate |

## Not proven

- No bot pull request has been seen yet: the configuration only takes effect on `main`.
- Whether the gate passes on a bot pull request, which runs without secrets and with a read-only token.
- Whether the `ci` run on `main` starts for a merge that the workflow's token set to auto-merge.
- Connectome's pin of the engine and the conversion ledger are not automated here.

## Roadmap and POA&M

No status change.
