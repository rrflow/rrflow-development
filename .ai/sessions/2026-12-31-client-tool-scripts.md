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

## Checks

| Command | Result |
|---|---|
| links of the two changed files resolved by hand against `main` | all exist |

The documentation check was not run on this tree before the push: the commit was built without switching the checkout, which two research runs were reading. The gate runs it.

## Not done

- The first client-tool script and its test: the next pull request.
