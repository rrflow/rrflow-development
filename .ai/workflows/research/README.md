# The research workflow

Researches a request that has more than one way to be met, and returns ranked options with their evidence. [Back to the workflows](../README.md).

## What it does

| Stage | Who | What comes out |
|---|---|---|
| Capture | the [intake specialist](../../agents/intake.md) | the requirement, and the decisions it opens, each with its avenues |
| Research | independent researchers for each decision, one lens each: this repository, primary sources, adoption and trend | each avenue's evidence with source and date, its risks, where it is heading; what was not checked |
| Collapse | one session for each decision | where the researchers agree and differ, and ranked options; the first shows its trend with dated figures |
| Verify | one session for each decision | each claim the ranking rests on, opened at its source: confirmed, refuted or not verifiable; whether the ranking still holds |
| Synthesize | one session, then a critic | one route across the decisions, and what is still missing |

A decision with one sensible way is not researched, and the log says so. A stage whose model returns nothing, at a usage limit for example, runs once on another model; the result lists every stage that was `substituted` and every one that `failed`.

## What a run may take

A run has a ceiling in minutes and in dollars at list price. Both are arguments, and a variant sets them. The script shares them out before anything starts: a stage gets its part of the minutes, since its agents work side by side, and each agent its part of the dollars, by what its stage took before and by what its model costs. [The limiter](../../../scripts/dev/agents/limits.py) holds each agent to its part: at three quarters of it the agent is told to hand in what it has, and says in its result what it did not get to. A model's answer cannot be cut short, so a stage can end one answer late.

```
python scripts/dev/agents/workflows.py plan research minutes=10 spend=12 max_decisions=1   # what it would start and may take
python scripts/dev/agents/workflows.py trace RUN --keep                                    # what it took and brought back, kept
python scripts/dev/agents/workflows.py trace                                               # every run that was kept, side by side
```

Less is taken by asking for less: fewer decisions, fewer lenses, a smaller ceiling. More is allowed the same way, up to what [the limits](../../limits.toml) allow one launch.

## Measured

Seven runs of 2026-12-31 and 2027-01-01, each kept as one row with every stage in [the record of agent runs](../../../docs/evidence/agent-runs.jsonl). Minutes are those in which at least one agent worked; dollars are at list price. The fourth started with the brakes that became today's limits, and the last is the first run of the workflow as it is now.

| Run | Ended | Minutes | Agents | Dollars | Evidence | Claims confirmed and refuted |
|---|---|---|---|---|---|---|
| `wf_0108ea02-d27` | at a usage limit | 59 | 46 | 221 | 813 | none checked |
| `wf_fcff1d73-fdf` | at a usage limit | 40 | 30 | 116 | 318 | none checked |
| `wf_943fd1e8-127` | stopped | 12 | 18 | 17 | 0 | none checked |
| `wf_986cd410-d77` | complete | 26 | 26 | 37 | 442 | 37 and 7 |
| `wf_18ba3d8c-aed` completed the first | complete | 80 | 14 | 74 | taken over | 49 and 11 |
| `wf_0bab7644-edc` completed the second | complete | 95 | 16 | 97 | 151 and what was taken over | 42 and 8 |
| `wf_65333a23-cbd` research-quick, held to 10 minutes and 6 dollars | complete | 4 | 4 | 4 | 42 | 10 and 0 |

What the defaults rest on:

