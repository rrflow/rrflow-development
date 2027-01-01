# What the engine computes without a model when something changes: architecture research

**Status:** active research; it ranks ways to build and decides nothing
**Coordinate:** `rrflow://rrflow-instance/data/research/derived-state-without-a-model`
**Owner:** research on one question, 2027-01-01; a decision is the owner's and is held by a decision record
**Method:** researched independently from 3 sides (fit, primary-sources, trend), collapsed into one ranking, and the claims it rests on checked at their sources by another session ([the workflow](../../.ai/workflows/research/README.md))

## Question

For each kind of derived state a project has (text index, file links, approximate vector indexes, rankings and weights, counts, memories, context already assembled), is it brought up to date inside the commit, by a job a commit wakes, in idle time, or when it is next read; and how is that work ordered, bounded, proven equal to a full rebuild and shown? Already decided: the roles of trigger, binding, routine and function; invalidation in the same commit as a correction; no model in the engine.

## In brief

No single mechanism wins: each kind of derived state (data the engine computes from other data) needs its own timing. Small exact state stays inside the commit (the saved change): text index, relations, vectors, simple counts. Larger work, such as linking files and extending vector indexes, goes to a background job that a change wakes. Rankings and assembled context are computed when read. Every answer says how far its data has caught up, and a full rebuild remains the check that updates are right. Snowflake and Databricks both ended with such a mix.

Much of this exists here. What is missing: jobs start from a timer and re-read the whole project; linking re-reads everything while other writers wait; a person's save queues behind background work. Waking today's job faster would make this worse, so first narrow the work each edit causes.

Triggers that a person declares come last, because they need the same foundations. Merging or forgetting memories by rule stays off until measured here. Linking has no release-build timing yet; measure it first.

## What the check changed

8 confirmed, 2 refuted; the ranking holds.

The order of the seven avenues holds. Ranks 1 to 5 rest on K2 to K9, which were confirmed, and the figures in K1 stand. Four statements inside the ranking must be corrected:

1. Rank 1: 'Today only vector artifacts carry a covered cursor' is false. Every stored query index carries source_cursor, generation, state and a maintenance record, and the public snapshot returns them (rrd/contract/src/query.rs:555-593). The narrower statement is true: file links carry no covered cursor. The four values shown to a reader should extend this existing stamp, not add a second one.

2. Rank 2, counts: the engine already defines stored count and grouped-count indexes. They are whole rebuilds by full query, marked 'incremental_reconciliation' although only the comparison with the old artifact is incremental, and the planner does not select them. Counters kept in the commit should replace that implementation. Otherwise the project has two count mechanisms, which the no-second-implementation rule forbids.

3. Rank 6: a stored query result exists already as the materialized-view artifact. It is valid only at an exact source cursor and an exact valid time, so it goes stale at any change to its source. This supports the low rank, but 'nothing like it exists' is not a reason for it. The work is to decide whether to converge or remove that path.

4. Rank 4 and the proof method: the Snowflake precedent is a daily test on randomly generated queries, for most tables. It is not a check of every maintained table. It supports a generated-input test against a full rebuild. RRFlow's present text-index test uses only a few fixed documents.

One point strengthens rank 3 and rank 4: linking repeats its whole read and join for every 500 changed links, so fewer looks or a join keyed by name matters more on large changes.

Corrected statements:

- The figures stand, as of 2025-04-01: over 1 million active dynamic tables; almost 70% of active tables in an incremental refresh mode; more than 90% of refreshes with no data; 67% of incremental refreshes (non-initial, non-empty, scheduled) with changed output rows under 1% of the table; 21% of refreshes change more than 10%. The last sentence of the claim is wrong. Snowflake does not test each maintained table. It runs a daily internal test over randomly generated SQL queries, 'hundreds of thousands of different DTs in a matter of hours', and the assertion that the defining query at the data timestamp equals the table holds 'for most DTs'.
- First half stands with a narrower scope: context assembly builds a BM25 index inside the request over the records and claims not served by a commit-kept text index. That includes kinds whose stored index could not answer for the request, and excludes kinds that have only scalar indexes. Second half is wrong: no context or ranking cache was found, but stored query results do exist. rrflowQL has persisted materialized-view, count, grouped-count, scalar, geospatial and BM25 artifacts, and the planner selects a ready materialized view when the definition, source cursor and valid time match exactly. Each is rebuilt by running the full reference query when an ensure operation asks for it.

