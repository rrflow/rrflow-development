# POAM-105 — a real project added to RRFlow gets no vectors or text index, and its indexing stops when a file is edited

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-105`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2026-12-17 with the release `rrflow.exe` of `fb19b938e`, installed and served on a full clone of this repository (3,911 tracked files, 49 MB), on Windows. The owner had asked why the product cannot be run on the RRFlow project itself.

| # | What happened | Where |
|---|---|---|
| 1 | After Parse nothing runs: no normalization, entity linking, text index, embedding, vector index or graph. The project had 0 vector collections | `EXECUTABLE_PHASES` in `rrd/engine/src/engine/attunement/evidence.rs` holds Connect, Inventory and Parse |
| 2 | Connectome cannot turn even Parse on: it passes neither `--allow-project-source-read` nor `--follow-interval-ms` when it installs | `installation_plan` in Connectome's `src-tauri/src/rrd/engram.rs` |
| 3 | One file was edited while the project was being parsed. The job stopped at 1,277 parsed files, `paused`, and did not start again. With no edit, the same build parsed all 1,595. Nothing was written to the server's output | a step that meets a changed file fails with `AttunementSourceChanged`; `recover` in `attunement/follow.rs` then left the job paused, and a later pass takes a paused job as one that needs an operator |
| 4 | The first `install plan` ended after 30 s with `deadline exceeded`. Repeated on files already read it took 6 to 7 s | the installation inventory's deadline |
| 5 | `COUNT(*)` of one table is refused once its table holds some 8,600 symbols: `exceeded key budget`, ceiling 100,000 | the versioned read counts by reading every version |
| 6 | Parsing ran at some 140 files a minute | `attunement/parse` |
| 7 | `rrflow-mcp` answered over stdio in 0.5 s with text and graph evidence, and reported `semantic` skipped: no visible vectors. It is a separate program, is not in the release folder the owner runs, has one read-only tool, and no host plugin installs it | `rrflow/mcp` |

| 8 | A project edited every 15 seconds is never learned, and before the change below neither was one edited once a minute | a step accepts its work only if nothing in the whole project changed since the plan, over several steps in a row, and each such look read every file: 14 s here |
| 9 | `rrflow stop` did not stop the engine within 60 s while it indexed | the follow pass is not asked to stop between steps |
| 10 | A status read can make a Parse batch of some 30,000 mutations lose its commit and run again | a conflict on a small control write |

**Progress, 2026-12-17, ([journal](../../evidence/change-journals/gate-d/served-project-follows-edits-20261218.md)).** The follower replaces a job the project was edited under, in the same pass, and never pauses one itself. A served engine remembers each file's digest beside its identity on disk, so a look at the project reads only what changed (2 s here). The inventory's time limit is 10 minutes, the query ceiling 1,000,000 keys, and a project that is not being learned is said on the server's output without being asked. With one edit a minute the release build kept indexing this repository. Every 15 seconds still starves it: the rule that nothing may change in the whole project has to become a rule for each file. Items 1, 2, 7, 9 and 10 are untouched.

## Impact

The product's main promise does not happen when a person adds a project. The tests passed because their projects are small and hold still.

## Owning gates

D owns attunement (D-02 to D-05), E and F the indexes it fills, H the AI client.

Roadmap owners: [Gate D](../../roadmap/rrflow-1.0/gate-d.md), [Gate E](../../roadmap/rrflow-1.0/gate-e.md), [Gate F](../../roadmap/rrflow-1.0/gate-f.md), [Gate H](../../roadmap/rrflow-1.0/gate-h.md).

## Closure evidence

The installed release build, with this repository added from Connectome and no other step:

1. every source file is parsed, linked, text-indexed and embedded, and Connectome shows the progress and the measurements;
2. files are edited, added and removed for hours meanwhile; each change is searchable afterwards and the old content is still readable at its time;
3. a failed step says so in Connectome and is tried again;
4. a subscription AI client, connected by the installed plugin, answers a question about the code from it.

## Capability run on the rrflow clone, 2026-12-19

Merged engine `dd811a34`, release build, the whole rrflow repository indexed
(1,595 files), driven through the public API by a Python client. Vectors were
made outside the engine and written in, as the owner decided that day.

Worked: declaring tables, documents, a relation and a join over it, reads at an
older valid time and an older known cursor, abort, BM25 over the project's
chunks (about 10 ms), 2,000 client-supplied vectors, exact vector search, HNSW
search (the same ten results as exact), a TurboQuant build at 4 bits (8 times
smaller) and its activation, `NEAREST` in rrflowQL, and a claim returned by
context assembly.

Found, each open under this item:

11. **Closed 2026-12-19** ([journal](../../evidence/change-journals/gate-h/writers-of-different-things-20261219.md)).
    A client could not write a relation, vector, claim, removal or table
    while the project was being indexed: only a plain document was checked by
    its own identity, and every other write needed the head. Eight attempts in
    a row were refused over about 150 seconds. Each kind is now checked by
    what it writes; on the same clone, during indexing, none was refused.
12. `transaction-preview` of one record cannot be answered on this project:
    refused at 100,000 keys, and at 900,000 keys the response is larger than
    the client accepts.
13. A vector search reads every vector in the collection whether it is exact
    or goes through HNSW: about 9,800 keys for 2,000 vectors, 51 ms against
    61 ms. The index does not yet make search cheaper as the collection grows.
14. After TurboQuant is activated the search result does not say whether the
    codes were used; the reported access path and loaded bytes are unchanged.
15. A client that is not Rust has to reproduce the commit digest by hand; the
    Python client has no function for it.
16. **Reduced 2026-12-29** (see "The files of a loaded project are linked").
    The engine writes no vectors for a project's records; only what a client
    writes exists. It now links the project's files by what they use of each
    other; it links nothing finer than a file, and nothing by a type's use.
17. **Reduced 2026-12-19** ([journal](../../evidence/change-journals/gate-d/commit-digest-once-20261219.md)).
    A commit made while the project was indexed took 9 to 13 seconds, and
    2,000 vectors took 97 seconds. Index upkeep recomputed the digest of the
    whole commit for every indexed row. Computed once, a commit during
    indexing takes 1 to 2.4 seconds, the vectors 21 seconds, and the whole
    repository is indexed in about 200 seconds. **Still open:** an indexing
    step holds the engine's one writer slot while it parses, which is the
    remaining 1 to 2 seconds, and each step sizes its batch by a trial write.
18. Context assembly returned a recorded claim in one run and not in the
    next, with the same question. Not investigated.
19. The engine's signal catalogue defines 22 metric instruments and 53 trace
    operations. No instrument is recorded anywhere, and the served engine's
    request paths record no trace: the `runtime_trace` table held 6 events
    after indexing this repository. The storage state and what each request
    read are real and readable. Planned in the
    [measurement view plan](../../roadmap/engine-measurement-view-engineering-plan.md).
20. **Reduced 2026-12-20** ([journal](../../evidence/change-journals/gate-d/upgrade-path-20261220.md)):
    `rrflow upgrade` carries an installed project to a later executable
    without moving data. **Still open:** a build that lays storage out
    differently needs a migration, and a build from before that day still
    opens a project that was upgraded. As found: an installed project is
    bound to the digest of the engine executable that installed it, and no
    upgrade path existed
    ([installed lifecycle](../../reference/deployment/installed-lifecycle.md): "This is not a
    binary-upgrade"). A newer build refuses to serve it ("project binding
    mismatch"), so every update of the engine means deleting, installing and
    indexing each project again, and losing what only the engine held: notes,
    recorded sessions, claims. Found on 2026-12-20 when a new build could not
    serve the clone the previous build had installed.
21. **Closed 2026-12-20** ([journal](../../evidence/change-journals/gate-i/host-event-submit-20261220.md)).
    Recording a prompt flight read the store's state and took the writer slot
    afterwards, so on a project being indexed it lost the cursor race in all
    three attempts. The slot is taken before the read.
22. Context assembled for a prompt ranks a directory entry of the source
    inventory first and returns the engine's own bookkeeping records among
    its items. The host-session answer leaves its own bookkeeping out; the
    ranking is unchanged.
23. **Closed 2026-12-21** ([journal](../../evidence/change-journals/gate-h/restored-indexes-20261221.md)): a restore puts the commit
    bindings back and fills each index from the restored records, a page of
    records to a transaction; run on the clone of this repository through
    backup, restore and publication. As found, while making a worker's store
    ([journal](../../evidence/change-journals/gate-h/worker-stores-20261221.md)):
    a store restored from an application backup holds its index catalogue and
    neither the indexes' contents nor the bindings that keep them at each
    commit. On the clone of this repository every write to such a store was
    refused ("index catalogue has no atomic commit-binding set"). A worker's
    store is therefore a file copy and not a restore. **Open:** the same
    restore is what `rrflow restore` publishes; whether a published restore
    of a project that has indexes takes writes was not run.
24. **Reduced 2026-12-21** ([journal](../../evidence/change-journals/gate-h/restored-indexes-20261221.md)): a restore no longer needs it.
    **Still open** for `query-index-ensure` on a large table, which stores its
    whole result as one value. As found: building an index over a table that already holds
    much data fails on that clone ("invalid WAL batch: value length exceeds
    8388608 bytes"). The indexes there were made while the tables were empty
    and kept at each commit since, so a build at this size had not run.
    **Open.**

## Development version run on a clone, 2026-12-24

Engine `88beae4d4` built in debug by `python scripts/dev/connectome_dev.py --check`, Connectome `941421fe` built as a preview app in debug, a fresh clone of this repository (4,014 tracked files), driven by [`scripts/dev/real_project/app_run.mjs`](../../../scripts/dev/real_project/app_run.mjs). Run twice, each on its own clone, on Windows.

| What | First run | Second run |
|---|---|---|
| The installation plan is shown after adding the project | 56 s | 54 s |
| Installed, served and opened ("RRD CONNECTED") | 114 s | 113 s |
| First answer to a count of files read | 254 s | 238 s |
| Files read when the run ended | not read by the script | 519 after 507 s |
| Symbols and chunks at that moment | | 22,214 and 5,097 |
| `text MATCH "attunement follow"` over the chunks | 5 rows | 5 rows, among them `rrd/engine/src/engine/attunement/follow.rs` |

Neither run waited for the whole repository: the second read about 125 files a minute and was stopped by its own limit of six minutes. After the first run the same engine served the same project from the command line and went on reading where it had stopped (615 files, then at least 1,070 six minutes later), and the text search answered in 0.06 s.

Found, each open under this item:

25. For about two minutes after a project is opened, a query on its source files is refused: "record type source-parse is not registered at this cursor". The engine is listing the project's files then, and nothing says so in the answer.
26. While the engine had read 600 and more files, Connectome's Home showed "1 records in view", "0 relations" and "0 collections". Whether another view shows the reading was not looked at in these runs.
27. Over HTTP, with the Python client's own time limit, a `COUNT(*)` of the symbols timed out at 5 s in every one of eight tries while the engine was reading, and the count of chunks in four of eight. Through the app the same counts were answered. It is the reading of every version named in item 5.

Not run: the release build, a run to the end of the repository, edits during the run, and the app built by `python scripts/dev/connectome_dev.py` without `--check`, which is not a preview build and uses a person's own `RRFlow/Connectome`.

## Home shows the reading, 2026-12-25

The same engine (`88beae4d4`, debug) under Connectome with its pull request 196 (commit `c9339446`), which adds a panel "Reading this project" to a project's Home, built as a preview app and run by the same driver on a third fresh clone for seven minutes. The driver now records what that panel says at every look.

| Seconds after start | What Home said |
|---|---|
| 134 | installed and opened |
| 154 | "Connecting to the project." "No file has been read yet." |
| 174 | "Listing the project's files." |
| 194 | "The last reading pass finished." "No file has been read yet." |
| 214 to 234 | "Connecting to the project.", then "Listing the project's files." |
| 254 | "Reading the files." 22 files read, 999 symbols found, 135 chunks to search |
| 381 | 320 files read, 12,680 symbols found, 2,703 chunks to search |
| 578 | 595 files read, 25,841 symbols found, 5,725 chunks to search |

The numbers rose at 15 of the 16 looks from 254 s on.

- **Item 25, what a person sees: repaired in Connectome 196.** Home names the step while the engine lists the files. The refusal a query gets in that time is unchanged, and the panel does not ask until the schema registry lists the file table.
- **Item 26: repaired in Connectome 196** for the reading. The card "Records & relations" still says "1 records in view": it reads the diagnostic snapshot, which Connectome caches for the whole session. Open.
- **Bearing on item 27.** The panel's numbers come from one grouped read of the per-file records (`PROJECT status, COUNT(*) AS files, SUM(symbols) AS symbols, SUM(chunks) AS chunks GROUP BY status`). Over HTTP, on the second clone with 553 files read, it answered in 0.3 to 0.4 s in three of four tries; the first try, seconds after the engine began serving, timed out at 5 s. A count of the symbol records themselves was not tried again.

Seen in this run and not seen before:

28. A fresh installation is read in two passes. The first only connects and lists the files and ends as succeeded; the second, started about 20 seconds later, connects and lists again and then reads. Between them the newest pass is "succeeded" with no file read. Why the first pass does not read was not looked into.

The development launcher gained `--preview` the same day: `python scripts/dev/connectome_dev.py --preview` opened a window titled "Connectome Preview" over the staged engine, and the newest file in the person's own `RRFlow/Connectome` was the same before and after (2026-11-22). It was run with `--connectome-target-dir connectome/src-tauri/target`; the default target directory, last built on 2026-11-22, was not built.

The engine's pointer to Connectome is not moved by this record. Still not run: the release build, a run to the end of the repository, and edits during a run.

## The whole repository, with an edit during the run, 2026-12-25

The same debug engine (`88beae4d4`) under the preview app built from Connectome `a4e6316f`, on a fourth fresh clone, for 90 minutes, with `--edit rrflow/mx/src/lib.rs`: once the first files were read the driver appended one Rust function with a name of its own to that file.

| What | Result |
|---|---|
| Installed and opened | 94 s |
| First files read | 53 at 194 s |
| The edit made | 194 s |
| The engine answers for the new function's name | 1,135 s, 941 s after the edit |
| The count of files read stops rising | 1,617 at 1,497 s, and the same at every look for the next 67 minutes |
| Chunks at the end | 14,892 |
| `text MATCH "attunement follow"` | 5 rows, among them `rrd/engine/src/engine/attunement/follow.rs` |
| A count of the symbol records at the end | refused: "RRD request timed out" |

So the engine read every source file its parse policy binds to a grammar, 1,617 of the clone's 4,017 tracked files, in about 25 minutes in debug (about 65 files a minute over the whole run), and learned an edit made while it read.

- **Item 27 is wider than recorded.** The plain count of symbol records timed out through the app too, with the engine at rest and nothing being read. The driver now also asks the grouped totals Home uses.
- **The script could not see the end.** A person moved the window from Home to the Storage view at about 300 s, so the driver, which reads Home and does not navigate, recorded where the window was and ran out its minutes. That the reading had finished is taken from the count holding for 67 minutes, not from Home's word.

Seen in this run and not seen before:

29. An edit made while the engine reads is learned only late: 941 s here. Whether the engine finishes the pass under way first, or relearns only at the next pass, was not looked into.
30. While the engine wrote, a read of the job list was refused once with "409 Conflict: storage conflict: control state changed during attunement discovery; read a new page". Connectome's Home panel keeps its last answer through such a refusal since its pull request 197. The refusal itself is unchanged.

The engine's pointer to Connectome moves to `54f9d78a` with this record: the driver reads the panel that commit has. Still not run: the release build; the launcher's default target directory.

## A loaded project given vectors from outside the engine, 2026-12-27

The owner decided on this day that the engine is model-free: embeddings are generated outside it and passed in as raw float arrays ([owner direction](../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-27-clear-the-old-builds-a-staff-only-ui-and-plugins-that-work-with-the-chat)). This is the first run of that path. The debug engine (`88beae4d4` build) served a fresh clone of this repository from the command line while it read it; [`scripts/dev/real_project/supply_vectors.py`](../../../scripts/dev/real_project/supply_vectors.py), a process outside the engine, wrote the vectors through the public operations as the project's operator.

| Step | Result |
|---|---|
| A table for the vectors and a collection of 256 dimensions, cosine | accepted by the engine |
| Float arrays written, each naming its chunk record as subject | 1,063 in a first run that the machine stopped for lack of memory, and 601 more in 325 s in a second; the first run's vectors were there when the second began |
| HNSW index built over them | 20 s; the engine reported 1,881 indexed vectors |
| One search, exactly and through the index | the index's ten nearest agree with the exact ten in 9 of 10; 447 ms through the index (`access_path: hnsw`), 930 ms exact; both return the chunk records' paths and lines |

**What the arrays were.** No embedding model was reachable on the machine, so the arrays came from a stand-in computed in the outside process: counts of hashed words. The run shows that raw float arrays are stored beside the chunk records, indexed and searched. It shows nothing about meaning, and the ten files returned for the question asked were not the right files. A run with a real embedder needs an endpoint's address and model name; the process takes both as options.

Found, each open under this item:

31. No read answers "which chunks have no vector". A join is bounded at 64 rows ("join produces more than the 64-row execution bound"), so the process reads the chunks that have a vector and walks every chunk in pages of at most 256 rows.
32. The preview of a commit answers with more than 16 MiB on a loaded project, for a schema change and for a commit of 64 vectors alike. No client of the engine accepts a response that large, so the commit's digest cannot be taken from a preview; the process computes it itself, writing each value as the engine writes a 32-bit float.
33. Writing is slow: 601 vectors in 325 s while the engine was also reading the project. There is no bulk path; a commit is bounded by the 1 MiB request limit.
34. The index reported 1,881 vectors where the process counted 1,063 present plus 601 written, 1,664. Not explained.
35. Read from the source and not run: a chunk that is re-parsed is retired and its vector is not; and the index is built only when asked, by reading every vector.
36. A filter or a count over the links is refused once there are more than about 5,500: the query copies every relation first and asks for 12,000 bytes each (`Arrow snapshot requires 78228000 bytes, query memory budget allows 67108864` at about 6,500 links). The links are read by graph traversal, which is not affected. Same cause as the count of symbols of 2026-12-29.
37. Parse records calls and implementations as references, not the use of a type. So a file of types that others only name, never call, is linked to nothing: `rrd/contract/src/memory.rs` has no link in either direction.
38. A name that two files of one language define joins neither. Which of the two is meant needs the imports of the file that refers to it, which Parse does not record.
39. Committing a batch of link changes holds the writer for seconds on a debug build: up to 15 seconds for 2,000. The batch is 500 since; the hold at 500 was not measured.
40. A step that fails is replaced by a successor job and the failed job is left in `cancel_requested`. About a dozen such jobs were left in one scratch store by a step that failed at every pass (the Parse fault below, now fixed). Nothing removes them and nothing says so in Connectome.
41. A change to how a step derives its records does not run the step again on a project whose files did not change: the plan is the same. Seen when the linking rule was tightened; an edit to one file was needed to re-link. A capability's version is part of a derived step's digest and would do it; it was not raised, because the earlier rule never left this machine.
42. `engine::tests::serving::a_requester_waiting_on_a_stale_record_never_sees_the_project_unserved` failed once in seven runs on Windows, in a full parallel run, with "a look found no serving record during replacement". It passed six of six alone. Not examined: either the test's timing or a moment in the replacement of a serving record when none is there.

Not run: a real embedder; the whole repository; a filter on the chunk's columns together with the vector search; anything through Connectome.

## A write waits behind the reading, 2026-12-29

`scripts/dev/real_project/store_proof.py` was run against the debug build at `93ba15cc8` serving a fresh clone of this repository (4,101 files), about 25 seconds after the engine began listening and while it read the project. Reads answered in 10 to 20 ms. Writes waited: one memory saved in 656 ms and the next in 5,059 ms, and a table with one row was refused with `deadline exceeded` after 33 seconds. The reading itself stored about 95 files a minute. So a person or an AI client that writes while a project is being read waits behind the reading, and can be refused. Run again after the reading had finished (1,654 files), the same writes took 18 ms and 156 ms. Two more faults showed on the loaded project: a count of symbols was refused after 44 seconds because the query copies every record before counting (`Arrow snapshot requires 803527968 bytes, query memory budget allows 67108864`; chunks, 144 MB), which is the cause of the count that timed out on 2026-12-25; and finding one memory by its own word took 4.9 seconds, against 17 ms before the project's text was stored. The steps and times are in [the session record](../../../.ai/sessions/2026-12-29-engine-seen-storing.md).

## What holds the writer during the reading, 2026-12-29

The engine now records how long each kind of work holds the one writer slot (`metrics-read`, `writer_slot.holders`). On a fresh clone of this repository (debug build, Windows), in the first 132 seconds of the reading: 46 writers were given the slot and waited 136 seconds between them, the longest 25 seconds. `AttunementCommand`, the command that advances the reading (`rrd/engine/src/engine/attunement/control.rs`), held the slot 14 times for 116 seconds in all: 8.3 seconds each on average, 28 at the longest. `AttunementReplanPreview` held it once for 6 seconds. A memory save held it six times for 28 ms in all. So the write wait is not many writers: it is one kind of work holding the slot across work that is not a write. Not fixed here.

## The reading gives the writer back while it reads, 2026-12-29

An Inventory or Parse Step now walks, hashes, reads and parses files with no writer held, and takes the writer to prepare its tables and to commit; Start and Resume observe the source before taking it. What a Step read is checked again under the writer, and the commit still refuses a job that changed. On a fresh clone of this repository (debug build, Windows) the reading held the writer 74 of 169 seconds where it had held it 122 of 132, and 10 of 16 memories saved during the reading were answered in under 60 ms where 1 of 6 had been. The gap is narrower, not closed: one write still waited 18.6 seconds. What holds the writer now is committing: publishing the Inventory, 19.9 seconds at the longest, which includes a second walk of the project's files made just before the commit, and a batch of parsed files, 8.1 seconds at the longest. No release build was measured, and nothing yet measures the parts of a commit. The record is [the session record](../../../.ai/sessions/2026-12-29-reading-off-the-writer.md).

## The files of a loaded project are linked, 2026-12-29

The contract named eleven steps for loading a project and three had code. The fourth, EntityLink, now runs after Parse (`rrd/engine/src/engine/attunement/link.rs`): a file that refers to a name exactly one other file of its language defines gets a `source-uses` relation to that file, with how many names, how many uses and a sample. A link is written or retired at the time of its Step, so earlier links stay readable at their time, and a file that leaves takes its links along in the same commit.

On a fresh clone of this repository (1,659 parsed files, debug build, Windows) the load ran through all four steps. About 6,500 links are stored: the count itself is refused (item 36), and the number is the refusal's bytes divided by its 12,000 a link. By traversal, `rrd/engine/src/engine/transaction_admission.rs` is used by 25 files and uses 6, answered in about 70 ms for both directions; `rrd/engine/src/engine/memory.rs` uses 10. An edit to one file led the follower to a successor job that re-linked and succeeded.

Three faults were found by that run and corrected before this record: links across languages through a shared name (551 pairs, retired by the next pass once names joined within one language); a name defined in several files joined to each (one file "used" 41 others; now one definer or none); and a fault already in Parse, which asked the store to measure an empty commit whenever a job had nothing left to parse, failed, and was replaced at every pass. The last has a test that fails without the correction.

Not done: items 36 to 42 above. Nothing in Connectome shows the links by name. Seven of the eleven steps still have no code. The record is [the session record](../../../.ai/sessions/2026-12-29-files-linked.md).

## Statements about the newest state read pages, 2027-01-01

A statement over one record or relation table as it is now is evaluated while the table's current copies are read, one key a row, and each commit keeps the table's number of rows. [The change](../../evidence/change-journals/gate-f/statements-read-current-rows-20270101.md) holds the measurements.

- **Items 5 and 27, and item 36 for filters and counts: repaired in the engine.** A count is the number commits keep; a filter, a sort or a group reads each row once, in pages, instead of copying every version first. A join over links is unchanged.
- **Item 26: the engine's half.** The schema read gives each table's rows, its bytes and the time from which the number holds. Home shows them when Connectome takes this contract.
- **Item 24: open.** An index over a scalar or text field that loading makes is kept at commit and stores no copy. One asked for through the public operation still stores its whole result as one value.

Found while this was built, and not repaired:

43. A commit to a table with a unique property reads that whole table, each time (`rrflow/kv/src/access/semantic_commit/constraints.rs`).
44. The evidence of an answer (keys examined, versions selected, rows read) tells a caller whose grant shows it only some rows how large the table is. The plan and the refusals no longer do.
45. Ensuring a materialized index at a new valid time builds it again from the table.
