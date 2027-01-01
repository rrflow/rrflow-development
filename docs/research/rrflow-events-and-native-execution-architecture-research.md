# Event-driven programs and native execution together: architecture research

**Status:** active research; it ranks ways to build and decides nothing
**Coordinate:** `rrflow://rrflow-instance/data/research/events-and-native-execution`
**Owner:** research on one question, 2027-01-01; a decision is the owner's and is held by a decision record
**Method:** researched independently from 3 sides (fit, primary-sources, trend), collapsed into one ranking, and the claims it rests on checked at their sources by another session ([the workflow](../../.ai/workflows/research/README.md))

## Question

Do measurements and adoption as of 2027-01-01 support joining event-driven deterministic programs with code compiled for the processor, and if so in which form and in which order here? Already decided: the engine loads no native code from outside, stored functions run in interpreters, a cache of compiled artifacts keyed by digest is allowed, and generated output has one owner. A reasoned no is a valid answer. The avenues can be stages of one another; say so where they are.

## In brief

Partly yes. Join event-driven programs with work prepared in advance; do not generate processor instructions while the engine runs.

1. Wake on change. Over HTTP, a waiting live query (one that reports changes) reruns, usually twice, every 25 milliseconds even when nothing changed. Make it wait for a commit, then redo only what that commit touched.
2. Beside it, replace repeated model work with reviewed programs. Published payback is 1.4 to 37 uses. Count tokens first; the code exists, but no command shows it.
3. Prepare standing definitions once and keep them, if measurement shows preparation is a large share.
4. Add processor-specific loops only where a profile shows a hot one. Here a loop made 16 times faster barely changed plain search.
5. Generating native code: no. PostgreSQL turned its own off by default in April 2026.

No published figure was found for how often a trigger must run before compiling it pays, so count runs here. The researchers did not study the rate limiter you asked for; step 2's counting can feed it.

## What the check changed

9 confirmed, 1 refuted; the ranking holds.

The order does not change. Four supporting statements should be corrected.

1. Option 2: drop 'a plain script is about as cheap, so an ordinary reviewed program is enough'. The paper shows that only for a script with an explicit rule for where language judgement is needed and the same specialised decision model. An unconstrained script failed 7 of 60 rephrased requests silently. Programs that interpret free wording therefore need a test on rephrased input as an entry condition. Purely mechanical programs do not depend on this finding.

2. Option 3: do not use Amazon Redshift (C7) as its proof. That system emits and compiles native glue code at query time. Option 3 rests only on the repository facts in C6 and has no measured benefit, which is consistent with its third place and its start condition. If native generation is ever reopened, C7 supports composition of pre-built operators as its first form under option 5.

3. Option 1, stage (a): narrow it. WebSocket subscriptions already skip the query when the cursor is at head; the HTTP live query lacks that check, so the equal-cursor shortcut is a small local fix. The in-process wake on commit is still missing everywhere I looked.

4. Option 1, evidence: the pg_ivm timings date from 2022 and also show the writer paying about 70% more per one-row update. Databricks sometimes chooses full recomputation and falls back to it on failure. Stage (b) should therefore measure the added commit cost and keep full recomputation as a tested fallback.

Corrected statements:

- Compiled workflows solved 180 of 180 runs over 60 held-out instances in six AppWorld families at a median cost 49 times lower than the agent, with break-even at 12 to 37 executions once routing and a 5% fallback are included. The Python script that cost about the same was not a plain one: it was a script with the same semantic-boundary rule and the same specialised decision model ('Jev-backed matched-rule'): mean $0.262 against $0.201 per 1,000 runs, median $0.165 against $0.167. The same script with an ordinary chat model cost $0.906 mean, 4.5 times more. The unconstrained script was cheapest at the median ($0.00), but failed 7 of 60 (Set A) and 3 of 60 (Set B) paraphrased requests, the Set A failures silently.

## Options, ranked

The order and its reasons are as they were before the check; read them with the section above.

### 1. Event-driven programs first: wake on a commit, then redo only what the commit touched