## Options, ranked

The order and its reasons are as they were before the check; read them with the section above.

### 1. Give each kind of derived state its own timing, and choose update or rebuild by measured cost

All three lenses, working apart, ended with nearly the same table; one named it an avenue. The two largest published systems do not use one mechanism either.

| Kind | Typical change here | Full rebuild here | Fit |
|---|---|---|---|
| Records, both edge directions | the rows written | none, they are the source | in the commit (built) |
| Text index | about 36 of 14,892 chunks (derived: median 4 code files a commit, about 9 chunks a file) | not measured alone; whole first load about 200 s release, about 25 min debug | in the commit (built) |
| Counts | plus or minus a few | symbol count refused after 44 to 51 s (debug) | counter in the commit, one key per touched group |
| Parsed symbols and chunks | the changed files | same load | woken job, by content digest (built, timer-started) |
| File links | about 16 of 6,500 (derived), more when a name gains or loses its only definer | join alone not measured; first load held the writer 80 s in nine holds (debug) | woken job |
| Approximate vector index | the changed chunks' vectors | 20 s for 1,881 vectors (debug) | vector version in the commit, exact tail at read, woken job extends it |
| Text ranking | any chunk can move the totals | not stored | computed at read |
| Relation weights | relations an accepted answer used | not built | idle job, off until measured |
| Memories | one record and its dependents | not built | ineligible in the commit, recomputed by a job, merging off until measured |
| Assembled context | any record it cites | 6.3 s once (debug) | read, later cached with its dependencies |

Current before a commit is acknowledged: rows marked 'in the commit', marks that make dependents ineligible, the change row. All else may lag. A reader learns it from four values for each kind: cursor covered, head cursor, backlog, reason. Today only vector artifacts carry a covered cursor; links do not, so a graph answer cannot say it lags.

**Where it is heading.** Rising. Snowflake, April 2025: almost 70% of over 1 million active dynamic tables refreshed incrementally; 67% of those refreshes changed under 1% of the table, 21% over 10%. Its current documentation (undated, opened 2027-01-01) recommends an adaptive mode for incremental workloads. Databricks published a chooser that picks by cost in March 2026 and reported it right on 7 of 8 datasets.

**First step here.** Extend the answer of metrics-read (rrd/contract/src/metric.rs, filled in rrd/engine/src/engine/metric.rs) with one row per derived kind: cursor covered, head cursor, backlog, last reason. Store the covered cursor per kind, which also replaces the walk of the whole outbox from zero in rrd/engine/src/runtime/data_plane/attributes.rs (required_projection_cursor). Begin with links and the vector generation. Do it with package E2 of docs/roadmap/engine-measurement-view-engineering-plan.md, which times the parts of a commit and of an indexing step.

**Proof.** On a clone with the release build served, edit one file. The engine's measurement view in Connectome shows links behind the head by a stated number of changes, then level again. A kind that was not touched does not move.

### 2. Keep exact derived state current from each commit's difference

Two lenses rank this first, and about half of it is built: the text index is kept by difference, with a test against a full rebuild. Counters are the next case for the commit, links the next case for a job. Limits: every structure added to the commit lengthens the hold of the one writer slot. The linking rule is not local to the edited file: a second definer of a name removes links from every file that uses it, so the difference must be keyed by name. The rule's own version must be part of the identity, or a changed rule leaves old results standing (POAM-105 item 41). Write each kind by hand: a general view engine would be a second query executor, which the records exclude.

**Where it is heading.** Rising in large systems, still immature inside general databases. Databricks Enzyme paper March 2026; Feldera v0.401.0 on 2026-12-26; pg_ivm 1.17 on 2026-10-18. But PostgreSQL's core patch was still work in progress at v40 on 2026-08-02, and Turso's views, begun 2025-08-20, are still marked experimental. SurrealDB 3.3.4 (2026-10-13) fixed a view that had stored wrong groups since 3.0.0, which is why the equality check is part of the feature.

**First step here.** Add the oracle before the change. In rrd/engine/src/engine/tests/attunement/entity_link.rs, drive a generated sequence of edits, renames, deletions, a second definer and a restart, and compare stored links with a full join after each, as rrflow/kv/tests/lexical_postings.rs does for the text index. Then add to rrd/engine/src/engine/attunement/link/join.rs a pure function from changed names to affected files, read through the existing index source-symbol-name. Separately, replace the re-read of every file state and every link under the writer (link/step.rs, commit) with a check that neither kind changed since the read.

