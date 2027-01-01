# 2027-01-01: research runs with a ceiling and a trace, and a landing that waits for no CI

## Asked

- A research run is configurable, bounded in time and in spend before it starts, and leaves its measurements.
- CI stays out of the way until a true release.
- Work follows the existing code and patterns, is planned, passes the checklist, and is then implemented; several agents see every branch into `main` and absorbed.
- The engine is seen running on the owner's machine as an internal build, at least as good there as the reference database and alike in its processes and plumbing.

This record is the first two. All four are in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), sections of 2027-01-01.

## Change brief

| | |
|---|---|
| Outcome | tooling and records for AI-assisted work; no product code, no roadmap status |
| Before | six research runs worked 12 to 95 minutes and took 562 dollars at list price together; nothing said so before or while they ran; a change landed when a queue on GitHub had run every check |
| After | a run shares a ceiling in minutes and dollars among its agents before the first one starts, each agent is held to its share, and its trace is one row of a tracked file; a change is checked and landed by one command on the developer's machine |
| Failure oracle | a run that passes its ceiling; a landing that pushes what was not checked, or that is called landed while GitHub does not show it in `main` |
| Research | [limits on what agents spend](../../docs/research/agent-spend-limits-architecture-research.md), its measurements rewritten from the kept traces |
| Stop conditions | a check failing |

## What changed

| Where | What |
|---|---|
| `.ai/workflows/research/` | `minutes`, `spend` and `limits` are arguments with a default in each variant; every agent is told its share and held to it; [what seven runs took](../workflows/research/README.md#measured) |
| `.claude/agents/researcher.md` | an agent type that reads and searches and has no shell, for most of the waiting was in shell searches |
| `.ai/limits.toml`, `scripts/dev/agents/limits.py`, `spend.py` | limits in dollars at list price, by model and by kind of token; an agent near its share is told to hand in, and past it is stopped |
| `scripts/dev/agents/trace.py`, `workflows.py trace --keep` | the measurements of one run: each stage's minutes, agents, steps, tokens and dollars, and what it brought back. [Kept for seven runs](../../docs/evidence/agent-runs.jsonl) |
| `scripts/dev/land.py` | `check` runs the lanes that CI would pick, from CI's own file, side by side; `land` checks, pushes, opens, merges the commit that was checked and confirms it with GitHub. What cannot run here is named |
| `docs/operations/ci.md`, `AGENTS.md`, `CONTRIBUTING.md`, the session standard and the pull request form | the rule: checks pass on the developer's machine before a merge; CI starts nothing by itself until the owner declares a release |

On GitHub, by the owner's direction: the rule that a merge needs a CI check was taken out of the `main` rulesets of both repositories, and `ci.yml`, `connectome-ci.yml` and the two alarms were switched off. Deleting `main`, force pushes and direct pushes stay refused. `ci.md` says how to put the checks back.

## Shown

| What | How |
|---|---|
| A bounded run holds | `research-quick` held to 10 minutes and 6 dollars: 3.8 minutes, 3.76 dollars, 4 agents, one decision ranked, ten claims checked and confirmed. It ran on Opus alone and got its question already captured |
| What made the long runs long | ten researchers without a limit on steps took 14 to 20 dollars each, on either model; four held to about ten steps took 2.10 to 2.40. 41 minutes of one run were 458 shell searches |
| The landing command finds a fault | its first run passed 61 of 62 checks in 126 seconds; the one that failed had found a retired name in the command itself |

## Checks

`python scripts/dev/land.py check` on this branch: the lanes of documents, scripts, engine, SDK and repository invariants. Its result is in the pull request.

## Not done, and found

- `research` with three decisions and a route has not been run with its ceiling; only `research-quick` has.
- The SDK lane needs Java and Maven, which are not on this machine. It is named, not run.
- The limits hold where the hooks are installed: the owner's local client settings, which are not tracked.
- The landing command has landed nothing yet; this package is its first.
