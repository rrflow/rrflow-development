# The engine's measurements and the internal view that shows them: engineering plan

**Status:** active proposed engineering plan; changes no gate or POA&M status. The order in [section 6](#6-order-of-work) starts when the owner answers [section 8](#8-decisions-the-owner-makes)
**Coordinate:** `rrflow://rrflow-instance/data/work-package/engine-measurement-view`
**Owner:** the [owner direction of 2026-12-17 to 2026-12-20](engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built); [POAM-105](../poam/rrflow-1.0-alpha/poam-105.md) (the measurements shown in an internal build, every component seen running); Gate H, H-05 (one causal chain of signals) in the [roadmap](rrflow-1.0.md), which keeps status authority. The [benchmark dashboard design](benchmark-dashboard-engineering-plan.md) is the neighbour for runs of the lab; this plan is for the engine while it serves
**Verified against:** `main` at the merge of pull request 631 on 2026-12-20, and the release build serving a clone of this repository. Each row of section 2 says whether it was run or read

## 1. What the owner asked for

- 2026-12-17: "Why the fuck can I not run this during development see clear internal builds where measures/custom internal UI is built to run with the individual processes like a true fucking app".
- 2026-12-17: "why cant I run it during development see it running have clear UI that shakes out for official builds".
- 2026-12-20: "take this serious and get our internal UI for measurements properly planned out all of that work on planning out our structure, the signals".

So: one internal view, organised the way the engine is organised, that shows each component working on a real project, from signals the engine itself records. What the internal build proves is what the official build keeps.

## 2. What exists today

| Signal | Defined | Recorded | Readable from a served engine | How this was checked |
|---|---|---|---|---|
| Metric instruments | 22, in the generated signal catalogue (`rrflow.operation.duration`, `rrflow.queue.wait`, `rrflow.kv.keys.examined`, `rrflow.process.memory` and 18 more) | **none**: no instrument name appears in any crate outside the catalogue | no operation returns a metric | read: a search of the source for five instrument names |
| Trace operations | 53 over 13 boundaries (ingress, engine, kv, ql, graph, lexical, vector, datafusion, inference, attunement, routine, adapter, delivery), 54 attributes | **almost none**: `rrd/engine/src/runtime/trace.rs` commits a trace event to the runtime log, and the five `execute_traced_*` functions that use it are called by no request path of the served engine. The names they write (`rrflow.query.parse_bind`) are not the catalogue's (`rrflow.ql.parse`) | the `runtime_trace` table; it held 6 events after the engine indexed the repository and answered several thousand requests | run: a count on the clone; read: the callers |
| Diagnostic levels | off, normal, detailed, profile | not consulted by any code found | no | read |
| Storage state | memtable, write-ahead log, maintenance, segment set, page cache (15 fields), segment I/O (19 fields), rrflowCLD, admission | yes, by the store | **yes**: `diagnostics-storage-read`, 20 ms | run on the clone |
| What one read cost | keys examined by path, point reads, range scans, bytes decoded, proof nodes | yes, per request | **yes**: `read_evidence` in the answer of a query, a vector search and context assembly | run |
| Why a path was chosen | context assembly's stages, each selected or skipped with its reason; a vector search's access path and candidate counts | yes, per request | **yes**, in the answer | run |
| Indexing | job state and next phase | yes | `attunement-job-list`; no count of files done, no time for a step | run |
| What one commit cost | nothing | no | no. The parts were measured by hand on 2026-12-19 with temporary lines ([journal](../evidence/change-journals/gate-d/commit-digest-once-20261219.md)) | that journal |
| Connectome | an `engine/storage` view and a `features/diagnostics` folder; `isDevelopment` and `isPreview` exist | | reads `diagnostics-read`, not `diagnostics-storage-read` | read: `connectome/src/rrflow/views.ts` |

**In one sentence:** the vocabulary is written and almost nothing speaks it. What a request cost and why is real and already in every answer; what the engine is doing over time, across requests, is recorded nowhere.

## 3. The structure: one tab for each component

The view follows the owner's component table, so a number is always found under the part of the engine that owns it. "Have" is readable today; "defined" is in the catalogue and not recorded; "missing" is in neither.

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
| E3 | The request path is traced | Dispatch opens the `ingress.request`, `engine.operation` and `engine.commit` spans the catalogue names, and the query, vector and context paths the ones they own, at the `detailed` level only. Kept in a bounded ring in memory (decision 1), read by `trace-read`. The five unused `execute_traced_*` functions and their second set of names are replaced, not kept beside it | one request returns one causal chain whose spans are named by the catalogue |
| E4 | The diagnostic level is real | `off`, `normal`, `detailed`, `profile` decide what E1 to E3 record; the cost of each level is measured on the clone and written down | indexing time at each level |
| E5 | What the tabs still lack | whether quantized codes served a search; BM25 upkeep counts; rrflowDB's progress records behind an operation | each seen in its tab |

## 5. Connectome packages

| # | Package | Needs | What the owner sees |
|---|---|---|---|
| C1 | The Engine area: one tab for each component of section 3, each with a one-line tooltip saying what it is; an empty tab says what is not recorded yet and names the engine package that will fill it | nothing new | the structure, with rrflowLSM and rrflowCLD already live |
| C2 | The storage tabs on `diagnostics-storage-read`, refreshed on an interval the settings own | nothing new | memtable, log, segments, cache and I/O moving while a project is indexed |
| C3 | The request inspector: any query, vector search or context request run from Connectome shows what it read by path and why each stage ran or was skipped | nothing new | the cost and the reasons beside the result |
| C4 | Overview, rrflowTX, rrflowKV and Indexing tabs | E1, E2 | rates, waits and progress over time |
| C5 | Commit anatomy and the trace of one request | E2, E3 | a commit as a bar split into its parts; a request as its chain of spans |
| C6 | The level switch | E4 | the level, and what it costs |

The area is in the development and preview builds first. A tab moves into the official build when the owner says it belongs there (decision 3).

## 6. Order of work

1. C1, C2 and C3: no engine change, and they put the real numbers that exist in front of the owner first.
2. E1, then C4.
3. E2, then the first half of C5.
4. E3 and E4, then the rest of C5 and C6.
5. E5.

## 7. What this plan does not do

- It does not export to another system. The catalogue's names are OpenTelemetry's shape so that an exporter can follow.
- It does not add a benchmark; the [benchmark dashboard](benchmark-dashboard-engineering-plan.md) owns runs of the lab.
- It does not show a model's reasoning. A flight records what is observable.

## 8. Decisions the owner makes

1. **Where a trace lives.** Today a trace event is a commit in the project's own log, so tracing every request would add a write to every read. Proposed: a bounded ring in memory for the internal view, and the durable log only for what is asked to be kept.
2. **What measuring may cost.** Proposed: the `normal` level stays under one percent of indexing time on this repository, measured in E4, and `detailed` is switched on by hand.
3. **Which tabs the official build keeps.** Proposed: Overview, Indexing and the request inspector; the rest stay internal until asked for.

## 9. Not known

- Whether the 22 instruments are the right ones once they move: none has ever recorded a value.
- The cost of E1 at the dispatch boundary; it is measured before it is claimed.
- How Connectome's `engine/storage` view and `features/diagnostics` folder are built today; only their entries in `views.ts` were read.