- **The number of steps decides what a researcher costs, not its model.** The ten that read this repository with no limit on steps took 53 to 88 of them, 14 to 20 dollars and 21 to 35 minutes, on either model, for 37 to 77 pieces of evidence. Four given the same reading and about ten steps took 2.10 to 2.40 dollars and 4 to 7 minutes, for 28 to 40 pieces. The 28 that read outside sources took 8 to 16 steps and 1.40 to 2.90 dollars. Whether the long ones found better things was not measured; the number of pieces does not say it.
- **Most of the waiting was in searches through this repository from a shell.** In the fifth run the verifiers waited 41 minutes for 458 shell commands, and the critic 10 minutes for two. So the [researcher](../../../.claude/agents/researcher.md) has no shell: it reads and searches with the client's own tools, which have an index of what to leave out.
- **The stages after research cost as much as the research.** In the fifth run collapse, verification, route and critic took 74 dollars for six decisions. In the fourth, held to fewer steps, they took 15 for four. So every stage has a part of the ceiling, not only the researchers.
- **Nothing was known while the first six ran.** The ceilings were written after them. The seventh is their proof for `research-quick`: one decision, handed in already captured, was researched from this repository and from primary sources, ranked and checked in 3.8 minutes for 3.76 dollars, on Opus alone. Its researchers took five steps each, for they were told how many they had and read side by side. `research`, with three decisions and a route, has not been run as it is now.

## Variants

| Variant | For | How it differs |
|---|---|---|
| [research](variants/research.json) | a request with several open decisions | 25 minutes, 35 dollars: at most three decisions, three lenses, every stage |
| [research-quick](variants/research-quick.json) | one question | 15 minutes, 8 dollars: one decision, this repository and primary sources, no route |

A variant is a set of arguments in a file of its own, never a copy of the script. To add one, write the file, add its row here and its expected stages to [the tests](workflow.test.js), and run `python scripts/ci/client_stubs.py`.

## Arguments

Text alone is the request. An argument that is not in this table is refused before anything starts.

| Argument | What it is | When it is left out |
|---|---|---|
| `request` | the request in the requester's own words, or a question | refused |
| `context` | facts about the project that every stage needs | none |
| `date` | today; sources are judged as of it | not given |
| `decisions` | decisions already known: `[{id, title, question, avenues_hint, research_questions, repo_pointers}]` | the capture names them |
| `minutes` | the most minutes the run may take | 25 |
| `spend` | the most it may spend, in dollars at list price | 35 |
| `limits` | a stage's own limits, over its share: `{research: {steps, minutes, spend}}`, for `capture`, `research`, `collapse`, `verify`, `synthesis`, `critic` | its share |
| `lenses` | which researchers to use, by lens | all |
| `researchers` | other researchers: `[{model, lens, brief, effort}]` | one of the larger model reads this repository, two of the other read outside sources |
| `models` | the model for `capture`, `collapse`, `verify`, `synthesis` and `critic`; `fallback` lists the models a stage is run on when its own returns nothing | the larger one collapses and writes the route, the other captures, verifies and criticises; each falls back to the other |
| `effort` | how hard each stage works | `high` |
| `max_decisions` | the most decisions researched; the rest are named in the log | 3 |
| `max_avenues` | the most avenues for a decision | 4 |
| `verify` | `false` leaves out the check of claims | checked |
| `synthesize` | `false` leaves out the route and the critic | both run |
| `rules` | rules of this run, for every researcher and verifier: text or a list | the method's own |
| `synthesis_brief` | what this run's route must also state | nothing more |
| `finished` | what an earlier run already returned, so that it is not run again; `scripts/dev/agents/workflows.py complete` writes it | nothing |
| `note` | said to every stage first | nothing |
| `capture_agent_type` | the agent that captures; empty for a plain session pointed at `intake_record` | the intake specialist |
| `research_agent_type` | the agent that does everything after the capture; empty for a plain session | the `researcher`, which has only the tools that reading needs |
| `intake_record` | the specialist record that a plain capture session reads | [intake](../../agents/intake.md) |

## Known about the client that runs it

- **It shows every agent the message that started the run.** The script hands the requester's words to the capture stage alone, but the client relays them to all. When the message that starts a run is not the request, `note` says what the run is doing.
- **Its own resume replays calls in the order they were made.** When a stage in the middle failed, every finished researcher after it runs again. A stopped run is completed with `scripts/dev/agents/workflows.py complete`, which keeps everything that finished (found on 2027-01-01, at a cost of about 8.5 million tokens).
