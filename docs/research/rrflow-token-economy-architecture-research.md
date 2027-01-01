# Frontier-model tokens only where nothing else can do the work: architecture research

**Status:** active research; it ranks ways to build and decides nothing
**Coordinate:** `rrflow://rrflow-instance/data/research/token-economy`
**Owner:** research on one question, 2027-01-01; a decision is the owner's and is held by a decision record
**Method:** researched independently from 3 sides (fit, primary-sources, trend), collapsed into one ranking, and the claims it rests on checked at their sources by another session ([the workflow](../../.ai/workflows/research/README.md))

## Question

Of the frontier-model tokens spent on this repository today, which pay for work that a program, the engine or a small local model could do; in what order is that work moved; and how are tokens, gaps and savings measured so that the division can be tuned? Already decided: no session polls, a saving counts only at matched quality with upkeep included, and everything works without a small model.

## In brief

Most of the cost is carrying long conversations, not thinking. After an hour's pause, the AI client's stored copy of the conversation (its cache) expires and all of it is paid for again: 18% of main-session cost since September, 35% since 19 December. So first, sessions should close or compact (shrink to a summary) when a package lands, before a pause.

Second, one program should do the landing steps. Landing, checks and waiting were about a third of main-session cost over the last 15 packages; how much is avoidable is unmeasured.

The limiter the owner ordered goes ahead alongside; its third place reflects only savings proven so far. It should state expected cost before agents start, reuse finished results and stop a run that overshoots. We read it as limiting spend, not the number of agents; the owner should confirm.

Engine-supplied context needs a paired test first. Small models come last: no quality evidence exists here.

Record one count per landed package before changing anything. Cost shares use list prices, not the owner's bill.

## What the check changed

8 confirmed, 2 refuted; the ranking holds.

The order holds, but three statements under it must change.

1. Rank 1: 'the fix is a client setting and a habit' is incomplete. The client's own idle compaction is on by default and is meant to prevent exactly this waste. It fired about 55 times here, but only twice since 2026-12-19, against 26 to 27 cold rebuilds. The first step is to find out why it stopped firing (the documentation requires the computer to stay awake for about an hour; I did not establish the cause). Then lower autoCompactWindow from 1,000,000 and keep the habit of closing or compacting before a pause. If idle compaction cannot be made reliable, rank 1 depends on habit alone and its expected saving falls. Use about 33% to 34% since 2026-12-19, not 35%, and call it a ceiling.

2. Rank 3: the corrected main-session figure ($224, not $293) makes agents about 2.4 times the main sessions in that week, so the case for building admission beside rank 1 is stronger. It does not overtake rank 1, because it is one week of research runs and its avoidable share is not measured beyond one replay. Before the limiter is trusted, .ai/limits.toml needs its read weight checked: 0.1 is two to four times the list ratio for the models in use.

3. Every count must remove repeated message ids across files, not only within one. Otherwise resumed or forked sessions are counted twice: 31% too high for main sessions in the latest week.

Rank 2 keeps its place. My recount gives 85% of main-session calls since 2026-12-19 making exactly one tool call, and developer-designed skills have published savings. Its main published support is a correlation, not proof that turns can be removed.

Corrected statements:

- The average main-session call since 2026-12-19 re-read about 525,000 tokens. The full-window trigger is set to 1,000,000 (it fires near 967,000), but default idle compaction at 200,000 tokens also exists and has fired here. It seldom does now: only 2 times since 2026-12-19, against 26 to 27 cold rebuilds. The cause was not established.
- In the week from 2026-12-28, subagents cost about $532 at list price against about $224 for main sessions. This is one week, dominated by research runs: over the whole period main sessions cost about $3,793 and subagents about $1,596. The dearest run of a task typically uses about twice the tokens of the cheapest and is no more accurate than mid-cost runs, though the very cheapest runs are about 4 points less accurate.

## Options, ranked

The order and its reasons are as they were before the check; read them with the section above.

### 1. Keep each session's live conversation small, and never let a large one go cold