**Proof.** Run the new test by name: every step reports equal digests. In the served project, edit one function body, then add a second definition of a common name. The measurement view shows keys read and links changed for each, and the links of files using that name disappear.

### 3. Jobs started by a change, merged in bursts, that give way to a person's write

It is the necessary partner of rank 2. Jobs, leases, checkpoints and receipts exist; the start does not. The follower runs on a timer and walks the whole tree, and one edit causes about seven whole-project looks (counted from code, not measured). Waking today's job sooner would start those looks more often and lengthen writer contention. So the order is: a rule for each file instead of 'nothing in the project may change', fewer looks, smaller commits, then the wake. The writer queue is first come, first served. A person's write should pass queued background work, with a limit on how long the oldest background entry waits. Queue a key, not an event; read from the stored cursor when it runs; pair 'wait after the last change' with a maximum age, because the first alone never finished here with an edit every 15 s. Until a file watcher exists (the records place it after I-01), the look for file edits stays as the named periodic look. Commit-caused work does not need the watcher.

**Where it is heading.** Rising. Databricks made table update triggers generally available on 2025-10-20, with a minimum time between runs and a wait after the last change. PostgreSQL 19 (2026) wakes only listeners of the named channel. DBOS reported on 2026-07-24 about 2,900 stream writes a second with one notice per write, and about 60,000 when notices were batched.

**First step here.** Move the follower in rrd/server/src/http/server.rs (thread rrflow-attunement-follow) onto the merging worker in rrd/server/src/http/maintenance.rs, which sleeps until offered work and keeps at most one pending item of each kind. First work offered by a commit: extending the vector generation, which today happens only on request. In the same package give rrd/engine/src/engine/transaction_admission.rs two classes, a person's writes and background, with an oldest-waiting limit held as a setting.

**Proof.** Run scripts/dev/real_project/store_proof.py against the served clone while files are saved every 5 s. Its report gives the median, 99th percentile and longest wait of a saved memory, before and after. With nothing changing for an hour, the count of whole-project looks equals the named periodic look and nothing else.

### 4. Recompute one bounded unit as a pure function and commit only the difference

Added by the trend lens, and already the form of the linker, over the whole project. It serves three purposes with one implementation: the first load, the repair after a lost notice, and the proof that incremental upkeep is right. It is also the safe choice when a change is large or a rule has no sound difference form. It ranks below 2 and 3 because its reads grow with the unit, and the unit here is still the whole project. Linking reads every symbol version under one key budget, so it may in time be refused (inferred from code, not run). If a release build links the whole project fast enough, this form stays and the incremental join is not built.

**Where it is heading.** Steady, kept as the partner of incremental upkeep. About 30% of Snowflake's active tables did not use incremental mode in April 2025. In the March 2026 Databricks test, full recomputation was faster on 2 of 8 datasets.

**First step here.** Time the four parts of one link step on a release build: loading names, joining, loading stored links, committing. Record them in rrd/engine/src/engine/attunement/link.rs (execute) through the instruments of package E2. Then give link::execute a unit, the files and names a change names, with 'all files' as the unit of a first load.

**Proof.** The measurement view shows the four times for one edit of a small file. A person compares them with the threshold set in advance and sees whether whole relinking is good enough.

### 5. Let a costly index lag and search what it has not covered yet exactly

Two lenses added this separately (one called it read-overlay). Both approximate vector indexes here already work this way, and tests compare their answers with exact search. I confirmed in code that search reads vectors changed since the generation, drops changed candidates and reranks with exact vectors. It is the one form that joins 'current at all times' with 'upkeep in idle windows'. It ranks fifth because it suits only these indexes and its main part is done. Missing: a visible backlog, a limit, and the job that folds the tail in. It does not suit links, where one definition changes pairs in unchanged files. With about 15,000 chunks, exact search may be enough alone; that is a measurement.

**Where it is heading.** Steady for the pattern: documented in PostgreSQL 19 for its inverted index, and in Qdrant. Rising for cheaper index building: Qdrant 1.21 (2026-12-22) made a builder its authors call 5 to 8 times faster the default, which favours rebuilding in the background over editing the graph inside a commit.

