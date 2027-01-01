# 2026-12-31: the framework gives a client-tool script a place

## Asked

- A research run is saved in the repository in one configurable form (requirement of 2026-12-29; recorded with the script, in the pull request that adds it).

## Change brief

| | |
|---|---|
| Outcome | rules only: [the framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary) gains one paragraph, and section 3 one row. No code, no script |
| Before | the framework placed a specialist's file and its stub for one AI client, and nothing else a client runs |
| After | a client-tool script lives in that client's own folder, holds no rule of the repository, and has a test that runs without the client |
| Why its own pull request | a file with no place in the framework means the framework is extended first; the warden refused the first such script for that reason |
| Failure oracle | an existing rule changed or weakened |
| Stop conditions | a check failing |

## What changed

| Where | What |
|---|---|
| `docs/architecture/code-structure-and-conventions.md` | section 1.7: one paragraph that places a client-tool script; section 3: one row saying what of it a machine enforces |

## Checks

| Command | Result |
|---|---|
| links of the two changed files resolved by hand against `main` | all exist |
| `.ai/vscode/model.js` `parseSession` on this record | an `Asked` section, and one file named |

The first push of this branch failed its gate: this record named no file in a table, which the editor extension's test requires of every session record (`.ai/vscode/model.test.js`). The record was wrong, not the test; this section is the repair. The commit was built without switching the checkout, which two research runs were reading, so the extension's tests were not run on the tree before the first push. They were run against this record before the second.

## Not done

- The first client-tool script and its test: the next pull request.