All three lenses added this avenue on their own, under three names (context-lifetime, bounded-context, bounded-conversation). It is the largest waste that was measured directly. After more than an hour idle, the client's cached copy of a conversation expires and the whole of it is written again. That took 18.1% of main-session cost since 2026-09-23 and 35% since 2026-12-19, at list price. Every call also re-reads the live conversation, now about 533,000 tokens on average. The fix is a client setting and a habit: close or compact at each landed package, and before a pause. It needs no model and no engine work. The repository already saves the prompts and session records a new session starts from. The main risk is that a summary drops an owner direction or causes rereading, so it needs the paired measurement below.

**Where it is heading.** Rising. The mean cached context per main-session call grew from 417,378 tokens in October 2026 to 494,514 in December, and was about 533,000 over 2026-12-19 to 2027-01-01. The share of main-session cost spent on rebuilding an expired cache was 18.1% over 2026-09-23 to 2027-01-01 and 35% over the last two weeks. Cache reads on the newest models cost 0.025 to 0.05 of the input price, against 0.1 before, while a one-hour cache write still costs 2 times (pricing page opened 2027-01-01). A rebuild is therefore the relatively larger waste. The client has added idle compaction and separate cache-lifetime settings.

**First step here.** Record the baseline first. scripts/dev/agents/claude_code_records.py (on branch tooling/workflows-under-ai-20270101, commit 3df5beae4, not on main when read) already counts each model call once, but only for workflow runs. Extend it to main sessions, split cache writes into five-minute and one-hour, record the idle gap before each call, and cut the totals at merge times. Put a small command beside it that prints counts only. Then add the session limits (live-context size, idle time) to .ai/limits.toml, the place the framework gives to what agents may spend. Have the existing Stop-hook program, scripts/dev/landing_watch.py stop, show the owner the context size when a package has landed. The compaction window is 1,000,000 for each model in the owner's own client settings, so lowering it is the owner's change.

**Proof.** The owner runs the command and sees, for each of the last 15 to 20 merged pull requests: calls, mean live context, the four kinds of token, and the number and cost of cold rebuilds. After two weeks with the new habit, the same command shows fewer cold rebuilds and a lower total for each package. Failed gates, rework commits and missed directions must be no higher.

### 2. One program for each fixed sequence of steps, starting with landing a package

Every lens put this first or second. A model step costs its whole context whatever it does, so removing steps saves more than shortening output. About 85% of recent main-session calls made exactly one tool call. Landing, bookkeeping, checks and waiting were about 32% of main-session cost over the last 15 landed packages, and up to 41% over all months. Both are ceilings: nobody has labelled how many of those steps needed judgement. It ranks below bounded context because of that, and because the easiest part, waiting, has already fallen.

**Where it is heading.** Rising as practice, with a shrinking remainder here. The client shipped a background watcher in place of sleep loops on 2026-04-10. GitHub reported 2.3% less credit use from batching background completions on 2026-09-02. A paper of 2026-10-10 found that turn count explains 84% of the variance in log trajectory cost, which is a correlation, on non-frontier models. In this repository waiting fell from $95 of $153 over 2026-12-21 to 12-23 to $5 of $107 on 2026-12-29, after the landing watch was first committed on 2026-12-28. That is a before-and-after look, not a controlled test.

**First step here.** Add one landing program in scripts/dev/ beside landing_watch.py. It runs the repository checks, commits, prints the destination address, pushes, opens the pull request, enables auto-merge and then waits. It must call alarm_gate.refusal itself: the push gate reads only the text of the shell command (PUSHING in scripts/dev/alarm_gate.py), so a push made inside a program would pass unseen. On failure it prints the failing command, its output and the path of the full log, never only a verdict. In the same change, stop the gate matching a push that appears only inside quotes or a heredoc, with cases in scripts/dev/test_alarm_gate.py.

**Proof.** The owner runs the one command on a real package and sees it land, or stop with the failing command and its output. The baseline report shows at least 5 fewer model steps between the last edit and the merge, with no more alarms opened than before.

### 3. State and admit the expected cost before agents start, and brake a run that passes it

