# Plan: the running engine answers at the size of a real project

**State:** package 1 started 2027-01-01, third version. The first version was audited by five specialists, who blocked parts of every package; the new design of package 1 was audited again by two, who blocked ten points of it. Section 9 says what changed. Since the evening of 2027-01-01 this package is the first of [the baseline](project-baseline.md), which owns the order: loading, vectors and tables come between package 1 and packages 2 and 4 here, and package 3, every text file, is done by loading. Two points of it are [questions for the owner](../questions/2027-01-01-answers-about-the-newest-state.md).

**Built from:** the engine served on this checkout since 13:52 that day (1,685 files, 74,493 symbols, 15,057 chunks) and what it refused; the code named below, read at `ca4d2f5dd`; the checked research run on reads beside a writing engine (`wf_65333a23-cbd`); five audits.

**Serves:** F-01, and parts of F-02 and F-04, in [Gate F](../../docs/roadmap/rrflow-1.0/gate-f.md); lines 104 (retrieval work proportional to selected data) and 106 (bounded budget, streamed rows) of [the dependency spine](../../docs/roadmap/rrflow-1.0/executable-dependency-spine.md), E-01, E-03 and E-05 in [Gate E](../../docs/roadmap/rrflow-1.0/gate-e.md), H-01 in [Gate H](../../docs/roadmap/rrflow-1.0/gate-h.md), and part of K4 in [the kernel contract](../../docs/roadmap/kernel-contract.md), which carries the former joins plan's J6.

**Open gaps:** closes items 5, 26, 27, 30 and 36 of [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md) and the bookkeeping half of its item 22; reduces [POAM-004](../../docs/poam/rrflow-1.0-alpha/poam-004.md), [POAM-029](../../docs/poam/rrflow-1.0-alpha/poam-029.md) and [POAM-075](../../docs/poam/rrflow-1.0-alpha/poam-075.md). Faults found while it was made that no record held yet are entered in the POA&M by package 1.

## 1. What this delivers

| A person or an AI session | Today on this repository | After | Package |
|---|---|---|---|
| asks for five rows of a table | reads the whole table first, twice: 0.2 to 2.5 s, symbols refused after 6 s | reads what the five rows need | 1 |
| filters, sorts, groups or counts a table | refused above some 5,500 to 8,600 rows | answered while the table is read, up to the key budget; an unfiltered count at once | 1 |
| asks at a time one millisecond behind the newest row | the index is dropped and the whole table read: refused after 4 s | the same answer as before, from the index or the current rows | 1 |
| opens Home | "holds no records yet" while 74,493 symbols are stored | the tables and their rows | 1, 4 |
| sends a prompt from a hooked AI session | the context is refused (429 after 1.3 s), so the session gets nothing | the context, from the indexes, with what was searched and what was not | 2 |
| asks about a document, a setting or a web file | not stored: only Rust, Python and Go are read | every text file the project follows is read and searchable | 3 |
| opens Engine, Storage, Models or Records while the engine writes | 409 after 19 s, or no answer in 25 s, and 1.3 GB more memory | each screen reads what it shows | 4 |
| brings the app's window back, or the engine moves to another port | the app stays frozen; it keeps asking the old address | it reads again; it follows the engine | 4 |

## 2. Facts the design rests on

Read in the code or measured on the served engine.