**First step here.** Return the number of vectors changed since the generation with each vector search answer (rrd/engine/src/engine/vector/search/operations.rs already holds it as deltas), and add a backlog limit as a stored setting that offers the extension job of rank 3.

**Proof.** Run the tests hnsw_keeps_serving_after_writes_and_equals_exact and turboquant_keeps_serving_after_writes_and_equals_exact. In the application, add vectors: the backlog rises, answers include the new vectors at once, and the backlog returns to zero after the job.

### 6. Keep a computed answer until something it rests on changes

Right for assembled context, wrong to build now. Context assembly builds and discards a complete text index for record kinds that have none, inside each request. A cache would hide that cost instead of removing it, and package K4 removes it. An answer keyed only on the head of the log dies at every commit, so it needs the list of kinds, terms and ranges the query touched, including empty ones. That is the same analysis as the decided move of live queries to commit impact (H-03). Any cached answer must also carry permission and policy revisions, and needs a memory limit. The first reader after a change pays, and here that is often a waiting AI session.

**Where it is heading.** Split. Dependency-tracked recomputation is rising in build tools: Turbopack's disk cache became the development default in Next.js 16.1 (post of 2026-01-20), and Salsa 0.29 came out on 2026-12-16. Caches of whole results dropped by table were abandoned: MySQL announced the end of its query cache on 2017-05-30.

**First step here.** No cache yet. Record the time of each stage of context assembly in rrd/engine/src/engine/context/assemble.rs and return it with the packet; then remove the text index built per request under K4. Count, without text, how often the same request recurs with no cited record changed.

**Proof.** Assemble context for the same prompt twice on the loaded clone. The answer shows the time of each stage, and the text stage falls once the per-request index is gone.

### 7. Reactions a person or project declares

Last in order, not in worth, and all three lenses agree. The check before a commit is built. The trigger after a commit (I-02) is not, waits for the single event form (I-01), and needs the wake, cursor and job of rank 3. Core upkeep must not be a declaration, or switching it off would switch off correctness; offer a visible schedule instead. Three rules from outside are worth keeping: one reaction receives a whole commit's changes, depth travels with the event's cause, and every requested operation is safe to repeat. The designed activation record (event, trigger and routine identity with the decision and its reason) is also what a person needs to see why something ran or was skipped.

**Where it is heading.** Steady. Triggers inside the writer's transaction are old and leave loops to their author (PostgreSQL 19). The newer form runs after the commit with a depth limit: SurrealDB added it in 3.0 and was still repairing its queue in 3.3.0 (2026-09-24). In this project I-02 has not moved since 2026-11-27.

**First step here.** Correct the wording in docs/architecture/engine-data-flow.md that calls trigger workers 'replaceable pollers over leased state' to workers that are woken, and add depth in the event's cause to the I-01 envelope before it is built.

**Proof.** Later, with I-02: declare a trigger that requests an operation whose commit matches it again. The application shows it stopping at the set depth, with the reason.

## Settled already in this repository

- The records use 'fabric' in two senses. The 2026-11-20 record means engine parts as paths a request may activate, never a fixed pipeline; kernel contract K1, K4, S4 and S8 own it and none is built. Parts joined by signals, triggers and jobs on a change is the second sense, owned by Gate I (I-01, I-02, I-03, I-07) and kernel contract S9 and K16. The records should say which is meant.
- Roles are fixed and separate: a trigger is a pure predicate over committed events and writes nothing; a binding acts before the commit; a routine has several steps. The activation key is event, trigger and routine identity (docs/architecture/engine-data-flow.md).
- A binding matches only the original changes and never its own output, so loops are already refused there. I-02 asks for recursion-depth tests for triggers.
- Invalidation shares the correction's commit; recomputation is a durable job after it; a late worker's stale result is refused (docs/reference/data/knowledge-connectors.md). No dependency record for this was found in code, only the field supersedes on a claim.
- Consolidation is by rule and off until it measures better (kernel contract section 3.9, K16).
- Live queries move to evaluating what each commit affects (H-03).
- Idle upkeep merges duplicate work, yields to foreground work, keeps checkpoints and stays in operator-set windows and budgets (D-02c). The settings operation for idle windows is undecided and its limits are not enforced yet.
- What a commit leaves for followers exists and is read by cursor (rrflow/kv/src/repository/runtime/feeds.rs). Nothing follows the outbox in the background, and no pruning of it was found.
- Of the load steps, Parse is a pure function of content, parser revision and chunk size; linking is a pure function of all recorded names. Connect and Inventory observe the file system, so a notice may narrow them and cannot replace them. The other seven steps have no code.