This is the limiting tool the owner asked for. It is already recorded as a requirement (direction record, 2027-01-01, item 2), so its rank reflects the saving proven so far, not whether to build it. It can go ahead beside rank 1 because both need the same count. Agents are now the larger and faster-growing cost: $533 against $293 for main sessions in the week from 2026-12-28. One replay of 2027-01-01 spent about 8.5 million tokens. Published work finds that the dearest run of a task used about twice the tokens of the cheapest without being more accurate. Limit spend, duplicates and runaway passes, not how many agents run, since the owner said on 2026-12-21 that AI and parallel sessions are never restricted.

**Where it is heading.** Rising fastest. Workflow agents cost roughly $435 at list price on 2027-01-01 alone, against about $728 for all main sessions from 2026-12-19 to 2027-01-01. Alerts at a predicted budget avoided about 31% of execution cost in one study (arXiv 2604.22750, v4, 2026-12-10), though some of the runs it cut might have succeeded. The client's own large-run warning, at over 25 agents or 1.5 million projected tokens, is advisory and stops nothing (read 2027-01-01).

**First step here.** Write .ai/limits.toml and the program in scripts/dev/agents/ that reads it. Estimate a run from earlier runs with the same stages and model, using claude_code_records.runs(). Warn first, and refuse only past the operator's amount. Count cache reads too: the reader's Usage.spent leaves them out, and they were 37% to 49% of main-session list cost. Test whether the client's pre-tool hook fires for the tool that launches a workflow. Either way, the run's own script (.ai/workflows/research/workflow.js) must carry the budget, because the client launches the agents inside a run itself.

**Proof.** The owner starts a research run and sees the expected tokens and agents before anything is spent. A run with a deliberately low limit is refused with its figures. A run that passes its limit while going stops and says so. A run completed from finished results starts only the missing agents.

### 4. Keep finished results by the content they came from, and keep cached input apart from fresh input

The provider's prefix cache already serves about 98% of input here, so little is left to gain there. Two parts remain. Avoiding cold rebuilds is rank 1, and not redoing finished agent work is shared with rank 3. What is distinct is a result store keyed by everything that produced the result, plus honest accounting of cached tokens. Replaying plans is not supported for software work: the one study opened did not test it, and its caching by similarity gave many false hits.

**Where it is heading.** Established for prefixes: caching cut agent-session cost by 77.8% to 81.4% in tests (arXiv 2601.06007, 2026-01-31), and VS Code reported about a 94% hit rate on one provider on 2026-06-17. Read prices on the newest models are a quarter to a half of the older 0.1 rate, which lowers the value of further cutting reads. Plan replay is early: one line of work (arXiv 2506.14852, v2, 2026-01-26).

**First step here.** The research workflow already accepts a finished argument, which scripts/dev/agents/workflows.py complete writes. Extend what it stores with digests of the instructions, the model, the output schema and the files read, and refuse a stored result when any of them has changed. Separately, give EndpointTokenUsage (rrd/contract/src/endpoint_proposal.rs:434) cached-read and cache-write counts that stay unknown when the provider does not report them. Today it holds prompt, completion and total only.

**Proof.** The owner completes a stopped run twice. The second time, no finished agent starts. After one source file is changed, only the agents that depended on it run again, and the page says why.

### 5. The engine supplies what a call must know, in place of reading and never on top of it

This is the long-term home for the reading and searching that make up roughly 30% to 37% of main-session cost, and it is half built: the engine already assembles context for a submitted prompt. But published results are mixed and the stronger studies are unfavourable, because agents add the supplied context to their ordinary reading. Stale context also does harm. No session of this repository receives engine context yet, so there is no local evidence. Shortening AGENTS.md is worth doing for clarity but would save very little: all three lenses put its cost at about 1% to 2% of what is carried.

**Where it is heading.** Mixed. Loading context on demand is rising: VS Code cut median tokens per turn by 9% to 11% (2026-06-17), and Cursor cut total tokens by 46.9% in sessions that used a connected tool (2026-09-23). Always-loaded text is falling as a saver: generated context files raised cost by about 20% to 23% with no significant gain in success (v3, 2026-09-29). A code-graph server raised cost by up to 28.14% (v4, 2026-12-17). Here, the first two session packages were built on 2026-12-20 and were still unconnected on 2027-01-01.

