# The engine's Connectome pointer gets no pull requests of its own

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/no-pointer-pull-requests-20261211`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-11-what-has-no-benefit-leaves-chores-are-automated-on-the-developers-machine); [CI operations](../../../operations/ci.md#the-connectome-pointer-has-no-pull-requests-of-its-own); Gate J, J-01

**Starting revision:** `main` at `68151188a` on 2026-12-11.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-11: "EITHER MAKE IT BENEFICIAL OR GET IT THE FUCK OUT OF MY CODEBASE". Gate J, J-01.
- **Current behavior:** a session moves the `connectome/` pointer in a pull request of its own, with a journal and an index line, after each Connectome merge (#595, #604, #605 in two days). `git status` reports the pointer as changed whenever the local folder is ahead.
- **Target behavior:** no such pull request exists. The pointer moves only inside an engine pull request that needs newer Connectome content. `git status` does not report it.
- **Scope:** `.gitmodules` (two keys), `AGENTS.md` (one sentence), `docs/operations/ci.md` (one section), the owner direction record.
- **Files read:** `.gitmodules`; `rrd/engine/tests/workspace_architecture/submodules.rs` (reads only `path` and `url`, so the two new keys do not affect it); `scripts/dev/connectome_dev.py`; hand-made pin commit `9dc2813a0`; Connectome commit `b78a99fe`.
- **Failure oracle:** with the local `connectome/` folder ahead of the pointer, `git status` in the engine checkout is clean.
- **Stop condition:** the architecture test or the workflow policy rejects the new keys. See evidence.

## Evidence

| Check | Result |
|---|---|
| `python scripts/ci/check_workflow.py` | `CI policy OK` |
| `git config --file .gitmodules --get-regexp '^submodule\..*\.(path|url)$'` | still exactly one path and one url |
| The gate on this pull request | see the pull request |

## Not done

- No local tool or editor task yet moves Connectome's pin of the engine or starts the development loop.
- Connectome's ledger check is unchanged.
- Pull request #607 (a hosted bot for the pointer) was closed unmerged on the owner's word.

## Roadmap and POA&M

No status change.