## Where the researchers agree

- No single mechanism fits every kind of derived state. All three lenses give nearly the same assignment: small exact state in the commit, large or approximate state in a job, assembled context at read.
- The text index belongs in the commit and is already kept there by difference.
- A full rebuild must remain as the oracle and as the path for large changes. Equality with it is tested by generated sequences of edits; for approximate vector indexes, recall against exact search takes its place.
- Links must be keyed by name, not by changed file: a second definer changes links of unchanged files.
- Jobs are the partner of incremental upkeep. They must merge bursts, treat a wake only as a hint, read from a stored cursor, and keep commits short. Continuous edits starve a job that needs the whole project to hold still.
- The cost that delays a person is the hold of the one writer slot during derived commits, not the calculation itself.
- Every derived kind should state the cursor it covers, so that a reader can see lag.
- Merging, decay and reinforcement of memories stay off until measured here. Published results support at most merging of duplicates.
- Triggers declared by a person rank last for the engine's own upkeep, and core upkeep must not be something a person can switch off by declaration.
- A general engine for incremental views should not be built here.

## Where they differ

- What ranks first. Fit and trend put incremental-upkeep first; primary-sources puts assignment by kind first. I follow primary-sources: Snowflake and Databricks both keep two ways and choose by cost, and the other two lenses' own tables are mixed. It changes the frame, not the next work, which is ranks 2 and 3.
- Whether the vector graph is rebuilt whole. Fit says yes; primary-sources says it is advanced with newer vectors only. I opened rrd/engine/src/engine/vector/index.rs: primary-sources is right under the default processor policy when the configuration and kept versions still match, and a full build is used otherwise. It still reads every vector version first. So item 35 of POAM-105, which says only that it reads every vector, needs no correction.
- Whether incremental linking saves writer time. Primary-sources says no, because only the difference is written. Fit is stronger: the commit re-reads every file state and every stored link while holding the writer (rrd/engine/src/engine/attunement/link/step.rs, commit, confirmed). A narrower check would save writer time even without an incremental join.
- When whole relinking is good enough. Fit says under about 1 s in release, primary-sources under about 100 ms for load and join. Both are opinions; no release figure exists. Set the limit from the stated freshness time before measuring.
- Rankings. Trend would mark them stale and refresh them in a job. Fit and primary-sources would compute them at read. The second is stronger: no text ranking is stored here, and any new chunk can move the index-wide totals.
- How lag of links is shown. Primary-sources would mark old links ineligible in the source commit; fit would give the kind a cursor. The cursor is cheaper and covers every kind, but the recorded rule on corrections asks for ineligibility in the same commit. Use the cursor for an ordinary edit, and ask the owner whether a parsed file's change counts as a correction.
- Memory upkeep. Preprints of 2026 disagree: one found age decay harmful and 18 of 100 unchecked merges lossy; another found duplicate removal with a half-life near 29 days useful, and merging into summaries harmful. None is reproduced. This supports the recorded decision of off by default.
- Direction of caching: steady, rising and split. Split fits the evidence best: rising for dependency-tracked recomputation in build tools, abandoned for whole results dropped by table.
- Place of exact-tail. Fit ranks it third, primary-sources fourth, trend only inside its table. I place it fifth, because it is already built for both index kinds and applies to nothing else here.

## To be measured here