**First step here.** On a clone, call rrflow host-event (rrflow/cli/src/installed/host_event.rs) from the prompt hook and run the paired tasks at 0, 4,096 and 9,000 bytes. Resolve two mismatches first. The engine allows 65,536 bytes, but the client shows at most 10,000 characters of a hook's text. The MCP tool rrflow_context defaults to 262,144 bytes (rrflow/mcp/src/main.rs:162), far above the 4,096-byte session default. Each supplied item must name its source revision and be withheld when that source has changed.

**Proof.** The owner sees, for the same tasks, files opened, total tokens, correct results and the engine's own upkeep time with and without engine context. A file edited after indexing is either withheld or shown as old.

### 6. A rule, then a small model, then the frontier model, only for separate short calls

Every lens ranked this last. The repository's own rule keeps a small model on only where it wins a test in four arms, and the record says no such evidence exists. Most cost here is carried conversation, which a small model beside the session does not remove. Switching model inside a session rewrites the cache, at about $3.70 a switch at this project's average context. Its useful scope is work outside the main conversation: labels, extraction and scores. A hosted small model at $0.10 per million input tokens is also a hard price for a local one to beat, so privacy or offline use would have to justify it.

**Where it is heading.** Split. Falling inside a session: the client's advisor tool, in which a cheaper main model consults a stronger one, turns off on 2027-01-05. Rising at task boundaries: GitHub chooses a model only at the first turn and after compaction (2026-06-17). One trained router matched the strong model at 53% lower cost, while the rule-based version cost about three times as much (v6, 2026-12-18).

**First step here.** Build no router yet. Label about 200 past cases locally, such as the category of a failed check or the kind of a step, and score a fixed rule on them. Only then compare a small local model, a cheap hosted model and the frontier model under the four arms of docs/roadmap/kernel-contract.md:365.

**Proof.** The owner sees one table with accuracy, abstentions and total cost, repairs included, for the rule and each model. The small model stays off unless it beats the rule.

## Settled already in this repository

- A saving counts only at matched quality, permissions and freshness against a declared baseline, with ingestion and upkeep included. Unknown usage is unknown, and a cache hit is not a saving by itself (docs/objectives/rrflow-1.0-alpha.md; docs/architecture/engine-data-flow.md; docs/roadmap/rrflow-1.0/gate-j.md).
- The saving formula and its three arms are fixed: baseline, local evidence plus frontier model, and a local-model-assisted arm. G-06 is open (docs/roadmap/rrflow-1.0/gate-g.md).
- How the experiment is run is recorded: paired tasks at a frozen snapshot, an independent oracle, a pilot first, failures and unknowns kept in the count (docs/research/rrflow-adaptive-planning-measurement-architecture-research.md).
- A small model stays on by default only at effort levels where it wins across four arms, and the record says no such evidence exists today (docs/roadmap/kernel-contract.md:365).
- No session polls. The landing watch exists, though it is itself a 60-second poll of the hosting service (INTERVAL_SECONDS in scripts/dev/landing_watch.py), so it must be named as a remaining periodic look.
- A hook is one call to one owner with no rule of its own (ADR-0004).
- A turn is one step of the AI, one exchange with the owner, or one agent's pass (docs/roadmap/engine-identity-owner-direction-20261130.md).
- As of 2027-01-01 the owner's direction requires that no agent starts before its projected cost is admitted against a limit, that a run over its limit is braked, that finished work is not run again, and that the limits are data in .ai/limits.toml. This is in the same direction record and the framework's section 1.7, on branch framework/workflows-under-ai-20270101; neither was on main when read.
- No budget in the engine counts tokens (rrd/contract/src/reasoning_budget.rs), and its usage record cannot tell cached from fresh input (rrd/contract/src/endpoint_proposal.rs:434).
- Correction to the brief: session packages X1 and X2 are built and the engine assembles context for a submitted prompt, but this repository's hooks still call programs in scripts/dev.

## Where the researchers agree

