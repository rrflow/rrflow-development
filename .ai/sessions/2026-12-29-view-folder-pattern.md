# 2026-12-29: the framework states the interface's view-folder pattern

## Asked

- The interface is generated from folder and file conventions; a view's rendering code is colocated in its own `ui` folder and built from one primitive per kind; views are layered; navigation always shows one way back and then the avenues of the boundary.

In [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), last section of 2026-12-29, items 1 to 4 and 21 to 23.

## Change brief

| | |
|---|---|
| Outcome | rules only: step 1 of [the plan](../plans/engine-console-and-generated-interface.md). No roadmap status changes |
| Before | the framework stated the interface's feature shape three ways and had file-based routes written by hand |
| After | [section 1.5](../../docs/architecture/code-structure-and-conventions.md) states one shape (`view.json`, `ui/`, `model/`, `api/`), the entry contract and rules C11 to C15; 1.7 states the navigation rule; section 3 lists each new rule as not enforced, with the condition that binds its turn-on |
| Also changed | 1.3: a request trace is product code, not development tooling. This changes a rule for engine crates |
| Corrected | four stale facts in sections 3 and 4 (a folder and a file that no longer exist, two counts), and the sentence on the order of work |
| Failure oracle | an existing rule weakened; folder depth above four |
| Stop conditions | a check failing; the warden finding a weakened rule |

Written by the interface specialist agent; audited by the warden agent, which refused the first version and whose fixes were applied. Connectome's `structure.json` and `STRUCTURE.md` carry the same pattern in that repository's own pull request.

## Checks

| Command | Result |
|---|---|
| `python scripts/ci/check_documentation.py` | OK |

## Not done

- Nothing is enforced or moved. The generator, the checker rules and the first view in the pattern are the plan's step 3.
- The warden has not re-audited the corrected version.