All three lenses rank it first, and the reason is the same from each side: the large gain is work not done. In this repository nothing waits for a change today. An HTTP live query loops with a 25 ms sleep and runs the query at the old cursor and again at the head, even when the two are equal. The project follower walks the whole tree on a timer. The link step joins every name again. (I reopened the first two in code while placing the first step: query.rs:258-290, live.rs:95-118, follow.rs:244.) Outside, one changed row costs about 15 ms when maintained incrementally against about 20.6 s for a full refresh. Stages inside this option: (a) idle counters and an in-process wake on commit, which needs no open gate; (b) H-03, live queries evaluated from what each commit affects; (c) links limited to the names an edit changed; (d) a file watcher, only after I-01. Until (d), the follower's timer stays as a named periodic look (about 2 s per look, release build, 2026-12-17). The recorded failure of this class is silent loss: ClickHouse's WINDOW VIEW received no inserts from 24.12 until it was removed in 26.9, so comparing the source again after a loss must be a tested path.

**Where it is heading.** Rising where it is built for the purpose, slow where it is bolted on. Up: Databricks' incremental engine validated on thousands of production pipelines (2026-03-29); pg_ivm 1.14 to 1.17 (2026-03-31 to 2026-10-18); SpacetimeDB v2.19.0 (2026-12-17), Materialize v26.56.0 (2026-12-24), Feldera v0.401.0 (2026-12-26). Slow: PostgreSQL's core patch has been unmerged since 2023-05-31. Down for side paths outside the main query planner: ClickHouse removed LIVE VIEW in 25.12 and WINDOW VIEW on 2026-09-21, and says it will rebuild the latter's function on streaming queries. Here: three packages in December 2026 (12-19, and two on 12-29) each found repeated work or a held lock as the cause.

**First step here.** Add three counters to MetricRegistry in rrd/engine/src/engine/metric.rs and to rrd/contract/src/metric.rs: follower looks, live-query evaluations, change-feed reads. Record one idle hour as the baseline. Then replace the 25 ms sleeps in rrd/engine/src/engine/changefeed.rs:93 and rrd/engine/src/engine/query.rs:286 with a wait on a wake that rrflow/kv/src/hot/transaction.rs raises after a physical commit succeeds, and compare the cursor with after_cursor before evaluating. The wake carries no data and the commit cursor stays the only order, so it is not a second event log. By my reading of syntax/ast.rs, valid time in rrflowQL is a literal or a parameter, so a result cannot change without a commit. H-03 in rrflow/ql/src/live.rs is the next package.

**Proof.** Start the installed engine on a clone of this repository, open one waiting live query, change nothing for an hour, and read metrics-read: live-query evaluations stay at zero and the follower's looks are the only remainder, named with their cost. Then make one commit that matters to the query and one that does not: the first is delivered once; after H-03 the second evaluates nothing. For an edit, run scripts/dev/real_project/app_run.mjs with --edit and compare with 941 s (debug build, 2026-12-25).

### 2. Beside it: replace repeated model work with reviewed programs, in the repository's own tooling first

It is the only avenue that removes frontier-model tokens directly, and it needs no engine gate to begin, so it runs beside option 1 and not after it. Published payback is 1.4 to 37 uses, counted differently in each paper. One paper found a plain script about as cheap to run as a special workflow format, so an ordinary reviewed program is enough. Two conditions come from the evidence. Programs or skills must be reviewed: skills that agents wrote for themselves scored below having none. They must also be retired on a deterministic test result and on disuse, not on a model's verdict. In the product, a proposed function enters inactive, as Gate I already says. A program written by a model is authored source once reviewed, so it needs its own owner, test and retirement rule; ADR-0011 on projections does not cover it. Next-stage condition: payback within the number of times the task recurs in a month, at equal checked result.

**Where it is heading.** Rising fast on young evidence: papers dated 2026-04-06, 2026-07-08, 2026-08-03, 2026-10-02 and 2026-11-26. One reports fully deterministic runs going from zero to about 45% in eight months of production, but uncontrolled and by the system's own authors. The evidence also became stricter in 2026: SkillsBench v4 (2026-06-14) and two papers on libraries that degrade without retirement (revised 2026-07-29 and 2026-08-07).