- The size and lifetime of the live conversation is a large cost that none of the four listed avenues named. Each lens added it independently and ranked it first or second.
- Carried context dominates. Writing and re-reading it was 84% of main-session list cost since 2026-12-19 (fit) and 83% since 2026-09-23 (primary-sources). Fresh input is close to zero.
- Programs in place of model steps rank first or second in every lens, because a step costs its whole context whatever it does.
- Prefix caching already works here: about 98% of input is read from the cache.
- Shortening AGENTS.md is right for clarity but would save very little. The three estimates of its weight are about 1%, 1.3% and 1.6%, on slightly different bases.
- Engine-supplied context pays only if it replaces reading and is small and current. Nobody has shown that in this repository.
- The small-model cascade is last. No quality evidence exists here, switching model inside a session loses the cache, and elaborate routers often fail to beat simple baselines.
- Gaps whose remedy follows from held data or a fixed rule, largest measured first: cold cache rebuilds after an idle hour (bounded-context); landing, bookkeeping and check steps (program-first); waiting and asking for state (program-first, already falling); the start-up text each agent carries (client settings); finished agent work run again (spend-admission and reuse); false refusals by the push gate (program-first). Files read by several agents are also a gap, but the saveable part is unknown because independent reading is partly intended.
- Metering needs no new collector. The client's transcripts carry the four kinds of token for each call, and its documented telemetry exports the same four. The first tagged release of the generative-AI telemetry conventions, v0.1.0 of 2026-11-21, can be mapped at the edge. It counts cached tokens inside input while this client does not, so an adapter must normalise that once.
- The three lenses counted the same transcripts on one machine with separate scripts. Their agreement on these counts confirms the counting, not that the pattern holds elsewhere.

## Where they differ

- Share of cost from cold rebuilds: 35% (fit, since 2026-12-19), 18.1% (primary-sources, since 2026-09-23), 4.3% (trend, all months). The first two use the published prices and differ mainly by period. Trend assumed 1.25 for every cache write and 0.1 for every read, and says itself that this understates one-hour writes, which cost 2 times. The priced counts are stronger. Use 18% as the long-run figure and 35% as the recent one.
- Which comes first: trend puts program-first ahead, the other two put bounded context ahead. Trend's main evidence, turn count explaining 84% of cost variance, is a correlation from non-frontier models on short tasks. The cold-rebuild figure is a direct, priced count in this repository, and the question is fit, so bounded context leads. The two are complementary: cost is calls times live context.
- How much waiting remains: 14.0% of the last 15 packages (fit) against 4% of the last 15 landing windows (primary-sources). The 4% is $22 of $537, and that total includes $337 of subagent cost. Against main-session cost alone it is about 11% (synthesis arithmetic), close to fit's figure, over slightly different windows.
- Trimming command output: primary-sources expects the next savings from summarising build, search and git output. Trend found measured counter-evidence: compression that removed 38.4% of tool-output tokens raised billed cost by 6.8%, and GitHub dropped general shell-output compression for the same reason. Measured total cost beats tokens removed. Remove steps first, and trim only build and test noise, with the full log kept on disk.
- Reading files again: fit found no exact repeat within one context, trend found 53 of 6,588, and primary-sources found 215 of 1,194 reads reopening a file since the last compaction. These are different definitions. Together they show that repeated reading within a session is not the main waste. Across agents it is larger: 16.96 million characters read against 4.36 million if each file had been read once.
- The default size of engine context: the brief and fit say 4,096 bytes, primary-sources says 262,144. Both are right, for two operations. The first is the session context in rrd/contract/src/host_event.rs:19, the second the MCP tool in rrflow/mcp/src/main.rs:162. Both were opened for this synthesis.
- Instruction files: one study found cost up by about 20% to 23% for generated files with no significant gain in success. Another found run time down 28.64% and total tokens up 1.29%. The first is stronger: 438 tasks with success measured, against 124 pull requests where correctness was not formally evaluated.
- How a session is best woken: trend presents the client's Monitor tool as the replacement for sleep loops. Primary-sources read its limits, 5 minutes by default and 30 at most, after which the model is told and may restart it. For waits of an hour, a background program whose exit wakes the session fits the decided rule better.
- Spend admission: fit ranks it third and primary-sources fourth, while trend does not name it. It sits above reuse because agent cost already exceeds main-session cost in the latest week, while prefix reuse is largely won. The owner has also ordered it.
- Limiting spend and never restricting AI are two owner statements, of 2027-01-01 and 2026-12-21. Reading the limit as one on cost, duplicates and runaway passes joins them, but the owner has not confirmed that reading.

