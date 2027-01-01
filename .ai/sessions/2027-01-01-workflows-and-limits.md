# 2027-01-01: the framework gives workflows a nested place under .ai, and limits on agent spend a place as data

## Asked

- A saved agent workflow is reviewed, built properly and organised under `.ai/` in nested folders aligned with the rest of it.
- What AI agents spend is limited by a tool of this repository's own, designed from researched current practice and built so that it can evolve.

Both are in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), section of 2027-01-01.

## Change brief

| | |
|---|---|
| Outcome | rules only: [the framework](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary), sections 1.1, 1.7 and 3. No code and no script |
| Before | a client-tool script lived in the client's own folder; nothing placed a limit on what agents spend |
| After | a workflow is a folder under `.ai/workflows/`, a client's folder holds stubs, a workflow's stubs are generated; `.ai/limits.toml` holds the limits; `.ai/runs/`, not tracked, holds what runs have found |
| Failure oracle | a rule that stands weakened; a name given as the owner's that is this record's |
| Stop conditions | a check failing |

## What changed

| Where | What |
|---|---|
| `docs/architecture/code-structure-and-conventions.md` | 1.1: the client's folder; 1.7: `workflows/`, `limits.toml` and `runs/`, and three paragraphs in place of one; section 3: three rows in place of one |
| `docs/roadmap/engine-identity-owner-direction-20261130.md` | the section of 2027-01-01 |
| `.gitignore` | `.ai/runs/`, whose files carry the request a run was given |

The warden audited the draft: it found the nesting aligned with the boundary folders, and corrected eight points of wording and the place of the check. All are applied. `limits.toml` and its row were added after that audit.

## Checks

| Command | Result |
|---|---|
| `python scripts/ci/check_documentation.py`, `scripts/knowledge/render_navigation.py --check` | OK |
| `node --test` in `.ai/vscode/` | 42 pass |

## Not done

- The move of the one workflow, its stubs and the check; and the program that holds the limits: the next pull request.