**First step here.** Add a `spent [RUN]` command to scripts/dev/workflows.py that prints fresh input, cache write, cache read, output and model calls for each stage and agent. The counting function already exists (spent_by in scripts/dev/claude_code_records.py), but only its test calls it today. Extend it to the session record, so that one step, one exchange and one agent pass are each counted. Save counts only, never text, as the baseline. Both files are uncommitted in the current working tree and must land first. Then take one recurring task, for example diagnosing a failed check, and count authoring, failed attempts and repairs as well as each use.

**Proof.** Run `python scripts/dev/workflows.py spent <run>`: one row per agent with the four counts, and unknown shown as unknown. Later, on at least 20 past cases with known answers, the same command shows tokens with the model and with the program, the cost of writing it, and the use at which it paid back.

### 3. Prepare a standing definition once, keep it by digest, and run it with code already compiled into the engine

Each lens added this separately (held-definitions, standing-plan-by-digest, composed-standing-plans); they are one avenue. It is the useful half of 'compiled standing work' and a later stage of option 1. It adds no second executor, and functions.md:142-146 already permits the cache. Today each WebAssembly call builds an engine and translates the whole module again, and each live-query look binds and plans again. Limit found in the code: the cursor is written into the query before binding (live.rs:173-175), so only the parsed and schema-bound form can be kept until H-03 makes the cursor an input of execution. Plans therefore come with or after H-03; function modules can come earlier. It ranks below option 2 because no figure here shows that preparation is a large share of any cost. Start condition: preparation is a large share of a call in a release build.

**Where it is heading.** Rising. Redshift joins pre-compiled operators in 91 ms at the median against 5,554 ms for full compilation (PVLDB 19(12), 2026). Feldera, the strongest compile-to-native example, is adding an engine that runs SQL directly and compiles only user functions (pull requests 2026-08-27 and 2026-09-06); it is unstable and its tests are off by default. The WebAssembly interpreter used here had its first 2.x release on 2026-09-01 and reached 2.0.6 on 2026-12-11; this project pins 1.1.0.

**First step here.** Put an ignored release-mode timing test inside rrd/engine/src/engine/function/webassembly.rs, because execute is visible only to the function module. Over 10,000 calls it times translation (lines 8-21), instantiation (22-51) and running (52-78) separately, for a small and a 1 MiB module. Only if preparation dominates, keep the translated module together with its engine in a bounded cache. The key must include artifact digest, runtime profile, runtime build, target and the stack limit, because the stack limit is part of the interpreter's configuration. Decide the move to the 2.x interpreter in the same package: it changes the frozen build identity in runtime_profile.rs.

**Proof.** The timing test prints the three shares before and after. A query that calls a stored function on 10,000 rows runs faster by about the preparation share, with identical results and identical fuel counts, and metrics-read shows the cache's size, hits and evictions.

### 4. Processor-specific inner loops, one at a time, only where a profile shows a reaction spends its time there