## To be measured here

| What | How | What it settles |
|---|---|---|
| The baseline, recorded before any change: for each step, exchange, agent pass and merged pull request, the four kinds of token, calls, mean live context, and main session apart from agents | Extend scripts/dev/agents/claude_code_records.py to main sessions and cut at merge times over the last 15 to 20 packages. Count once per message id, store counts only, and store the price table's date with them. Cross-check one session against the client's token telemetry. The lenses' totals ($118 main session only; $537 with agents) used different windows and cuts, so neither is the baseline yet. | The true order of the gaps, and whether calls times live context explains the cost of a package |
| Whether bounded sessions keep quality | Alternate comparable packages between today's 1,000,000 window and a window of 200,000 to 300,000 with compaction at each landed package. Count tokens, rereading in the first 20 steps after a restart, rework commits, failed gates, and directions missed against the saved prompts. | Rank 1. If rereading costs more than about 400,000 written tokens per restart, or rework rises, it drops below program-first. |
| The share of landing, git, check and waiting steps that followed a fixed rule | Label a random sample of about 200 such calls locally as fixed rule or judgement, and apply the shares to the 32% to 41% ceiling. | What program-first can really save. Under a quarter means it no longer clearly leads the remaining avenues. |
| What one landing program saves | Count model steps and time from the last edit to the merge, and alarms opened, over several packages before and after. | Whether it beats reuse. Fewer than about 5 steps saved per package would put it behind. |
| How good a cost projection is | Predict each past workflow run from earlier runs with the same stages and model, and compare with what it spent, cache reads included. | Where the warning and the refusal should sit, and how often a limit would have stopped good work |
| Agent start-up cost without unused connectors and skills | Start the same agent task five times with all connectors and five times with only the project's own, and compare the first call. The median today is 67,464 tokens. | Whether this settings change comes first for runs with many agents. A fall under about 10,000 tokens is not worth a separate step. |
| Engine context as a replacement for reading, with upkeep counted | Paired tasks on a frozen clone at 0, 4,096 and 9,000 bytes, plus one arm with a deliberately stale item. Count files opened, total tokens, correct results, silent use of old content, and the engine's processor and writer-slot time. | Whether engine context moves up, and whether it may be on by default. Any silent use of old content keeps it off. |
| Small model against a plain rule | Score a rule, a small local model, a cheap hosted model and the frontier model on about 200 labelled past cases, repairs included, then run the four arms on record. | Whether the cascade leaves last place |

## The claims it rests on

| Claim | Source | Check |
|---|---|---|
| In this project's main sessions, rebuilding a cache of over 100,000 tokens after more than an hour idle happened 109 times from 2026-09-23 to 2027-01-01, wrote 52.5 million tokens and took about $699 of $3,861 (18.1%) at list price. Since 2026-12-19 it was 29 times, 16.0 million of 21.8 million written tokens and about $254 of $728 (35%). | a record on the development machine, counted once per message id by the primary-sources lens (a record on the development machine) and separately by the fit lens | confirmed |
| Cache reads cost 0.025 to 0.05 of the input price on the newest large models and 0.1 on others. Cache writes cost 1.25 times for five minutes and 2 times for one hour. | https://platform.claude.com/docs/en/about-claude/pricing (undated, opened 2027-01-01) | confirmed |
| On a subscription within plan usage, the client gives the main conversation a one-hour cache and subagents and workflows five minutes. Compacting after the cache has expired reprocesses the whole history uncached. | https://code.claude.com/docs/en/prompt-caching (undated, opened 2027-01-01) | confirmed |
| The average main-session call since 2026-12-19 re-read about 533,000 tokens (1,341.6 million over 2,519 calls), and the client is set to compact only at 1,000,000. | Same transcripts, fit lens; autoCompactWindow in a record on the development machine | refuted |
| Across 600 public coding-agent trajectories, turn count explains 84% of the variance in log trajectory cost and mean observation size 4%. The authors do not call this causal. | https://arxiv.org/abs/2610.15093 (2026-10-10) | confirmed |
| The most aggressive output compression cut delivered tool-output tokens by 38.4% and raised billed cost by 6.8%. | https://arxiv.org/abs/2607.12161 (2026-07-13, revised 2026-08-12) | confirmed |
| When a workflow is relaunched, the first agent whose prompt differs runs again and so does every agent after it, even those already completed. | https://code.claude.com/docs/en/workflows, 'Which agents run again' (undated, opened 2027-01-01); .ai/workflows/research/README.md on branch tooling/workflows-under-ai-20270101 records the same, at a cost of about 8.5 million tokens | confirmed |
| In the week from 2026-12-28, subagents cost $533 at list price against $293 for main sessions. Separately, the dearest run of a task used about twice the tokens of the cheapest without being more accurate. | Same transcripts, primary-sources lens; https://arxiv.org/abs/2604.22750 (v4, 2026-12-10) | refuted |
| Supplied context can raise cost: generated repository context files raised it by about 20% and 23% with no significant change in success, and a code-graph server raised it by up to 28.14%. | https://arxiv.org/html/2602.11988 (v3, 2026-09-29); https://arxiv.org/pdf/2609.30725 (v4, 2026-12-17, section 4.2) | confirmed |
| On 100 held-out coding issues a trained router resolved 75 at $25.66, always using the strong model resolved 74 at $54.73, and a rule-based router resolved 73 at $172.56. This repository requires a win in four arms before a small model stays on, and records that no such evidence exists. | https://arxiv.org/html/2605.18859 (v6, 2026-12-18); docs/roadmap/kernel-contract.md:365 | confirmed |