| What | How | What it settles |
|---|---|---|
| Cost of relinking after one edit: load names, join, load stored links, commit; keys read; time holding the writer | Release build on a clone. Three edits: a function body, a second definition of a common name, a deleted file. Read the LinkPrepare and LinkCommit holders from metrics-read, and add the four part times (package E2). | Whether whole relinking stays (rank 4) or the incremental join is built (rank 2). Set the limit before measuring; the lenses proposed 100 ms and 1 s. |
| Parts of a commit under the writer: change rows, text index, relations, audit, log sync, and the second source walk in inventory publication | Package E2 on a release build, at batches of 50, 100, 500 and 2,000 changes. | If time grows with the batch, smaller commits suffice. If a fixed cost dominates, the commit path comes first. If text-index work dominates, it should move out of the commit. |
| Wait of a person's write while the project is edited | scripts/dev/real_project/store_proof.py saving a memory every 8 s, with one file saved every 5 s and then every 15 s, for an hour each: median, 99th percentile, longest. Before and after a priority class. | Whether priority or smaller commits is the first repair, and whether links must move to idle time. |
| Equality with a full rebuild | Generated sequences of edits, renames, deletions, a second definer, kills and restarts; compare digests of text index, links and counts at the same cursor. For vectors, recall at 10 against exact search. | Which kinds may be kept by difference. Any kind that cannot be made equal is recomputed by unit. |
| Real size of a change | Replay the last 500 commits of this repository on a clone and count the chunks, names, links and vectors that differ, as a share of the whole. | The rule for update or rebuild. The lenses expect incremental upkeep to win if the median is under 1% and the 95th percentile under 10%. |
| Whole-project looks per edit and per idle hour | Add a counter by caller for the project fingerprint and the inventory walk to metrics-read. Then one edit, and one hour with nothing changing and one subscriber waiting. | Confirms or corrects the count of seven, and gives the baseline for 'idle is free'. The 25 ms loops in changefeed.rs and query.rs should show here. |
| Age of each derived kind under bursts | Files saved every 2, 5 and 15 s for two hours with a wait-after-last-change and a maximum-age setting; record the head cursor minus the covered cursor. | The defaults of both settings, and the freshness time the product can promise. |
| Length of the unindexed vector tail at which search becomes too slow | Exact search time from 100 to 20,000 vectors at the real dimension, warm and cold, on x86-64 and AArch64, beside the time to extend a generation. | The backlog default, and whether a project of about 15,000 chunks needs an approximate index at all. |
| Reuse of assembled context, and time by stage | Stage times in the context answer on a release build. For a week of real sessions, count (never the text) requests that recur with no cited record changed. | Whether a cache is built. Below about 20 to 30% reuse, leave it out. |

## The claims it rests on

| Claim | Source | Check |
|---|---|---|
| Snowflake reports over 1 million active dynamic tables; almost 70% use incremental refresh and over 90% of refreshes find no new data. Of the incremental refreshes counted, 67% change under 1% of the table and 21% change more than 10%. It tests each maintained table against its defining query at the same timestamp. | https://arxiv.org/html/2504.10438v1, sections 6.1 and 6.3 (2025-04) | refuted |
| In Databricks' Enzyme paper, incremental refresh beat full recomputation on 6 of 8 TPC-DI datasets, and the cost model chose correctly for 7 of 8. | https://arxiv.org/html/2603.27775, section 6.2 (v1 2026-03-29, v2 2026-04-30) | confirmed |
| Snowflake's documentation recommends the ADAPTIVE refresh mode for incremental workloads: incremental by default, rebuilt when heuristics say that is cheaper. | https://docs.snowflake.com/en/user-guide/dynamic-tables-refresh (undated, opened 2027-01-01) | confirmed |
| RRFlow's text index is kept inside the commit by difference, and a test compares it with a full rebuild through backfill, update and retirement. | rrflow/kv/src/access/lexical_index.rs:125-249; rrflow/kv/tests/lexical_postings.rs, postings_equal_a_full_rebuild_through_backfill_update_and_retirement | confirmed |
| RRFlow's linking loads every file state, every recorded name and every stored link, joins them whole and writes only the difference. Its commit reads every file state and every stored link again while holding the writer. A name joins only when exactly one file of its language defines it. | rrd/engine/src/engine/attunement/link.rs:69-98; link/step.rs, commit; link/config.rs, MAX_DEFINERS | confirmed |
| The follower that keeps a project current runs on a configured interval of at least 1,000 ms and fingerprints the project's files at each pass. A worker that sleeps until offered work and keeps one pending item of each kind already exists in the same server. | rrd/server/src/http/server.rs:469-527; rrd/engine/src/engine/attunement/follow.rs:244; rrd/contract/src/deployment/configuration.rs:35; rrd/server/src/http/maintenance.rs:1-70 | confirmed |
| On a debug build on 2026-12-29, publishing the inventory held the one writer slot for up to 19.9 s and a parse batch for up to 8.1 s. Link commits of 2,000 changes held it for up to 15 s. The queue for the slot is first come, first served. | .ai/sessions/2026-12-29-reading-off-the-writer.md:38-54; .ai/sessions/2026-12-29-files-linked.md:49; rrd/engine/src/engine/transaction_admission.rs:160 and 185 | confirmed |
| RRFlow's vector search reads the vectors changed since the index generation and ranks them with exact vectors, and tests compare the result with exact search. PostgreSQL's inverted index uses the same pattern: new entries go to a pending list that every search also scans. | rrd/engine/src/engine/vector/search/operations.rs:400-486; rrd/engine/src/engine/tests/vector_index/hnsw_read_path.rs:354 and turboquant_overlay.rs:350; https://www.postgresql.org/docs/current/gin.html (65.4.4.1) | confirmed |
| RRFlow's trigger over committed events (I-02) is not built. SurrealDB's comparable asynchronous events run at least once in their own transaction, stop at depth 3 by default, and are polled every 5 s by default. | docs/roadmap/rrflow-1.0/gate-i.md:14; https://surrealdb.com/docs/surrealql/statements/define/event (undated, opened 2027-01-01) | confirmed |
| Context assembly builds a complete text index inside the request for record kinds that have no stored one, and no cache of a query result, ranking or context packet was found in the engine. | rrd/engine/src/engine/context/assemble.rs:149-198; text search for 'cache' over rrd/engine/src/engine, rrd/engine/src/runtime and rrflow/ql/src by the fit lens | refuted |