All three lenses put it fourth. The technique is sound, and the repository already chooses kernels at run time. But its own measurement is the strongest evidence: a cosine loop about 16 times faster alone moved plain search from 135.8 to 139.4 searches a second, inside run-to-run variation, and helped only where many items are scored (filtered search, 27% to 37%). A reaction normally sees few changed rows. Each variant is a second body that can disagree with the scalar one: PostgreSQL 19's vector COPY path needed two corrections in September 2026, and this repository's kernels needed fallbacks for overflow and underflow. Adding loops before F-01 would tune a row form that F-01 removes. Start condition: one loop holds about 20% of reaction time in a release profile (a researcher's proposal, not a published threshold).

**Where it is heading.** Steady to rising. PostgreSQL 19 added several hand-written processor paths (2026-11-19), and stable Rust gained AVX-512 in 1.89 (2025-08-07) and further NEON intrinsics in 1.94 and 1.98 (2026-03-05, 2026-08-20). Against: the Rust Arrow project removed its hand-written kernels in favour of compiler vectorization (undated page), and SVE on AArch64 still needs an unstable tool chain (issue updated 2026-10-05).

**First step here.** Sample a release build during an hour of edits to a clone, on one x86-64 and one AArch64 host, and list the share of each filter, hash and score loop. Separately, the three vector files with no NEON path (rrflow/vector/src/compact/encoding.rs, quantized_segment/encoding.rs, turboquant/math.rs) each need their own end-to-end measurement before a variant is written.

**Proof.** The profile names a loop above the threshold. After the variant, the end-to-end figure, and not only the loop's, improves by more than the spread of repeated runs, and a test shows results equal to the scalar path on both architectures.

### 5. Emitting native processor instructions for each standing definition while the engine runs: not now

This is the only avenue that is literally 'generated native code', and all three lenses put it last. PostgreSQL turned its run-time compiler off by default because compiling can cost more than it saves on short queries and its cost cannot be estimated reliably. ClickHouse, which goes the other way, reports about 0.75 s of compiling for a query that normally takes 8 ms, so at least about 94 runs to repay even if compiled execution were free (arithmetic). Its 2026 changelog also lists compiled expressions that gave wrong answers where the interpreter was right. Here it would add a second executor, a large dependency or an emitter of the project's own, and a new determinism proof on every target. The owner's words 'native Rust execution paths' can be met by operators the Rust compiler builds into the engine; that is the lenses' reading, for the owner to confirm.

**Where it is heading.** Falling for small, frequent work and mixed elsewhere. PostgreSQL: off by default (commit 2026-04-02, in release 19 of 2026-11-19). Redshift: compilation moved off the critical path (2026). Feldera: moving from linked generated Rust to a circuit read as data (from 2026-08-27). Rising only in ClickHouse, for large analytical scans: on by default in 25.5, regular expressions in 26.7, GPU in 26.11 (2026-11-24).

**First step here.** Build nothing. Write the 'no' and its reopening test as a proposed decision record under .ai/decisions/. Reopening test: after option 3, hand-write the hottest standing definition in Rust under lab/experiments/, outside the product, and compare it with the prepared form on recorded changes. Reopen only if it is at least twice as fast end to end (a researcher's proposed factor) and its measured run count repays the compile time.

**Proof.** The comparison prints both times and the run count of that definition over one working day. Below either condition the decision stays closed.

## Settled already in this repository

- Native code from outside is refused. The only native form is a pure Rust function compiled into the engine; installation never compiles unreviewed native code (docs/reference/automation/functions.md:112-117).
- A bounded cache of immutable compiled artifacts keyed by digest, runtime profile, runtime build, target and settings is already permitted (functions.md:142-146). No such cache exists in the code.
- Live queries must move from comparing two snapshots to evaluating what each commit affects, with no full-query rescans (Gate H, H-03, open). Research decides how, not whether.
- The order of events is fixed: the canonical engine event (I-01, open) comes before an installed file watcher, and a file notice may only ask for a bounded inventory pass.
- A project function that the engine proposes enters inactive; attunement cannot compile, fetch, activate or execute it (Gate I, I-06).
- No fast or slow execution path exists in rrflowQL, and every query first copies its rows into snapshots, with F-01 open (ARCHITECTURE.md, ENG-20 and ENG-43). Compiling such a query would speed up the wrong part (a lens's inference).
- Removing repeated work has a measured result here: computing a commit's digest once cut 2,000 client vectors from 97 s to 21 s (docs/evidence/change-journals/gate-d/commit-digest-once-20261219.md).
- The working pattern for reacting to a commit exists: scalar, text and vector index effects are encoded inside the commit from the changed rows (rrflow/kv/src/access/index/effects.rs). Live queries, links and materialized views do not use it.
- The method of a paired experiment and the definition of a token saving are settled (docs/research/rrflow-adaptive-planning-measurement-architecture-research.md; G-06, J-04).
- Two records are out of date, by the fit lens's reading of the code: functions.md:353 says no HTTP function operation exists, but rrd/server/src/http/router.rs:91-98 routes them; project-command-capabilities.md names a file that is no longer in the engine.

## Where the researchers agree

- The answer to the question is a partial yes, in a named form: event-driven programs joined with work prepared in advance and run by code the Rust compiler already built into the engine. Generating processor instructions while the engine runs is not supported now.
- Events come first in all three rankings. The gain is work not done, and the largest waste found here (whole queries and whole trees looked at again) needs no native code to remove.
- Native emission for each standing definition is last in all three rankings, and processor-specific loops are fourth in all three.
- Each lens added, without seeing the others, the same missing avenue: prepare a definition once, keep it by digest, and run it with the existing interpreters and operators.
- Programs that replace repeated model work are worth having only when reviewed, tested, entered as inactive proposals and retired by a rule. Two lenses cite 12 to 37 uses and about 17 uses to break even, from the same two papers.
- No lens has a break-even frequency for compiled triggers, live queries or incremental views: two searched and found none, and the fit lens did not look. How often each reaction here runs is also unrecorded, so it must be counted.
- Incremental work brings a known danger: a reaction that stops receiving changes without saying so. Two lenses cite ClickHouse's WINDOW VIEW.

## Where they differ

- Second place. Fit and trend put generated programs second; primary-sources puts prepared definitions second. Resolved for generated programs: they cut frontier tokens directly and can start without an engine gate. The case for prepared definitions shows that the form is sound, not that preparation is a large cost here. The two do not compete: one is a track beside the engine work, the other a stage inside it.
- How much of a definition can be kept. The outside lenses speak of a bound plan kept by digest; fit says only the parsed and schema-bound part. Fit's evidence is stronger because it is this code: live.rs:173-175 writes the cursor into the query before binding and planning at each look. A fuller plan can be kept only once H-03 makes the cursor an input of execution.
- Whether waiting is costly today. Two lenses say each poll runs the query twice. Fit adds that a WebSocket subscription at the head returns before running its query, so its idle cost is an authorization and a control read. The code supports both (query.rs:258-290 for HTTP, subscription.rs:264-268 for the socket). The double run concerns the HTTP wait and every commit, not an idle socket.
- Feldera's direction. Trend calls native compilation of standing queries steady there and found no plan for another engine; primary-sources opened Feldera's current source and two pull requests (2026-08-27, 2026-09-06) showing a second engine that runs SQL directly. The opened, dated source wins over a search that found nothing. That engine is still unstable.
- Self-written skills. Trend quotes version 1 of SkillsBench (-1.3 points on average); primary-sources quotes version 4 of 2026-06-14 (8.1, 11.3 and 11.5 points below no skills, on three configurations). The later version is stronger; both point the same way.
- Hand-written kernels. Primary-sources calls them rising (PostgreSQL 19, 2026-11-19); trend says they are falling for simple columnar loops (the Rust Arrow project, undated page). The dated source is stronger for the general trend, but this repository's own measurement decides the rank: a 16-fold faster loop barely moved plain search.
- Direction of run-time compilation. PostgreSQL, Redshift and Feldera move away from compiling on the critical path; ClickHouse moves toward it. Both are dated and real. ClickHouse's gain is on large scans, and its own 8 ms against 0.75 s example is the shape of a small reaction.

## To be measured here

| What | How | What it settles |
|---|---|---|
| Idle cost for one hour: follower looks, live-query evaluations, change-feed reads and requests to the hosting service, with a project loaded, one HTTP wait and one WebSocket subscription open, and no change. | New counters in metrics-read, release build, on a clone; count hosting requests in scripts/dev/landing_watch.py. Record the baseline before any change. | Whether the wake on commit is worth doing before edit latency. Target: zero, or a named remainder with its cost. |
| Rows read to deliver one committed change to a live query at result sizes of 100, 10,000 and 100,000, and rows read for a commit the query does not concern. | The engine's operation counts, before and after H-03, on one x86-64 and one AArch64 host. | Whether the event stage is finished: cost must follow the size of the change, and an unrelated commit must cost about nothing. No later stage starts before that. |
| Time from one edit to current records, text index and links, split into notice, walk, parse, join, commit and wait for the writer. | scripts/dev/real_project/app_run.mjs with --edit on a release build, once at rest and once during the first reading; the split needs measurement package E2. | What to fix after the wake. If join or hashing dominates once repeated reads are gone, kernels move up; if waiting and reading dominate, they stay down. |
| Run count of each standing computation (live query, binding, trigger, stored function, rebuild job) over one working day, with rows per run and time per run. | Counters by definition digest in metrics-read, read at the start and end of the day. | The break-even that no source gives: compile time divided by time saved per run. Without it no compile decision can be justified. |
| Share of preparation against execution for a stored function and for a live query. | The timing test in webassembly.rs over 10,000 calls with a small and a 1 MiB module, as today and with the module kept; timers around parse, bind and plan in rrflow/ql/src/live.rs after H-03. | Whether option 3 starts. Proposed: skip it below about 10%, build it above about 50%, and decide by the absolute time between those. |
| Tokens for one recurring task done by a model and then by its program: fresh input, cache read, cache write, output and calls, including authoring, failed attempts, repairs and fallbacks. | The token reader in scripts/dev on paired runs of at least 20 past cases with known answers, under the recorded paired-experiment method. Counts only. | Whether generated programs become standing practice. Published payback to compare with is 1.4 to 37 uses. |
| Share of reaction processor time in each filter, hash and score loop. | A sampled profile of a release build during an hour of edits, on x86-64 and AArch64. | Whether any kernel is written, and which one. |

## The claims it rests on

| Claim | Source | Check |
|---|---|---|
| Nothing in this repository waits for a change. (a) The HTTP live-query wait loops with a sleep of at most 25 ms and, for a cursor above zero, executes the whole query at the old cursor and again at the head, even when both are equal. (b) The project follower runs on a timer and computes a fingerprint by walking and observing every admitted file, even when nothing changed. | rrd/engine/src/engine/query.rs:256-291; rrflow/ql/src/live.rs:95-118 and 165-176; rrd/engine/src/engine/attunement/follow.rs:244-250; rrd/engine/src/engine/installation/inventory/selected.rs:222-264; rrd/server/src/http/server.rs:482-526 (checkout 7dd0d508a, 2027-01-01) | confirmed |
| pg_ivm's README: on a join view over 10,000,000 rows, a full refresh after a one-row update takes 20,575.721 ms, while the one-row update with incremental maintenance takes 15.448 ms in total; without the supporting index it takes 3,224.741 ms. | https://raw.githubusercontent.com/sraoss/pg_ivm/main/README.md (lines 225-281), read 2027-01-01; age of the timings not stated | confirmed |
| Databricks' incremental view engine Enzyme was validated on thousands of production pipelines, reports a cumulative daily reduction of billions of CPU seconds, and uses a cost model to choose between incremental update and full recomputation. | https://arxiv.org/html/2603.27775v1, 2026-03-29 | confirmed |
| Workflows compiled from agent traces solved 180 of 180 runs over 60 held-out instances in six task families at a median cost 49 times lower than the agent, with break-even at 12 to 37 executions once routing and a 5% fallback are included; a plain Python script cost about the same to run. | https://arxiv.org/abs/2611.36322, version 2, 2026-12-30 (sections 6.4 and 7.1) | refuted |
| In SkillsBench version 4, skills written by the agent before the task scored 8.1, 11.3 and 11.5 points below having no skills on three configurations, while curated skills gained 18.2, 19.7 and 24.8 points on the same ones. | https://arxiv.org/html/2602.12670, version 4, 2026-06-14 | confirmed |
| Standing definitions are prepared again at every use here: each WebAssembly call builds a new interpreter engine and eagerly translates the whole module, and each live-query execution binds and plans again. The function contract already permits a bounded cache of immutable compiled artifacts keyed by digest, runtime profile, runtime build, target and settings. | rrd/engine/src/engine/function/webassembly.rs:3-41; rrflow/ql/src/live.rs:165-176; docs/reference/automation/functions.md:142-146 (checkout 7dd0d508a, 2027-01-01) | confirmed |
| Amazon Redshift joins pre-compiled operators with light glue code in 91 ms at the median, against 5,554 ms at the median (76,005 ms at p99) for full compilation, and composed execution stayed within 2% of fully compiled on a dashboard workload of 363,000 queries. | https://www.vldb.org/pvldb/vol19/p3996-govindaraju.pdf, PVLDB 19(12), 2026 | confirmed |
| In this repository a NEON cosine kernel took 42.0 ns against 665.1 ns scalar at 512 dimensions, yet plain search on 113,287 real embeddings (ef-32, one client) went only from 135.8 to 139.4 searches a second; filtered search with one client gained 27% to 37%. | docs/evidence/change-journals/gate-e/e-04-neon-traversal-kernel.md:18-19 (November 2026) | confirmed |
| PostgreSQL changed its run-time compiler to off by default, stating that compiling can be so expensive that it outweighs the benefit for shorter queries, that no reliable estimate of the compile cost exists, and that most large deployments, including all hyperscalers, had already disabled it. | https://www.postgresql.org/message-id/E1w8GWU-002bSL-31@gemulon.postgresql.org, 2026-04-02 | confirmed |
| Feldera, which compiles standing SQL to native code through Rust, is adding a second engine described in its source as 'The Gen-2 engine runs SQL directly, only the program's UDFs are compiled'; it is still unstable. | https://raw.githubusercontent.com/feldera/feldera/main/crates/pipeline-manager/src/compiler/rust_compiler.rs (line 1132), read 2027-01-01; https://github.com/feldera/feldera/pull/7066 (2026-09-06); https://github.com/feldera/feldera/pull/6978 (2026-08-27) | confirmed |

## Not verified

- Not studied by any lens: limiting the rate at which agent launches spend tokens, which the relayed user message asks for. Option 2's token counts are only the measuring half of such a tool; admission before a launch needs its own research.
- Which clients use the HTTP live-query wait and which use the WebSocket subscription. The size of the first package's idle gain depends on it.
- Any speed gain in this repository. Nothing was built, run or measured. The 941 s and 19.9 s figures are from debug builds and single runs; only the 2 s look is from a release build.
- Whether Wasmi 2.0 is faster for functions here. The '2.2x' is the vendor's own benchmark of 2.0 against 1.0, while this project pins 1.1.0. The cost of moving to 2.x was not tried.
- Whether Materialize, RisingWave and Turso interpret or compile their standing plans. The lenses differ on SpacetimeDB: one read its Rust plan interpreter, the other found no source that settles it.
- Whether Feldera's second engine interprets or generates code internally, how fast it is, and why its earlier run-time compiler was removed in 2023.
- The Azure production figures (about 45% deterministic runs in eight months, cost per incident down more than 70%) are the authors' own observations without a control. The other payback papers are preprints on interface, function-calling and AppWorld tasks; none measures repository upkeep.
- The ages of the pg_ivm timings and of the Rust Arrow statement are not given on their pages.
- The count of 13 ClickHouse wrong-result entries is a text search, not a reading, and no lens compared it with errors in the interpreter.
- The first run's findings, including that an emitter of the project's own is blocked on unstable tool-chain features. Only one item was rechecked: explicit tail calls are still open upstream (issue updated 2026-11-03).
- Thresholds given as 10%, 20%, 50%, 'a third' and 'twice as fast' are the researchers' proposals, not published values.
- Not checked: whether the SHA-256 library and other locked crates already use processor instructions, whether the JavaScript runtime can keep prepared bytecode, and whether DataFusion 55 can reuse a prepared plan.
- Not checked by the verifier: Statements in the ranking text that are not among the ten claims: the 1.4-use payback figure, the PostgreSQL 19 vector COPY corrections of September 2026, the link step joining every name again, the figure of about 2 s per follower look, I-01 and F-01 wording, Gate I wording on inactive functions, and ADR-0011's scope.
- Not checked by the verifier: I did incidentally confirm two of the ranking's other statements in the ClickHouse CHANGELOG on master: WINDOW VIEW was removed in 26.9 (2026-09-21) and had been non-functional since 24.12 with inserts silently not delivered; and about 0.75 s of compilation was avoided in one ClickBench query that normally takes 8 ms. Several 2026 entries fix wrong results from compiled expressions.
- Not checked by the verifier: No measurement in this repository of how much of a WebAssembly call or a live-query look is preparation. Nothing was built, run or benchmarked, as the rules require.
- Not checked by the verifier: No independent replication of the vendor figures from Databricks, Amazon Redshift or pg_ivm was looked for.
- Not checked by the verifier: The papers were searched and read in the sections that hold the cited figures, not in full.
- Not checked by the verifier: Feldera's Gen-2 engine source was not found in the files opened, so how it executes SQL internally rests on the one source comment.
- Not checked by the verifier: The search for wake mechanisms and caches covered the Rust sources under rrd and rrflow by pattern; the Connectome submodule was not searched.
