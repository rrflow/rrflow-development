# Plan: memories, tables and their vectors, in pure Rust

**Status:** proposed; the owner set its order and closed two of its questions on 2026-12-27. Since 2027-01-01 its part 4, tables, is carried by package 4 of [the baseline plan](../../../plans/project-baseline.md), whose order holds where the two differ
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb/plan/memories-tables-vectors-pure-rust`
**Owner:** the order of work, and the proof of each step, for saved memories, tables with columns and rows, rows that work with the vector store, and a storage and query build with no C

## What you asked

> I need to have the plans to have pure rust where i can have memories saved, columns and rows for my db to then work with vectorDB if research is lost or not clearly found it needs to be deep researched and planned out with strict practices

([owner direction](../../../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-26-sqlite-functionality-natively-in-rust-in-rrflowdb), 2026-12-26.)

## What this plan stands on

| Source | What it gave | How far to trust it |
|---|---|---|
| Three read-only searches of this repository at `d33e58cc6`, 2026-12-26 | what the code has today, with file and line | read from source by delegated readers; nothing was run. Two findings were checked again by the session: `ring` in rrflowLSM, and which feature brings the C compressor |
| [The research record](../research/memories-tables-vectors-architecture-research.md), 2026-12-26 | what primary sources say on the five subjects | read through a summarising fetcher; each subject lists what was not verified |
| The repository's earlier records | the storage design of September, [ADR-0008](../../../decisions/0008-project-context-store-and-application-database.md), [the data-separation research](../research/project-data-separation-architecture-research.md) | the storage research is three months old; ADR-0008 is accepted and not built |

## Where things stand

| You asked for | In the code today | Missing |
|---|---|---|
| Memories saved | since 2026-12-27: `memory-save`, `memory-list`, `memory-read` and `memory-close`, the same four as MCP tools, a new memory replacing an old one in one commit, and a saved memory found by its words through `context-assemble` ([server reference](../../../../docs/reference/protocol/server.md#memories)). What the code calls a memory engram stores an identity, not a fact | recall by meaning (a memory has no vector yet); links from a memory to what it came from, checked for staleness (its source is one line of text today); a log of use |
| Columns and rows | tables with typed columns, required and unique markers and value checks; rows written through the transaction operations | a declared key; defaults; date and time, float and bytes columns; uniqueness without scanning the table; a statement in rrflowQL that writes a row |
| Rows that work with the vector store | a row and its vector commit together, both or neither; exact and HNSW search exist | a declared link from a table to its vectors; a vector made or refreshed when the row changes; a row's vectors retired with it; one query that filters a table's columns and ranks by vector |
| Pure Rust | the stores are written in Rust | rrflowLSM links C through `ring`; the query path links two C compressors and a stack library; nothing checks the claim |

## The rules every step keeps

These are the "strict practices", from the research record's last subject and from [ADR-0012](../../../decisions/0012-ci-proves-the-end-result.md):

1. **A step is one subject, whole, in one pull request**, with what uses it.
2. **A failing test on the real path comes first**: through the installed engine's operations, not a function called from a test.
3. **Every write a step adds is crash-tested**: stopped at each I/O, reopened, and found fully there or fully absent.
4. **Every claim about isolation names its case** (the ten scripted anomaly cases) and is run with two sessions.
5. **A result is checked against something outside the engine**: a model kept in memory for rows, exact search for vectors, the project's own files for memories.
6. **Fast checks gate the merge; heavy ones run when a person starts them**, and a pull request that claims an outcome says which run proved it.
7. **No new C**: a step that adds a dependency shows it builds nothing native.
8. **What was not run is said**, in the pull request.

## The work, in the order proposed

### 1. Memories you can save and find (first, because the parts exist)

| Step | What it adds | Proven by |
|---|---|---|
| 1.1 **done 2026-12-27** | A memory as a record of its own: the text as written, its kind, its scope, who wrote it, what it came from, when it became true and when it was recorded, and what it replaces. Operations to save, list, read and close one. A closed memory keeps its end time and stays readable | save in one session, stop the engine, start it, recall in another; close one and see the newer one returned first |
| 1.2 **done 2026-12-27** | The same four as MCP tools, so any AI client that speaks MCP can save and recall | an MCP client saves, a second client recalls |
| 1.3 | Recall by meaning as well as by words, once step 3.2 gives a memory a vector | the same memory found by a question that shares no word with it |
| 1.4 | Links to what a memory came from (a file, a record, a session), checked before the memory is used; a stale link is shown, not hidden | edit the file a memory cites; the memory is returned marked stale |
| 1.5 | A log of use, apart from the memory: retrieved, confirmed, refuted. Expiry is an operator setting, off by default | the log after a recall; expiry on, a memory nobody confirmed is closed, not deleted |

The research says: keep the source text as the stored value and add extracted facts as extra search keys; close a contradicted fact and keep it; no independent measurement shows that decay improves answers. So 1.5 records use and leaves forgetting off.

### 2. Storage and query with no C

| Step | What it changes | Proven by |
|---|---|---|
| 2.1 | rrflowLSM's checksums and random bytes move from `ring` to a hashing library and an operating-system random source written in Rust. SHA-256 stays SHA-256, so files on disk do not change | a store written before the change opens after it; the storage suite; `cargo tree` for rrflowLSM, rrflowKV, rrflowTX, rrflowDB shows nothing that builds C |
| 2.2 | The query path stops pulling the two C compressors and the stack library: one library's default features are switched off, and deep statements are refused by a depth limit instead | the query suite; a statement nested past the limit is refused with an error, not a crash |
| 2.3 | A check that fails the build when a storage or query crate gains a native dependency | the check fails on a branch that adds one |
| 2.4 | Cold files (rrflowCLD) are written with a C compressor today. Decided separately: see the questions below | |

Outside "storage and query", and left as they are unless you say otherwise: TLS, the runtime for stored functions, and the source-code parsers. The research found no replacement for any of the three without a real loss.

### 3. Tables whose rows carry vectors

| Step | What it adds | Proven by |
|---|---|---|
| 3.1 | A table may declare a field as embedded: which text it is made from and which collection holds it. Retiring a row retires its vectors | retire a row; its vectors are gone from search at the same read point |
| 3.2 | A changed row owes a vector. The debt is recorded with the row in the same commit and paid in the background; how many are owed is visible. Until it is paid, the old vector is marked stale | change a row's text, stop the engine before the vector is made, start it: the debt is still there and is paid |
| 3.3 | One query that starts from a table, filters its columns, ranks by vector and returns the rows. It estimates how many rows pass the filter: few, and it measures them exactly; many, and it uses the index. It never returns fewer rows than asked for without saying so | against exact search on the same rows, for a filter that passes few rows and one that passes most |
| 3.4 | The retrieval that fuses text and vector results, which is built and which no client can reach, becomes an operation | through the installed engine |

Vectors come from outside the engine, always (owner, 2026-12-27).

### 4. Tables that are tables

| Step | What it adds | Proven by |
|---|---|---|
| 4.1 | A declared key, of one or more columns, and uniqueness checked by one read of the key instead of a scan of the table | two sessions insert the same key: one is refused; a table of a million rows inserts as fast as a table of ten |
| 4.2 | Column types an application needs: date, time and timestamp, float, bytes. Defaults. One written rule for what an absent column means | each type written and read back exactly, through a restart |
| 4.3 | Statements in rrflowQL that insert, change and remove rows, lowering to the mutations that exist | each against the in-memory model, and crash-tested |
| 4.4 | A column added or dropped without rewriting the rows | add a column to a table of a million rows in constant time; old rows read with the default |

## What I need from you

1. ~~The order.~~ **Answered 2026-12-27:** a large project loaded with vectors for its content comes before everything here. Part 3 is first, and its steps 3.1 and 3.2 change: the engine does not make a vector; it records that a row has none, and takes the float array from outside.
2. **What "pure Rust" covers.** You said on 2026-12-21 it is for the database's storage and query code. Two edges: does Rust code that uses the processor's own instructions count as pure (the hashing library does this for speed), and are cold files part of storage?
3. **Cold files.** They are compressed with a C library. The pure-Rust version of the same compressor reads at 1.4 to 3.5 times slower and its author says its writer does not match the C one. The other route is a different compressor that is pure Rust. Which matters more: the same format, or no C?
4. ~~Vectors made inside the engine.~~ **Answered 2026-12-27: never.** The engine is model-free; embeddings are generated outside it and passed in as raw float arrays ([owner direction](../../../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-27-clear-the-old-builds-a-staff-only-ui-and-plugins-that-work-with-the-chat)).

## What is not known

- No current measurement compares a B-tree with a write-ahead log against a log-structured store for an embedded database. The plan keeps the store that exists.
- No independent evidence on how to fuse text and vector results; the two vendors read disagree on the default.
- The public memory benchmarks are unreliable as an acceptance bar, so step 1 is proven by its own cases, not by a score.
- The checklist of 2026-12-19 records that every vector search read every vector. The search of 2026-12-26 found a path in the code that avoids this; it was read, not run.
- Every item in the research record's "unverified, unread or disputed" sections.