## Not verified

- Dollar figures are list-price weights, not the owner's bill. How a subscription weighs cache reads and writes against its limits was not found, nor was any client input stating the allowance that is left.
- Roughly 70% of cold-rebuild cost is avoidable: an estimate from 5 compactions, before counting what a summary loses.
- Why the client's documented idle compaction did not prevent the cold rebuilds.
- How much of the 32% to 41% in landing, git, check and waiting steps followed a fixed rule. Steps were classed by command text.
- That 5 of 11 push-gate refusals were false: this came from a text heuristic.
- That a pre-tool hook fires for the tool that launches a workflow. It was inferred from documentation, not tested.
- About 62% of the median 534,000-token context could not be attributed to recorded text.
- How much of the recorded connector, tool and skill listings reaches the model, and so what switching them off would save.
- Whether any saving from engine context remains after upkeep. Only partial timings exist: 650 to 740 ms per prompt, and 1.5 to 9.4 s to record an event while indexing.
- The harm stale context does here. The one study opened (arXiv 2612.33355, 2026-12-20) found influence on the model, but its primary outcome was not significant (p = 0.25).
- What small local models can do on this project's decisions, and what they cost to run on the owner's AArch64 hosts.
- No lens could assign failed checks and rework to individual packages, so that part of the transcript question is open.
- Most web pages were read through a summarising fetcher and several long ones only in part, so quoted figures need rereading at the source.
- Seen only in search results: the client provider's cache-lifetime cut of spring 2026, and the telemetry of other AI clients.
- The mistaken replay's 8.5 million tokens is the figure in this repository's records. No lens recounted it.
- Not checked by the verifier: Why idle compaction rarely fired after early December: machine asleep, client version, feature flags and terminal conditions were not tested
- Not checked by the verifier: The 8.5 million token replay was read in two repository records, not recounted from the transcripts
- Not checked by the verifier: Ranking statements outside K1 to K10: landing and bookkeeping at 32% to 41%, reading and searching at 30% to 37%, AGENTS.md at 1% to 2%, the 98% cache-hit share, the $3.70 model-switch cost, and the plan-replay study
- Not checked by the verifier: How much of the cold-rebuild cost a summary or a fresh session would really save after rereading and lost direction; no paired measurement exists
- Not checked by the verifier: Whether the plan's usage limits weigh cache reads as the price list does; all dollar figures are list price, not what the subscription charges
- Not checked by the verifier: Transcripts of other projects or other machines
- Not checked by the verifier: arXiv 2610.15093 and 2607.12161 beyond their abstracts; the last part of 2602.11988 and the second half of 2604.22750
- Not checked by the verifier: The documentation pages carry no date, so their age could not be confirmed; no dated source cited is older than eighteen months
