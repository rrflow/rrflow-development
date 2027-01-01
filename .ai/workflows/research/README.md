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

## Variants

| Variant | For | How it differs |
|---|---|---|
| [research](variants/research.json) | a request with several open decisions | nothing: every stage, three lenses |
| [research-quick](variants/research-quick.json) | one question | at most two decisions, this repository and primary sources, no route |

A variant is a set of arguments in a file of its own, never a copy of the script. To add one, write the file, add its row here and its expected stages to [the tests](workflow.test.js), and run `python scripts/ci/client_stubs.py`.

## Arguments

Text alone is the request. An argument that is not in this table is refused before anything starts.

| Argument | What it is | When it is left out |
|---|---|---|
| `request` | the request in the requester's own words, or a question | refused |
| `context` | facts about the project that every stage needs | none |
| `date` | today; sources are judged as of it | not given |
| `decisions` | decisions already known: `[{id, title, question, avenues_hint, research_questions, repo_pointers}]` | the capture names them |
| `lenses` | which researchers to use, by lens | all |
| `researchers` | other researchers: `[{model, lens, brief, effort}]` | one reads this repository, two read outside sources |
| `models` | the model for `capture`, `collapse`, `verify`, `synthesis` and `critic`; `fallback` lists the models a stage is run on when its own returns nothing | one family captures and collapses, the other verifies; each falls back to the other |
| `effort` | how hard each stage works: `capture`, `research`, `collapse`, `verify`, `synthesis`, `critic` | `high`; the collapse and the route `xhigh` |
| `steps` | about how many tool calls a researcher or verifier may make; most of an agent's cost is its steps | 45; two full runs averaged 90 |
| `max_decisions` | the most decisions researched; the rest are named in the log | 6 |
| `max_avenues` | the most avenues for a decision | 4 |
| `verify` | `false` leaves out the check of claims | checked |
| `synthesize` | `false` leaves out the route and the critic | both run |
| `rules` | rules of this run, for every researcher and verifier: text or a list | the method's own |
| `synthesis_brief` | what this run's route must also state | nothing more |
| `finished` | what an earlier run already returned, so that it is not run again; `scripts/dev/agents/workflows.py complete` writes it | nothing |
| `note` | said to every stage first | nothing |
| `capture_agent_type` | the agent that captures; empty for a plain session pointed at `intake_record` | the intake specialist |
| `intake_record` | the specialist record that a plain capture session reads | [intake](../../agents/intake.md) |

## Known about the client that runs it

- **It shows every agent the message that started the run.** The script hands the requester's words to the capture stage alone, but the client relays them to all. When the message that starts a run is not the request, `note` says what the run is doing.
- **Its own resume replays calls in the order they were made.** When a stage in the middle failed, every finished researcher after it runs again. A stopped run is completed with `scripts/dev/agents/workflows.py complete`, which keeps everything that finished (found on 2027-01-01, at a cost of about 8.5 million tokens).