| Fact | | Where |
|---|---|---|
| 1 | A statement over a table reads every version of every row before it has a plan, and reads them again to run it. About 6 keys a row, each with a proof. `LIMIT`, filters, sorting and counting come afterwards. | `rrflow/ql/src/pipeline.rs`, `catalog.rs`, `execute/read_path.rs` |
| 2 | Each commit also writes the newest copy of every record and relation under one key, and deletes it when the row is retired. No statement reads these copies. | `rrflow/kv/src/access/semantic_commit/effects.rs:32-70,167-188` |
| 3 | The key order of those copies is the order in which an answer without `ORDER BY` returns its rows, because an identifier holds only lowercase letters, digits, `-`, `_` and `.`. | `rrflow/core/src/ident.rs:21-33` |
| 4 | A statement can filter, condition and sort only by fields with a declared type, and each copy fits the newest declared types: a schema change checks every one. So their column types can be fixed before the first page is read. An expression, a total or a group may read a field without a type; then they cannot. | `rrflow/ql/src/plan/fields.rs:134`, `plan/binding.rs`, `rrflow/kv/src/access/semantic_commit/constraints.rs` |
| 5 | An index answers only at the newest commit and only from the time of its newest change on. Binding, lookup and reading are separate transactions: one commit in between, or a time slightly behind, and the whole table is read without a word. | `rrflow/kv/src/repository/runtime/indexes.rs`, `execute/read_path.rs:192-262` |
| 6 | A snapshot store keeps one state for any number of reads, on any repository. Its only user is the backup. Each of its reads still takes the store's shared lock, which a commit holds alone while it writes; a snapshot counts against the 64 open transactions and keeps old versions from being compacted. | `rrflow/kv/src/snapshot.rs`, `rrflow/kv/src/hot/transaction.rs`, `rrflow/lsm/src/transaction.rs` |
| 7 | A record that is put and retired in the same commit leaves no trace in the indexes, so an index answers a time in between as if the record had never been. A record with an end switches its table's text index off for good; rolling back writes such records. A scalar index made over a table with a history keeps no time at all and answers earlier times from the newest rows. | `rrflow/kv/src/access/index/{lookup,backfill}.rs`, `lexical_index.rs:53-83`, `rrd/engine/src/engine/rollback.rs:135-176` |
| 8 | A materialized index is chosen only when its cursor equals the table's last change. That cursor is found by reading the whole table. | `plan/planner.rs`, `catalog.rs` |
| 9 | One context request reads every relation, vector, event, series value, geo value, object and claim, and every record of a table without an index. Events, series, geo values and objects are not used. | `rrd/engine/src/engine/context/assemble.rs:67-80` |
| 10 | A table whose only indexes are scalar is left out of the context's search in silence. | `context/lexical.rs:90-108` |
| 11 | A text search reads the terms in alphabetical order and refuses at the first whose postings do not fit. | `lexical_index.rs:340-380` |
| 12 | A closed memory is still given to a prompt, and it is dropped only after the best eight were chosen; so are the session's own records. | `rrd/engine/src/engine/memory.rs:588-606`, `host_session.rs:79-125,143` |
| 13 | A host event and a flight launch assemble context without asking whether the caller may read memories. | `host_session.rs:225-248`, `flight/launch.rs:54-62,146` |
| 14 | The combined diagnostic read needs the control journal to stand still while it replays all history, and every request writes to that journal. Twelve calls in sixteen files of Connectome use it, three of them every 5 seconds. | `diagnostic/assemble.rs`, `diagnostic/graph.rs:65-92`, `connectome/src-tauri/src/rrd/client.rs:873-904` |
| 15 | Parsing knows Go, Python and Rust. This repository has 1,643 Markdown, 607 JSON and 69 TOML files and more. | `rrflow/attunement/src/parse.rs` |
| 16 | A window that is restored without getting the focus stays hidden to the app. The app's open project takes its address only from the project list. | `connectome/src/platform/desktop/window-visibility.ts`, `src/project/use-reconnect.ts` |

## 3. Package 1: a table is evaluated while it is read

Outcome OBJ-05; roadmap row [F-01](../../docs/roadmap/rrflow-1.0/gate-f.md), whose streaming table provider this builds for record tables and relation kinds. OBJ-04, one commit for all of a table's state, is preserved. One pull request in the engine, then one in Connectome that moves its pin and shows the rows.

### 3.1 Decisions, each with its default

