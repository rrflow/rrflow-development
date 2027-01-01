# Limits on what AI agents spend: architecture research

**Status:** active research; what is built from it is named below
**Coordinate:** `rrflow://rrflow-instance/data/research/agent-spend-limits`
**Owner:** current practice for limiting what agents spend before it is spent; the limits in force are [`.ai/limits.toml`](../../.ai/limits.toml) and the rule is [what agents spend](../operations/agent-sessions.md#what-agents-spend)
**Method:** two bounded researchers on 2027-01-01, one on limiting practice and one on what the client can enforce; ten published claims checked at their sources by a third session, seven confirmed and three corrected

## Question

Many agents run at once from one AI client, under usage limits that are separate for each model family and shared by every project on the account. How is a launch refused before it spends, a run braked while it goes, and finished work never paid for twice, with limits and estimates that improve without the program being rewritten?

## In brief

Cost is limited, not the number of requests: admit on an estimate, count what is really spent, and settle the difference. An estimate from what like agents spent before is the cheap and honest start; a better predictor is adopted only when it beats that on past runs. Limits, prices and allowances are data. Runaway is detected from outside the agent. The client allows all of it on this machine, because its hooks also run inside the agents of a workflow.

## Findings

| # | Finding | Source | Check |
|---|---|---|---|
| 1 | Work of unknown cost is first charged as the cheapest, then debited with what it took, which may push the quota negative | [AWS Builders' Library](https://builder.aws.com/content/3Eupj3d2bo4fEvlzYbICMZNhQ3B/fairness-in-multi-tenant-systems), 2020-11-13 (older than eighteen months) | confirmed |
| 2 | A request is charged a computed cost before it runs, and the difference from the real cost is refunded | [Shopify Engineering](https://shopify.engineering/rate-limiting-graphql-apis-calculating-query-complexity), 2021-06-22 (older than eighteen months) | confirmed |
| 3 | Input plus the most output is deducted at the start and the unused part is returned. It is not a ceiling: output may count five or ten times, so a request can settle above its reservation | [Amazon Bedrock](https://docs.aws.amazon.com/bedrock/latest/userguide/quotas-token-burndown.html), undated, read 2027-01-01 | confirmed, with that correction |
| 4 | A reservation needs a bound of its own: requests that did not say how much they might produce had reserved the whole remaining budget | [LiteLLM 1.84.0](https://docs.litellm.ai/release_notes/v1.84.0/v1-84-0), 2026-05-14 | confirmed |
| 5 | On resume, the client runs the first agent whose prompt changed again, and every agent after it, even those that had finished | [Claude Code workflows](https://code.claude.com/docs/en/workflows), changed 2026-12-28 | confirmed, and seen here on 2027-01-01 |
| 6 | The same task costs very different amounts: over 500 tasks run four times each, the dearest run took a median 2.03 times the cheapest. An average of past runs predicted input tokens with a median error of 47 percent. Declining runs predicted to go over budget avoided 31 percent of tokens, on logged runs, with predictions made by a model; about 17 in 100 tasks were declined that would have fitted | [arXiv 2604.22750](https://arxiv.org/abs/2604.22750), version 4, 2026-12-10 | corrected: the 2.03 is over all runs, not only successful ones |
| 7 | Stopping early by what past runs showed cut cost by 32 percent on average and lost at most 0.2 percent in resolution, without the cost of preparing that data, which was larger than the saving in three of six set-ups | [arXiv 2601.05777](https://arxiv.org/abs/2601.05777), version 2, 2026-04-20 | confirmed, with that caveat |
| 8 | A stop rule applied to logged runs saved 28 to 64 percent of tokens on failed runs for 1.6 to 4.2 points of success. No agent stopped itself; the authors leave that to later work | [arXiv 2606.00198](https://arxiv.org/abs/2606.00198), 2026-05-29 | corrected: first reported as agents that stopped themselves |
| 9 | The same call with the same arguments, five times in a row, is treated as a loop; so are cycles of up to five calls | [Gemini CLI](https://raw.githubusercontent.com/google-gemini/gemini-cli/main/packages/core/src/services/loopDetectionService.ts), changed 2026-07-17 | confirmed |
| 10 | Two reports of runaway: agents nested more than 50 deep with 1.2 million tokens in about 30 minutes, and another instance with 4 million in under five minutes | [Claude Code issue 68619](https://github.com/anthropics/claude-code/issues/68619), 2026-06-15, a user's report | corrected: two instances, first reported as one |

What the client allows, from its documentation and from trying it on 2027-01-01:

- A hook before a tool call can refuse a workflow or an agent. It gets the session, the tool and its input ([hooks](https://code.claude.com/docs/en/hooks)).
- The documentation does not say whether hooks run inside the agents that a workflow starts. They do: a command that a local hook refuses was refused there.
- Nothing can stop a running workflow from outside except the session. An agent can be braked, because each of its calls can be refused.
- The status line is given the percentage of the week used and when it resets ([status line](https://code.claude.com/docs/en/statusline)). No file, flag or command was found that gives it otherwise, and nothing gives it for one model family.

## Measured here

In dollars at list price ([pricing](https://platform.claude.com/docs/en/about-claude/pricing), read 2027-01-01), from the client's records on the development machine. Prices are data in `.ai/limits.toml`.

| What | Value |
|---|---|
| A week's allowance of one model family, where its first refusal came on 2027-01-01 at 00:26 | 528 |
| One percent of the week, as the client reports it | about 21 |
| A researcher that read this repository with no limit on steps, ten of them | 14 to 20, in 53 to 88 steps |
| The same reading held to about ten steps, four of them | 2.10 to 2.40, for 28 to 40 pieces of evidence against 37 to 77. Whether the quality held was not measured |
| What an agent reads before its first step: one with every tool, one with five tools | 60,800 and 31,400 tokens |
| The longest single answer of a model, which nothing can cut short | 261 seconds |

Every run since is kept with its stages in [the record of agent runs](../evidence/agent-runs.jsonl); what they say about the research workflow is in [its guide](../../.ai/workflows/research/README.md#measured). Not recorded by the client, and so not counted: the calls that summarize a long conversation.

## What was built from it

| Rule | From | Where |
|---|---|---|
| Finished work is not run again: a resume is refused with its price, and a stopped run is completed from what it has | 5 | `scripts/dev/agents/limits.py`, `scripts/dev/agents/workflows.py` |
| What a launch would start is found without starting it, and estimated from the latest like agents | 1, 2, 6 | `scripts/dev/agents/workflow_plan.mjs`, `scripts/dev/agents/spend.py` |
| A launch has a bound of its own, and a part of the week is kept back | 4 | `.ai/limits.toml` |
| A run over what it was admitted for has its agents told to finish, then stopped | 7, 8 | `scripts/dev/agents/limits.py` |
| The same call repeated is a loop | 9 | the same |
| Limits and weights are data, stamped on each decision; the client's records are read by one adapter | research on gateways, not checked | `.ai/limits.toml`, `scripts/dev/agents/claude_code_records.py` |

## Not built

- Cycles of several calls, only one call repeated.
- The number of agents working at once, adapted to refusals: the client sets it.
- A predictor better than past spend. It is worth building when it beats that on the runs already recorded.
- Routing a stage to another model before its family is out. The research workflow falls back after a refusal.

## Not verified

- What gateways do today (Cloudflare, LiteLLM's budgets, Envoy's successor) was seen in search results only and nothing rests on it.
- Leaky bucket, generic cell rate and sliding windows were not compared: none of them prices work of unknown size.
- How the provider weighs each kind of token against its limits is not published. The list price is a stand-in.
