# 2026-12-31: an intake specialist, and research as one saved run

## Asked

- What the owner says is captured as a senior platform engineer records a requirement, by a specialist, before anything else works from it; the raw words are not used as reference.
- A request with more than one way to be met is researched in one fixed shape that is changed by configuration.

Both are requirements of 2026-12-29, recorded in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), section of 2026-12-31.

## Change brief

| | |
|---|---|
| Outcome | tooling and records for how work is taken in and researched. No product code; no roadmap status changes |
| Before | four specialists, none of which captures a request; a research run existed only as a script inside one session |
| After | a fifth specialist, [intake](../agents/intake.md), with its stub; the rule that everything else works from its capture, in [agent sessions](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered); one saved run, `.claude/workflows/capture-research-collapse.js`, with tests |
| Failure oracle | a stage other than the capture being handed the raw request; a rule of the repository restated in the script; a researcher that returns nothing going unreported |
| Research | none |
| Trace and debug | the run's log names a decision that was not researched and a researcher that returned nothing |
| Stop conditions | a check failing; the warden finding a rule restated |

## What changed

| Where | What |
|---|---|
| `.ai/agents/intake.md`, `.claude/agents/intake.md` | the specialist: what it owns, what it reads first, its baseline; and its stub |
| `docs/operations/agent-sessions.md` | one rule added: a request is captured before anything else works from it |
| `.claude/workflows/capture-research-collapse.js` | the run: the capture names decisions and avenues; three independent researchers for each decision; a collapse into ranked options; a verifier for the claims the ranking rests on; one route across the decisions; a critic for what is missing. It holds no rule of the repository: the capture runs as the intake specialist, and what binds a run comes in as arguments |
| `scripts/dev/workflow_scripts.test.mjs`, `.github/workflows/ci-reusable.yml` | the run's tests, with stand-ins for the client's functions, and the gate step that runs them |
| `.ai/README.md`, `.ai/vscode/README.md`, `.ai/plans/agents-md-draft.md` | the list of specialists now names five |

The warden audited the first version and refused the script: the framework gave a client-tool script no place, and the script restated four rules owned elsewhere. The framework sentence landed first in its own pull request; the script now takes those rules as arguments.

## Checks

| Command | Result |
|---|---|
| `node --test scripts/dev/workflow_scripts.test.mjs` | 6 pass |
| `node --test` in `.ai/vscode/` | 42 pass |
| `python scripts/ci/check_documentation.py`, `check_architecture.py`, `check_code_shape.py`, `check_workflow.py` | OK |
| `python scripts/ci/test_select_ci_lanes.py` | OK |

The run itself was used twice on 2026-12-31, on two requests of that day; their results are recorded with the research they produced, not here.

## Not done, and found

- A change under `.claude/` that is not a Markdown file is a path the gate's lane selection does not know, so every light lane runs for it. Left as it is: changing the selection is gate work.
- `.ai/vscode/strays.js` lists a client's stub files as strays. Not changed.
- The installed copy of the editor extension does not follow the repository; nothing in its code changed here.
- Not read: `.ai/vscode/extension.js` beyond its tests' results.
