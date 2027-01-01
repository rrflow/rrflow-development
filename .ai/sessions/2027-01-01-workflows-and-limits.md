# 2027-01-01: agent workflows nested under .ai, and what agents spend limited before it is spent

## Asked

- The agents of three research runs that had failed are repaired.
- A saved agent workflow is reviewed, built properly and organised under `.ai/` in nested folders aligned with the rest of it.
- What AI agents spend is limited by a tool of this repository's own, designed from researched current practice and built so that it can evolve.

The last two are in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), section of 2027-01-01.

## Change brief

| | |
|---|---|
| Outcome | tooling and records for AI-assisted work; no product code, no roadmap status |
| Before | a run whose model reached its limit ended as completed with nothing collapsed; a workflow lived in the client's folder; nothing measured or limited what agents spend |
| After | a stage whose model returns nothing runs on another, and a run says what failed; a workflow is a folder under `.ai/workflows/` with generated stubs; every launch is admitted against limits before it starts, and an agent over a limit is braked |
| Failure oracle | the launch that went wrong on this day being admitted; finished work run again; a count that disagrees with an independent one |
| Research | two bounded researchers, one on limiting practice and one on what the client can enforce, and a third session that checked ten claims and corrected three: [the record](../../docs/research/agent-spend-limits-architecture-research.md) |
| Stop conditions | a check failing |

## What changed

| Where | What |
|---|---|
| `.ai/workflows/research/` | the script, its tests, its README with every argument, two variants. New: a fallback model, finished work taken as an argument, an effort for each stage, a number of steps for a researcher |
| `scripts/ci/client_stubs.py` | makes the client's stubs from the variants; its check names a copy that the client's save key left, as it had on this day |
| `scripts/dev/agents/workflows.py` | lists runs, shows what one has found before it ends, completes one that stopped, and writes one decision's research as a record |
| `.ai/limits.toml`, `scripts/dev/agents/limits.py` | the limits, and what holds to them: before a launch, before each step, in the status line |
| `scripts/dev/agents/spend.py`, `scripts/dev/agents/workflow_plan.mjs`, `scripts/dev/agents/claude_code_records.py` | what was spent and what a like agent is likely to spend; what a workflow would start; the client's records, read |
| `scripts/knowledge/render_navigation.py` | makes the session index in `.ai/README.md`, which was missing twelve records |
| `scripts/dev/prompt_log.py`, `scripts/dev/alarm_gate.py` | a line that repeats an owner prompt is refused at a push. The rule had no check and was broken four times on 2026-12-29 |
| `docs/operations/agent-sessions.md` | the rule: what agents spend |

## Shown

| What | How |
|---|---|
| The launch that went wrong is refused | the same call given to `limits.py launch`: refused in 1.1 seconds, "19 agents finished, for 38.1M weighted tokens" |
| A launch over a limit is refused in the client | sixty agents at once: refused by the hook before one started |
| The client's own figure is read | its status line gave 78 percent of the week used at 12:45, which no file or command gives |
| The brake works inside a workflow's agent | an agent told to repeat one command was refused at the fifth and returned what it had. The first try did not brake: the agent described the command anew each time; the call is now compared by what it does |
| The count is right | the week's Fable spend by the program and by a separate script: 135.8 million weighted tokens, both |
| A researcher costs less | three in four took under 0.88 million before, 0.61 million with an effort and a number of steps; the dearest 5.48 and 0.69 million; evidence items 40 and 37. Whether the quality held is for the check of claims to say |

## Checks

| Command | Result |
|---|---|
| `node --test .ai/workflows/research/workflow.test.js` | 17 pass |
| `python scripts/dev/agents/test_limits.py`, `test_workflows.py` | 21 and 11 pass |
| `python scripts/dev/test_prompt_log.py`, `test_alarm_gate.py` | 6 and 12 pass; run on a merge of 2026-12-29 that quoted a prompt, the check names its two lines |
| `python scripts/ci/test_client_stubs.py`, `scripts/knowledge/test_navigation.py` | 4 and 7 pass |
| `check_documentation.py`, `check_architecture.py`, `check_code_shape.py`, `check_workflow.py`, `client_stubs.py --check` | OK |

## Not done, and found

- The hooks are in the owner's local client settings, which are not tracked: another machine has to add them. The limits hold only where they run.
- Concurrency is not adapted to refusals, and a cycle of several different calls is not recognised, only one call repeated.
- What other machines spend on the same account is not seen, except in the percentage that the client reports.
- The client relays the message that started a run to every agent of it, so the capture is not the only stage that sees the request ([known about the client](../workflows/research/README.md#known-about-the-client-that-runs-it)).
- The stubs of the five specialists and of one command are still kept by hand.
