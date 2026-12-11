# Pin Connectome at d6a94d58: the native Functions view

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-pin-d6a94d58-20261211`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-11-work-off-the-latest-the-checks-came-too-early); the [Connectome checkout](../../../reference/client/connectome.md#repository-checkout)

**Starting revision:** `main` at `c4a889419` on 2026-12-11; Connectome pinned at `c9bd1d7e`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-11: "we need to be working at all times off the latest". Gate H, H-06.
- **Current behavior:** the engine's `connectome` gitlink is `c9bd1d7e`. Connectome `main` is `d6a94d58`, one merge ahead: pull request 163, the native Functions view.
- **Target behavior:** the gitlink is Connectome `main`.
- **Scope:** the `connectome` gitlink, the owner direction record, this journal.
- **Failure oracle:** `git ls-tree HEAD connectome` names `d6a94d58`, and that commit is the head of Connectome `main`.
- **Stop condition:** Connectome `main` has a failed run. Not met: its run on `d6a94d58` passed.

## Evidence

| Check | Result |
|---|---|
| `git -C connectome log -1 origin/main` | `d6a94d58`, the merge of pull request 163 |
| Connectome CI on `main` at `d6a94d58` | passed |
| Gate durations read from `gh run list`, 2026-12-10 and 2026-12-11 | engine code pull requests 16, 18, 18 and 17 minutes; engine documentation 2; Connectome 13 and 18 |

## Not done

- The pins are still moved by hand. A pull request opened by a workflow's own token does not start the gate, so moving them automatically needs a token only the owner can create.
- Connectome still pins the engine at `0e4a9b52a`; it moves when Connectome next needs an engine change, which is the Access screen after engine pull request 603.
- No check was removed or lightened.

## Roadmap and POA&M

No status change.