| Decision | Question | Chosen | Why, and what would change it |
|---|---|---|---|
| 1 | What does a statement about the newest state read? | The current copies, in pages, in key order. The evaluator takes a page when it needs one, and reading stops when it has its rows. | One key a row instead of six and a proof; nothing new has to be stored for it. |
| 2 | Who evaluates? | The evaluator that exists. Its input becomes either rows gathered in memory or a stream of pages; filter, comparison, sorting and totals stay one implementation. Pages are streamed when every field the statement reads for filter, order, key or total has a declared type. Otherwise, and for a `MATCH` whose index does not hold, the current rows are gathered within the memory budget and take today's path. | A second evaluator would be a second meaning of every comparison. Without declared types the column types are known only when the last row was seen. |
| 3 | What proves an answer? | Every returned row is read again as its newest version with its proof, and refused as an integrity error when the copy differs from it. That proves each returned row, not that none was left out. A pass over a whole table compares the number and the bytes of the copies it met with what the commits kept. Totals and the unfiltered count rest on that, and the plan says so for each. `rrflow verify --level full` counts every table again from its versions. | Proving each row behind a total costs what made it impossible. **What a total must prove is [the owner's question 1](../questions/2027-01-01-answers-about-the-newest-state.md); the work goes on with its option A.** |
| 4 | When is that path allowed? | At the newest commit, for one record table or relation kind or a range of its identifiers, without join, traversal or `NEAREST`. And from the table's newest retirement on, because a retired row's copy is gone at once. | A row whose copy starts later than the asked time is looked up in its history, so one record dated in the future does not switch the path off. Many of them cost one history each: a time just before a commit of 20,000 rows costs what it costs today. |
| 5 | What does a commit keep for each table? | `rows` (copies without an end), `copies`, `bytes`; `newest_start`, `newest_end`, `newest_retirement`; `changed_at`, the cursor of the last change. Three rules follow. Copies are complete from `newest_retirement` on. A scalar index, whose entries carry their interval, holds from the later of start and retirement on. `rows` and a text index hold from the latest of the three on. | One time for all of them would switch scalar indexes off for a table whose rows all end in the future. Each time is an upper bound: a row dated far ahead by mistake and then corrected leaves it too high, which costs speed and never an answer, until a repair writes the recount back. |
| 6 | Where is the path chosen? | While binding, in the same snapshot, from the table's kept times. An index keeps no time of its own any more. What was planned is what runs: when it cannot, the statement fails as a conflict or an integrity error, and no other path is taken. | K4: every answer names its path and the rejected ones. Two of today's faults are in the index's own time (fact 7). |
| 7 | How does one statement stay at one state? | The pipeline is made from a snapshot and takes its read stamp from it; subqueries and stored functions read there too. A traced statement and an index build hold two handles: the snapshot they read and the store they write. | Fact 6. It holds one of 64 transactions for as long as a long read holds one today. |
| 8 | What is the newest state in the language? | `AT VALID NOW KNOWN HEAD`. `NOW` is the engine's clock, read after the snapshot and given to the pipeline as a value; it is one moment for the statement and its subqueries, and the answer and its trace carry it. A live query refuses it until its poll carries the time of its last answer: with two moments a row that became valid in between is never reported. GraphQL and index definitions take a number, as today. | A client's clock is always a little behind. **Whether the clause may be left out is [the owner's question 2](../questions/2027-01-01-answers-about-the-newest-state.md).** |
| 9 | What about a statement that must read every copy of a table that the key budget cannot hold? | It is refused before it reads, when the copies and two keys for each row it can return exceed the budget, and says which statement would not need it: a filter on an indexed field, a `LIMIT` without `ORDER BY`, or a larger budget. It does not give the number. | Today it is refused after seconds. The number would tell a caller with a row policy what it may not see. |
| 10 | Stores made before? | The format number goes from `RRKV0001` to `RRKV0002`. An older store is refused with the sentence that an earlier build made it; a later one as today. | Pre-release rule: no conversion. Making it again loses what sessions wrote into it, a worker's commits that were not folded, and the use of its physical backups, so the sentence and the guide say that first. |
| 11 | What does creating an index read? | The schema and the kept times of its table, not every version of it. | Otherwise decision 9's advice cannot be followed on the table that needs it. |

Measured afterwards, not promised: one key a row means that some 100,000 rows fit the default budget.

### 3.2 Parts

| Part | Change |
|---|---|
| `rrflow/kv/src/access/table_statistics.rs` (new), `access.rs`, `lib.rs` | `TableStatistics` and its three rules; the net change of each record and relation in a commit; the recount from versions |
| `rrflow/kv/src/access/semantic_commit/{plan,effects}.rs`, `access/index/{effects,backfill}.rs` | the one place that writes them, so a restore, a replay and a folded worker store get them too; each current copy is read once for the statistics, the index effects and the adjacency |
| `rrflow/kv/src/keyspaces.rs`, `keyspaces/{space,runtime}.rs`, `key_codec.rs`, `error.rs`, `hot/{store,inspection,codec,commit}.rs` | the key space (family Current, subspace 0x06), the format number, one typed error for an older store |
| `rrflow/kv/src/access/lexical_index.rs`, `access/index/lookup.rs`, `repository/runtime/indexes.rs` | fact 7: the index's own time goes; a version with an end has no postings |
| `rrflow/kv/src/access/versioned_read.rs`, `versioned_read/{current,types,ranges,reads,validation}.rs` (`current` new) | pages of current copies under one stamp and budget; one identity's newest version through its copy, its history when the copy starts later; their access paths |
| `rrflow/kv/src/repository/runtime.rs`, `repository/runtime/current.rs` (new) | both reads and the statistics of a table |
| `rrflow/kv/src/snapshot.rs` | its errors speak of a read-only snapshot, not of a backup |
| `rrflow/arrow/src/batch.rs` | a batch from rows under a schema fixed beforehand from declared types |
| `rrflow/core/src/result_identity.rs` | reads an identity back from its text, so that a returned row can be read again by it |
| `rrflow/ql/src/plan/fields.rs` | a declared property named like a built-in column takes the built-in's type, as its value already does |
| `rrflow/ql/src/syntax/{ast,parser}.rs`, `plan/sources.rs` | decision 8 |
| `rrflow/ql/src/{catalog,pipeline}.rs`, `plan.rs`, `plan/binding.rs`, `plan/current_rows.rs` (new), `plan/{planner,types}.rs` | decisions 4, 6 and 9; the operators `CurrentRowsRead` and `TableStatisticsRead`, each with its own value for what authenticates it; an index hit is read as its newest version. `BoundCommitIndex.holds` says from which time an index answers; `Error::Conflict` is what a plan gets that the store has moved past |
| `rrflow/ql/src/execute.rs`, `execute/{current_rows,config,answer,artifact}.rs` (new), `execute/evidence.rs` (moved from `pipeline/`), `execute/{run,read_path,rows}.rs` | the admitted operator sequences; the pass over the pages, then the returned rows page by page until the row or byte limit is reached; one function that builds a row of each family; the smallest and largest page |
| `rrflow/ql/src/fusion/stream.rs` (new), `fusion.rs` | `RrflowKvTableProvider`: it owns one end of a channel and asks for each page, and the reader answers beside it in the same wait, so nothing is read ahead; the reader's own error passes through; the order by identifier is declared, so that nothing is sorted that is sorted. The first page is as wide as the rows wanted. A computed column that only the projection needs is evaluated for the returned rows alone |
| `rrflow/ql/src/live.rs`, `index/{repository,validation}.rs`, `rrd/engine/src/engine/{query,data,retrieval}.rs`, `query/index.rs`, `retrieval_query/stages.rs`, `attunement/parse/records/mutations.rs`, `runtime/query/execution.rs`, `runtime/query/attributes.rs`, `engine/clock.rs` | every caller runs on a snapshot; `statement_time` gives the one moment of a statement. A live poll takes its own snapshot for the catalogue and both sides of the difference. Decision 11 holds for the index that loading makes (`capture_for_index`); the public operation still stores a copy of the table (POAM-105, item 24) |
| `rrflow/kv/src/access/versioned_read/reads.rs` | `read_versioned_with_tables`: a read over versions that also returns the kept times of its tables, for the callers that choose an index |
| `rrd/engine/src/engine/installation/{open,records}.rs`, `rrflow/cli/src/{command,installed}.rs` | `verify --level full` (`verify_installed`): it opens the store as serving does, counts every table again and names each that differs |
| `rrd/engine/src/engine/data.rs`, `rrd/contract/src/{read,operation_reference}.rs`, `rrd/engine/src/runtime/read_evidence.rs` | the schema read, which needs the right to read diagnostics, gives each table's rows and the time from which the number holds; the new access paths in the same order in both enums |
| generated, with their commands | `refresh_contract.py`; `cargo run --locked -p rrd-engine --example refresh_sdk_installation_identity`; the query goldens with `RRFLOW_UPDATE_GOLDENS=1`; `render_navigation.py`; `check_code_shape.py --tighten` |
| by hand | the fixtures `rrflow/kv/fixtures/rrflow-kv-{key-codec,direct-version-keys,store-layout}-v1.hex` and `rrd/contract/fixtures/{read-evidence,public-contract}-v1.json`; the literals in `rrflow/kv/{src/key_codec/tests.rs,tests/key_codec.rs}` and `rrflow/ds/tests/openraft_storage.rs`; `capability-coverage.json` |
| `docs/` | every line that says present state is read from proven versions only: C-04, `README.md:334,347-348`, `engine-data-flow.md:124-127,165-177`, `schema-catalogue.md:56-59`, `public-contract.md:236`; the grammar in `rrflowql.md` and `multi-model.md`; the store format; the state text of OBJ-05, POAM-004, -029, -075, -105 |
| Connectome | the pinned contract; the language's word list; `Date.now()` in statements becomes `NOW`, except in live queries; Home and the table list show the rows |

An undeclared property of a row that is not returned no longer appears as an empty column of the rows that are. An index read behaves that way today.

### 3.3 Failing tests first

On today's code each of these fails or is refused. Every case of the store and of the language runs on the memory store and on the file store.

| File and command | Cases |
|---|---|
| `rrflow/kv/tests/table_statistics.rs`, `cargo test -p rrflow-kv --test table_statistics` | 1. After each of these the kept numbers equal the recount, and the kept times are not lower than its times: inserts, replacements, back-dated replacements, retirements, a second retirement, a retirement dated in the future, a put and its retirement in one commit in both orders, rows with an end, rows dated in the future, a relation removed with its endpoint, a reopened store, a restored store. 2. A row dated far ahead and then corrected: the recount gives the smaller time. 3. A new index over replaced and retired rows answers only from the time that holds, also after a restore. 4. A put and its retirement in one commit: an index does not answer a time in between. 5. One row with an end does not switch the text index off after its end. |
| `rrflow/kv/tests/current_rows.rs`, `--test current_rows` | 6. Pages in key order from any identifier, stopped after any page, counted in keys. 7. A record with 1,000 versions costs as many keys as one with two. 8. A copy that starts later than the asked time is answered from its history. 9. A copy altered in the store is refused when it is returned, and a pass over the whole table notices a copy that is missing or longer. |
| `rrflow/kv/src/hot/tests.rs` (existing) | 10. The new space in the commit that is cut off at every boundary of the log. 11. A store of the earlier format is refused with the sentence, an unknown later one as today. |
| `rrflow/ql/tests/current_rows.rs`, `cargo test -p rrflow-ql --test current_rows` | 12. Over 20,000 rows with two versions each: `LIMIT 5`; a filter that only the last row satisfies, with a budget of 21,000 keys; the same with `LIMIT 1` and a row at the front, where at most two pages are read; `ORDER BY` a declared field `LIMIT 5`; `id > "x" LIMIT 5` from the middle; `COUNT(*)`; `COUNT(*)` with a filter; `GROUP BY` with totals. Keys read are asserted, not only the rows. 13. The same statements, by this path and by the versions, give the same rows at every time named in the commits and one before and after it. 14. A declared property named `id`. 15. `coalesce` and `GROUP BY` over an undeclared property. 16. `MATCH` one millisecond before the newest row. 17. One `NOW` across a subquery; `NOW` refused in a live query. 18. A materialized index that is fresh is chosen, also with `NOW`; one that is not is refused; neither reads the table. 19. `ORDER BY` without `LIMIT` over more rows than the budget holds is refused before a key of the table is read. |
| `rrd/engine/src/engine/tests/`, `cargo test -p rrd-engine --lib` | 20. A caller with a row policy counts, groups and explains, directly and in a subquery: the answer comes from the rows it may read, and no reason, refusal or plan names a number or a time of the table. 21. 200 statements while another thread commits without pause: each answers from the path it planned. 22. A traced statement over the copies. 23. Creating an index on 20,000 rows as loading does, in fewer than 64 keys. |
| `rrflow/cli/tests/installed_lifecycle/` | 24. `verify --level full` passes on a used store and names the table whose kept numbers were altered. |

The tests that pin today's path are changed with the path they describe: `rrflow/ql/tests/{query,commit_index_read,index_catalogue}.rs`, `rrd/engine/tests/runtime_query_trace.rs`, `rrd/engine/src/engine/tests/{data_crud,attunement/parse_step}.rs`, `rrd/contract/tests/public_contract/engram_and_query.rs`, `rrd/server/tests/http_process/{daemon,query_and_changefeed,data_transaction}.rs`, `rrd/client/tests/real_server/{main,negotiation}.rs`.

### 3.4 Not in package 1

Joins, traversals, events, series, geo values, vectors and claims read as today. So does a live query's earlier side, so a live query over a large table stays refused. Three faults found on the way are entered in the [POA&M](../../docs/poam/rrflow-1.0-alpha.md) and not repaired here: a commit to a table with a unique property reads that whole table; the evidence of an answer (keys, versions, input rows) tells a caller with a row policy how large the table is, which package 2 repairs with its other access rules; ensuring a materialized index at a new time builds it again.

## 4. Package 2: context from the indexes

Outcome OBJ-06. Its design is corrected below; it gets its own change brief and a second look by the critic and the security specialist before code.

| Decision | Question | Chosen |
|---|---|---|
| 1 | Who gets context? | Only a caller with the right to read memories and without a row policy, checked beside its own right wherever a host event, a flight or a request assembles context. Otherwise the event is recorded and the answer says that no context was given. |
| 2 | Which tables are searched? | One list of the engine's own record, relation and event kinds, each marked searched or bookkeeping, from which their definitions take the mark. Bookkeeping kinds are not searched, not followed and not returned. A test fails for a kind without a mark. Memories and claims are searched. |
| 3 | In which order is the key budget used? | First the named seeds, by identity, from a reserve; a seed that is not visible is named. Then postings, tables without an index, vectors, relations, each with a reserve for reading what it found; what is not used passes on. |
| 4 | A table without a text index? | Its current rows are read and ranked when they fit, and it is named as not searched with the reason when they do not. So is a table whose index does not hold at the asked time. |
| 5 | Terms with long postings? | All frequencies are read, then postings from the rarest term on, until the terms left cannot change the best results. Only when the budget ends before that is the ranking called not exact, with the terms left out. rrflowQL's `MATCH` goes on refusing. |
| 6 | A closed memory? | Passed over while walking down the ranking until enough open ones are found. One named by a seed or a link is returned with its closing time, the reason and what replaced it. |
| 7 | Which relations of a record? | Current relations, one range for each kind and direction, taken in turn, bookkeeping kinds skipped, a relation to itself once. Then today's walk over what was loaded, with a share of steps for each root. |
| 8 | Where does the answer name its paths and omissions? | In typed fields under the digest: access paths, tables not searched with rows and reason, terms left out as a count and at most 32 samples. The `reason` text is bounded and can refuse the whole answer. |
| 9 | What does a memory's text index cover? | One searchable text stored with the memory: body, source and kind. |
| 10 | Who is a seat? | The relations that end at it, each by its own history; never cut, refused over the bound. |
| 11 | Snapshots | At most 8 at once for context, ended by the deadline, dropped before the answer is written. A flight assembles its context before it takes the writer's place; this loosens a documented rule and is put to the owner. |

**Parts:** `rrd/engine/src/engine/context/{assemble,candidates,lexical,tables,semantic,graph,config}.rs`, `context.rs`, `host_session.rs`, `flight/launch.rs`, `memory.rs`, `memory_engram.rs`; `rrflow/kv/src/access/lexical_index.rs`; `rrd/contract/src/memory_context.rs`; `docs/architecture/engine-data-flow.md`. The existing tunables of `context/types.rs` move to `config.rs` unchanged.

**Fails first:** a session without the right, by host event and by flight; a unique word that stands only in another session's record, by operation, tool and hook; 3 indexed notes beside 3,000 relations and 3,000 rows of a table without an index, 2,000 keys; the word in all of 2,000 documents and the one in a single document; ten closed memories above an open one; 200 bookkeeping relations before the one that matters; a seed in an indexed table; 50 contexts through a host event while another thread commits, waits measured; a seat with two, retired and missing identities beside 3,000 relations.

## 5. Package 3: every text file is read

Outcome OBJ-07; roadmap D-04 and D-05. Markdown by its headings, other text by paragraphs and lines, written as the chunks that exist, so the text index that exists covers them. Files that are not text, generated files and what Git ignores stay out, and the count of each is reported. Written by this repository, no new dependency. Its own plan section is written after package 2 has shown what a context does with them.

## 6. Package 4: each screen reads what it shows

Outcome OBJ-09. Three landings: the engine adds small reads; Connectome moves its pin and every place to them; the engine removes the combined read.

- **New reads:** the job page and the seat list from one snapshot; the graph read, bounded, by kind, reference or around a record, saying what was left out; positions (control sequence, catalogue revision, oldest kept, live leases); the artifact list; the audit head; an index kept in the commit says that it answers, and from when. Each names its right, none weaker than reading diagnostics.
- **Open for the owner:** the Records view opens with the most related records. No cheap read gives these. Either each commit keeps a count of relations, or the view opens with something else. And the combined operation is public and named in three records: removing it is asked first.
- **Places:** the sixteen files of fact 14 and those the interface audit added: `shell/commands/project-tables.ts`, `project/live/use-live-changes.ts`, `project/use-reconnect.ts`, `features/knowledge/dump/DumpView.tsx`, `rrflow/views.ts`, `rrflow/session.ts`, `ui/ReadNotice.tsx`, the native client, and the engine that the browser tests stand on.
- **States:** reading, slow or busy, refused, failed, empty, answered. "No records yet" only when the engine says zero. An engine is running, slow, unreachable, checking, starting, stopped or failed, and each says who decided it.
- **Two faults of the app** (fact 16): it reads again when the window is restored; the open project takes the address the running engine recorded.
- **The projects list** shows every project the registry knows, in a namespace or not.

**Fails first:** each small read beside a writer; the pictures that exist cannot show these screens, because the engine the tests stand on returns empty tables, so that is mended first and value tests are written on the old code.

## 7. Order, proof and stopping

Package 1; then [starting and asking from the command line](command-line-and-local-serving.md), which shares the contract and needs decision 8; then packages 2, 3 and 4.

Each is one branch and one pull request in the engine, landed with `scripts/dev/land.py`, and one in Connectome where the contract changed, because Connectome refuses an engine whose contract is not the one it pins. A session record and a linked change journal go with each. Before it lands: `python scripts/dev/land.py check`, which runs every suite the change reaches; `workspace_architecture` before the first commit that adds a module.

After each, the served engine is replaced, the store of this checkout is made again when the format changed, and the same calls are made against this repository as before: five rows of every table, every count, an unindexed filter, a sort and a group over the symbols, at rest and while an edit is learned; the calls of the app's screens; from package 2 on, 20 prompts of the kinds this project gets. Time at the caller, keys read and refusals are kept under `docs/evidence/`.

**Stop and ask** when a part would change what an answer means rather than how it is found, when a screen would lose a value, when a package cannot be proven on this repository, or when the store to be replaced holds something the owner wrote.

## 8. Not in this plan

- Searching several fields of one table or choosing tables per request: H-11c.
- Relations between a chunk and the symbols in it.
- The audit record's place in a commit ([POAM-101](../../docs/poam/rrflow-1.0-alpha/poam-101.md)): the owner's open decision, on which two records disagree.
- Joins over large tables (POAM-105 item 31), live queries that look only at what changed.
- Columns read from cold storage.

## 9. What the audits changed

| Said in the first version | Found |
|---|---|
| a count over 20,000 rows is the fault | every statement reads the whole table, `LIMIT 5` too; the plan missed it |
| a count from the before and after of each record | wrong after a rollback, for a put and its retirement in one commit, and for relations; and it never reached the planner |
| a snapshot does not hold writers up | its reads share the store's lock, and it holds versions back |
| seeds and the joining of results unchanged | a seed in an indexed table is dropped today; level by level is a different walk |
| the commonest words may be left out | that can lose the best answer; the rarest first with a bound cannot |
| the first relations in key order | 200 bookkeeping relations stand before the one that matters |
| who may see context was not in question | it was: facts 13 and the engine's own tables |
| each screen moves in one pull request | the contract is pinned on the other side: three landings |
| **second version:** one time from which the kept numbers and every index hold | three: with one, a table whose rows end in the future loses its scalar indexes |
| a put and a retirement in one commit raise an index's time | a new index over a table with a history keeps no time; the index's own time goes |
| column types can always be fixed beforehand | not for a property named like a built-in column, nor for an expression, total or key over an undeclared property |
| `NOW` everywhere, and as the meaning of a statement without the clause | a live query would lose rows; seven records require the clause, so leaving it out is a question |
| a recount "on request" | no command offered it; `verify --level full` does |
| the research recommends what totals rest on | the record leaves it to the owner: a question, with the chosen default named |
| a `MATCH` keeps reading versions when its index does not hold | one commit behind, that was the whole table again |
