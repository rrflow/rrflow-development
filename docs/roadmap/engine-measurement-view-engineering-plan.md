# The engine's measurements and the internal view that shows them: engineering plan

**Status:** active proposed engineering plan; changes no gate or POA&M status. The questions the first version asked of the owner are operator settings in [section 8](#8-what-the-operator-decides-in-the-ui)
**Coordinate:** `rrflow://rrflow-instance/data/work-package/engine-measurement-view`
**Owner:** the [owner direction of 2026-12-17 to 2026-12-20](engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built); [POAM-105](../poam/rrflow-1.0-alpha/poam-105.md) (the measurements shown in an internal build, every component seen running); Gate H, H-05 (one causal chain of signals) in the [roadmap](rrflow-1.0.md), which keeps status authority. The [benchmark dashboard design](benchmark-dashboard-engineering-plan.md) is the neighbour for runs of the lab; this plan is for the engine while it serves
**Verified against:** `main` at the merge of pull request 631 on 2026-12-20, and the release build serving a clone of this repository. Each row of section 2 says whether it was run or read. Connectome was read at `32028639` on 2026-12-20 after the owner sent the first version of this plan back: "you need to read the actual existing connectome code". That version proposed an Engine area that already exists; sections 2.1 and 5 replace it

## 1. What the owner asked for

- 2026-12-17: "Why the fuck can I not run this during development see clear internal builds where measures/custom internal UI is built to run with the individual processes like a true fucking app".
- 2026-12-17: "why cant I run it during development see it running have clear UI that shakes out for official builds".
- 2026-12-20: "take this serious and get our internal UI for measurements properly planned out all of that work on planning out our structure, the signals".

So: one internal view, organised the way the engine is organised, that shows each component working on a real project, from signals the engine itself records. What the internal build proves is what the official build keeps.

## 2. What exists today

| Signal | Defined | Recorded | Readable from a served engine | How this was checked |
|---|---|---|---|---|
| Metric instruments (as of 2026-12-20; seven record since 2026-12-29, see "E1 as built") | 22, in the generated signal catalogue (`rrflow.operation.duration`, `rrflow.queue.wait`, `rrflow.kv.keys.examined`, `rrflow.process.memory` and 18 more) | **none**: no instrument name appears in any crate outside the catalogue | no operation returns a metric | read: a search of the source for five instrument names |
| Trace operations | 53 over 13 boundaries (ingress, engine, kv, ql, graph, lexical, vector, datafusion, inference, attunement, routine, adapter, delivery), 54 attributes | **almost none**: `rrd/engine/src/runtime/trace.rs` commits a trace event to the runtime log, and the five `execute_traced_*` functions that use it are called by no request path of the served engine. The names they write (`rrflow.query.parse_bind`) are not the catalogue's (`rrflow.ql.parse`) | the `runtime_trace` table; it held 6 events after the engine indexed the repository and answered several thousand requests | run: a count on the clone; read: the callers |
| Diagnostic levels | off, normal, detailed, profile | not consulted by any code found | no | read |
| Storage state | memtable, write-ahead log, maintenance, segment set, page cache (15 fields), segment I/O (19 fields), rrflowCLD, admission | yes, by the store | **yes**: `diagnostics-storage-read`, 20 ms | run on the clone |
| What one read cost | keys examined by path, point reads, range scans, bytes decoded, proof nodes | yes, per request | **yes**: `read_evidence` in the answer of a query, a vector search and context assembly | run |
| Why a path was chosen | context assembly's stages, each selected or skipped with its reason; a vector search's access path and candidate counts | yes, per request | **yes**, in the answer | run |
| Indexing | job state and next phase | yes | `attunement-job-list`; no count of files done, no time for a step | run |
| What one commit cost | nothing | no | no. The parts were measured by hand on 2026-12-19 with temporary lines ([journal](../evidence/change-journals/gate-d/commit-digest-once-20261219.md)) | that journal |

### 2.1 What Connectome already shows

Views are route files under `connectome/src/routes/runtime/$id/`; an area is a folder. Read: the route files named, `src/rrflow/views.ts`, `features/runtime/engine/` (whole), the heads and labels of the storage, flights, traces, calls, plan, runs and capabilities views, and the metric groups in `src-tauri/src/rrd/view.rs`.

| Area and view | What it shows | From | Refresh |
|---|---|---|---|
| Engine: One engine | rrflowDB, rrflowKV, rrflowQL and rrflowCLD placed on the change cursor each reports; the change between two observations (changes, physical mutations, flushes, compactions) | the storage observation and a small timed rrflowQL read | 5 seconds, and on each change of the live stream |
| Engine: rrflowLSM | the memtable, segments and maintenance counter groups | the storage observation | 5 seconds |
| Engine: rrflowKV | write-ahead log, sequences, page cache, segment I/O, admission | the same | 5 seconds |
| Engine: rrflowCLD | files, rows, bytes, how far it has caught up | the same | 5 seconds |
| Engine: Storage | the data path as four stages (log, memtable, segments, page cache), each counter's change since the last observation, history, retention and indexes | the same | 5 seconds |
| Activity: Calls from this window | each request this window sent, how long it took and how it ended | Connectome's own log of its calls | as they happen |
| Activity: Stream, Audit | committed changes; the audit trail | `changefeed-read`, `changefeed-follow`, `audit-read` | live |
| Query: Editor | the plan and, by path, the keys a query examined against its budget | the query's own answer | each run |
| Reasoning: Flights | for one prompt: keys examined against the budget, point reads, range scans, bytes decoded, preparation time, each retrieval decision and the ranked sources | `flight-list`, `flight-read` | on open |
| Reasoning: Traces | for one prompt, the steps the engine recorded in order | prompt flights | on open |
| Reasoning: Plan, Runs | indexing jobs and tasks with their state; starting, approving and cancelling a plan | `attunement-*`, `task-*` | on open |
| Knowledge: Vectors | collections, points, a search; quantization artifacts | `vector-*` | on open |
| System: Capabilities, Instance, Engines, Connections | what the engine says it can do and how it is reached | `capabilities-read` | on open |

So the Engine area, the storage counters, the cost of a query and of a prompt, and the call log exist. What Connectome cannot show is what the engine does not record (the rest of this section), and three things it could show today and does not: what a vector search read, what one context request decided outside a prompt flight, and how far indexing has got.

**In one sentence:** the vocabulary is written and almost nothing speaks it. What a request cost and why is real and already in every answer; what the engine is doing over time, across requests, is recorded nowhere.

## 3. The structure: one tab for each component

The Engine area already follows the owner's component table for four parts. The plan extends that area to the others; it does not add a second one. A number is always found under the part of the engine that owns it. "Have" is readable today; "defined" is in the catalogue and not recorded; "missing" is in neither.

| Tab | What it answers | Signals | State |
|---|---|---|---|
| Overview | Is the engine healthy and what is it doing right now? | operations in flight, rate and duration by operation; writer-slot wait; process memory and CPU; indexing progress | defined; indexing progress missing |
| rrflowLSM | What is on disk and what is the store doing to it? | memtable bytes and entries, write-ahead log, flushes and compactions, segments by level, page cache hits and evictions, segment I/O | **have** |
| rrflowKV | What does a read or a write cost in keys and bytes? | keys and pages examined, bytes by kind, cache requests | per request: **have**. Over time: defined |
| rrflowTX | Are writers waiting or losing? | commits a second, commits refused as stale, wait for the one writer slot, admission (outstanding and queued requests, bytes) | admission: **have**. The rest: defined or missing |
| Commit anatomy | Where does one commit's time go? | validation, change log, proof chain, record effects, index upkeep by index, physical write; mutations and bytes | **missing** |
| rrflowQL | What did the query do? | parse, bind, plan, execute times; rows examined and returned; the plan | times: defined. Rows and plan: per request, **have** |
| Text index | Is BM25 kept up and how fast is a search? | postings written per commit, terms, search time, hits | missing and defined |
| Vector search | Which path ran and what did it read? | access path (exact, HNSW, quantized), candidates, vectors read, artifact bytes loaded, build times, compression | per request: **have**. Whether quantized codes were used: missing ([POAM-105](../poam/rrflow-1.0-alpha/poam-105.md) item 14) |
| Context | Why did the answer contain what it did? | stages selected and skipped with reasons, items by source, bytes and tokens in and out | stages: **have**. Bytes and tokens: defined |
| Indexing | How far along is the project and where does a step's time go? | files found, parsed, refused; setup, parse, sizing and publish time for a step; jobs replaced | state: **have**. Counts and times: missing |
| rrflowDB | Did the coordinated work finish? | object puts and verifications, archive and backup progress, restore progress | progress records exist in the store; none is read by an operation |
| rrflowCLD | What moved to cold storage? | generations, rows, bytes, last maintenance | **have** (in storage state) |
| rrflowMX, rrflowDS, rrflowCX | | | nothing serves through them; each tab says so and shows nothing invented |

## 4. Engine packages

The engine does the work and Connectome shows it (owner, 2026-11-03 and 2026-12-02). Each package is one pull request with its proof on the clone of this repository.

| # | Package | What it adds | Proof |
|---|---|---|---|
| E1 | A metric registry in the process, and `metrics-read` | The instruments of the catalogue recorded where the boundary already exists: operation count, duration and in-flight at dispatch; writer-slot wait and depth at transaction admission; keys, pages and bytes from the read evidence already computed; process memory and CPU. One operation returns the current values and histograms. No exporter | on the clone, the numbers move while it indexes, and a count of operations equals the requests a script sent |
| E2 | Commit anatomy and indexing steps | New instruments for the parts of a commit and of an indexing step, added to the catalogue's vocabulary first. Files found, parsed and refused on the job | the parts sum to the commit's wall time within a stated tolerance; the hand measurement of 2026-12-19 is reproduced without temporary code |
| E3 | The request path is traced | Dispatch opens the `ingress.request`, `engine.operation` and `engine.commit` spans the catalogue names, and the query, vector and context paths the ones they own, at the `detailed` level only. Kept in a bounded ring in memory, and in the project's log only where the operator chose that (section 8), read by `trace-read`. The five unused `execute_traced_*` functions and their second set of names are replaced, not kept beside it | one request returns one causal chain whose spans are named by the catalogue |
| E4 | The diagnostic level is real | `off`, `normal`, `detailed`, `profile` decide what E1 to E3 record; the cost of each level is measured on the clone and written down | indexing time at each level |
| E5 | What the tabs still lack | whether quantized codes served a search; BM25 upkeep counts; rrflowDB's progress records behind an operation | each seen in its tab |

## 5. Connectome packages

Each extends a view that exists (section 2.1) or adds a route file beside it in the same area.

| # | Package | Where | Needs | What the owner sees |
|---|---|---|---|---|
| C1 | What a vector search read and which path ran, beside its results; what a context request decided, run from Connectome without a prompt flight | `knowledge/vectors`; a view beside `reasoning/flights` | nothing new | the cost and the reasons for the two requests that do not show them today |
| C2 | The parts of the engine with no view: rrflowTX from the admission counters now, rrflowDB, the text index; rrflowMX, rrflowDS and rrflowCX as views that say nothing serves through them | new route files in `engine/`, on the existing `EngineLayer` | nothing new for rrflowTX; E1, E5 for the rest | every component of the table has a place, and an empty one says why |
| C3 | Indexing progress on Runs and on the project's home: files found, parsed and refused, and the time of the last step | `reasoning/runs`, the project home | E2 | how far along a project is |
| C4 | Rates and waits over time on One engine and rrflowTX: operations in flight, by operation; the wait for the writer slot; process memory and CPU | `engine/cursor`, `engine/tx` | E1 | what the engine is doing between observations, not only its counters |
| C5 | Commit anatomy: one commit as a bar split into its parts, by index | a route file in `engine/` | E2 | where a write's time goes |
| C6 | The trace of any request, not only of a prompt flight; and the level switch with what each level costs | `reasoning/traces`, the settings | E3, E4 | one request as its chain of spans |

The area is in every build today. Which views are shown is an operator setting (section 8); `isDevelopment` and `isPreview` exist in `src/shell/config/environment.ts` and one view uses them.

## 6. Order of work

1. C1 and the rrflowTX view of C2: no engine change.
2. E1, then C4.
3. E2, then C3 and C5.
4. E3 and E4, then C6.
5. E5, then the rest of C2.

### E1 as built, 2026-12-29

`metrics-read` is in the engine ([protocol reference](../reference/protocol/server.md#measurements)). Seven of the 22 instruments now record: operation count, duration and in flight; the wait for the writer slot and how many wait; process memory and CPU time.

Proof on a clone of this repository, read in full (1,654 files), debug build: `scripts/dev/real_project/store_proof.py` sent 14 requests of ten operations between two reads of the measurements, and for every one of the ten the engine's count rose by exactly the number sent. The engine's longest duration for `query-execute` was 51,369 ms where the script's stopwatch said 51,373 ms. The record is [the session record](../../.ai/sessions/2026-12-29-engine-measures-itself.md).

Left out of E1, and why:

- **Keys, pages and bytes from the read evidence.** The evidence is assembled in a function of the runtime that has no engine to record into (`rrd/engine/src/runtime/read_evidence.rs`); recording it needs that boundary changed, which is its own package.
- **How long the writer slot is held, and by what.** Left out of E1 and added the same day (`writer_slot.holders`), because the run showed writes waiting behind the reading of a project. On a fresh clone of this repository, in the first 132 seconds of its reading, `AttunementCommand` held the slot 14 times for 116 seconds in all, 8.3 seconds each on average and 28 at the longest; a memory save held it 5 ms. The catalogue still has no instrument name for it.
- **"The numbers move while it indexes"** was not shown: the proof ran after the reading had finished.
- **The cost at the dispatch boundary** was not measured. A request takes one lock twice for a map lookup; that is the design, not a measurement.
- Requests over a WebSocket, and the diagnostic level.

## 7. What this plan does not do

- It does not export to another system. The catalogue's names are OpenTelemetry's shape so that an exporter can follow.
- It does not add a benchmark; the [benchmark dashboard](benchmark-dashboard-engineering-plan.md) owns runs of the lab.
- It does not show a model's reasoning. A flight records what is observable.

## 8. What the operator decides, in the UI

The first version of this section asked the owner three questions. The owner, 2026-12-20: "Shouldnt we offer UI that gives the operator the capability to make the decision". Each is a setting of the instance, chosen in Connectome and stored in the engine's configuration.

| Setting | Choices | Default | Where it is chosen |
|---|---|---|---|
| The diagnostic level | off, normal, detailed, profile | normal | the level switch (C6), with what each level was measured to cost on this project |
| Where a trace is kept | in memory only; also in the project's log | in memory | the same place; keeping traces in the log shows the writes it adds |
| How often the engine views refresh | an interval | 5 seconds, as today | the settings window |
| Which measurement views are shown | each view on or off | all on in development and preview builds; the cost of a request and indexing progress on everywhere | the settings window |

## 9. Not known

- Whether the 22 instruments are the right ones once they move: none has ever recorded a value.
- The cost of E1 at the dispatch boundary; it is measured before it is claimed.
- Connectome's `features/diagnostics` (650 lines, a prompt-experiment screen under `routes/diagnostics/$id`), the workbench (616 lines) and the tasks view (1,847 lines) were not read beyond their labels.