## Not verified

- No option rests on a release-build figure for linking, inventory publication, parse commits or context assembly: none exists. The figures are debug builds on Windows, except the 2 s look and the 200 s first load.
- The count of about seven whole-project looks per edit comes from reading code; no counter exists.
- That the per-request text index causes the 6.3 s context assembly is an inference, not a profile.
- Typical change sizes (36 chunks, 16 links) are derived from commit history and averages, not measured per edit.
- That the key budget of linking will refuse it as history grows is inferred from code, not run.
- Databricks' triggers are said to check about once a minute inside; the page was not opened.
- The report that Auth0 keeps over 7 billion permission checks current with Feldera: search summaries only.
- PostgreSQL's proposal for partial refresh of a view: search summary only.
- FreshDiskANN, SPFresh, IP-DiskANN, Yi and the HNSW update paper were read as abstracts or summaries. Their scale is 800 million vectors and more, against about 15,000 chunks here.
- Vendor figures have no independent replication: Snowflake, Databricks, Feldera, Mem0, Qdrant, DBOS.
- Whether triggers inside the writer's transaction are declining overall: one dated account (Pydantic, 2026-05-05).
- No source that measures trigger cost alone was found, and nobody examined production rule engines such as Drools.
- Materialize, RisingWave, DuckDB, ClickHouse and Noria's successors were not compared in depth.
- How to show what set a reaction off with standard trace links: the page was opened, the passage was not captured.
- Behaviour on Linux and AArch64 of every option.
- Why an edit took 941 s to be learned (POAM-105 item 29).
- Several documentation pages are undated and are dated by the day they were opened.
- Not checked by the verifier: No test, build, server or benchmark was run; tests named in K4 and K8 were read only.
- Not checked by the verifier: The table's derived figures: 36 of 14,892 chunks, 16 of 6,500 links a commit, about 9 chunks a file, 20 s for 1,881 vectors, first load of about 200 s in release and 25 min in debug.
- Not checked by the verifier: The count of about seven whole-project looks for one edit.
- Not checked by the verifier: That a general view engine is excluded by the records: a search found refusals of a second query executor for GraphQL only, and no record that excludes maintained views in general.
- Not checked by the verifier: Whether the three research lenses agreed as the ranking says; their reports were not given.
- Not checked by the verifier: The H-03 live-query decision and the full text of package K4; only its row in docs/roadmap/kernel-contract.md was seen.
- Not checked by the verifier: Whether anything in an installed project creates count or materialized-view indexes by default; none was found in the attunement code, and profiles were not searched.
- Not checked by the verifier: Whether linking would be refused by its key budget on a larger project.
- Not checked by the verifier: The last 210 characters of the Snowflake paper and the last 13,800 characters of the Enzyme paper as read by the fetch tool; the cited passages were read in full.
