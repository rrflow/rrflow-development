# 2026-12-29: the engine measures its own work, and one operation returns it

## Asked

- "but i need true dev UI for measurements, when things are runnigns our staff builds should let me see it all non technical views so we can easily absorb and copy and identify bottlenecks export to file"

The whole message is in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md). This is the engine half of it: before this, no operation of the engine returned a measurement, so no view could show one.

## Change brief

| | |
|---|---|
| Outcome | package E1 of [the measurement plan](../../docs/roadmap/engine-measurement-view-engineering-plan.md) |
| Before | 22 metric instruments were named in the signal catalogue and none recorded a value; times came from a script's stopwatch |
| After | seven record, in the process; `metrics-read` returns them |
| Failure oracle | the engine's count for an operation differs from the number of requests sent; a request left counted in flight for ever; a measurement that can fail the work it measures |
| Research | none new; the plan's |
| Trace and debug | none added |
| Stop conditions | a new dependency (none: one more feature of a library already linked on Windows); a measurement written to the project (none is) |

## What changed

| Where | What |
|---|---|
| `rrd/contract/src/metric.rs` | `ReadMetrics`, `MetricSnapshot` and its parts; the sixteen duration buckets; a snapshot whose counts disagree with its histograms is refused |
| `rrd/contract` catalogue, OpenAPI arms, operation reference | operation `metrics-read`, under the existing `DiagnosticsRead` action; 106 HTTP operations |
| `rrd/engine/src/engine/metric.rs` | the registry, `measure_operation`, `read_metrics`, and process memory and CPU time on Windows and Linux |
| `rrd/engine/src/engine/transaction_admission.rs` | each writer's wait for the slot is recorded, admitted or refused |
| `rrd/server/src/http/router.rs` | every HTTP request is measured from its arrival to its answer; a path the engine does not serve is `unknown-request` |
| `rrd/server` handler, `rrd/client` method | the read |
| `rrd/engine/Cargo.toml` | the `Win32_System_ProcessStatus` feature of `windows-sys` |
| `scripts/dev/real_project/store_proof.py` and its tests | two more steps: the measurements before and after, compared with what the script sent |
| generated | OpenAPI, five SDK endpoint files, conformance fixture, storage fixtures, workspace map |
| `docs/reference/protocol/server.md`, the measurement plan, `docs/reference/client/connectome.md` | the operation; what E1 built and left out |

## Proof on this repository

The scratch project of [the earlier record](2026-12-29-engine-seen-storing.md), read in full (1,654 files), bound to the new executable with `rrflow upgrade plan` and `apply`, and served by the debug build.

| Operation | Sent | The engine counted |
|---|---|---|
| `context-assemble` | 1 | 1 |
| `data-schema-read` | 1 | 1 |
| `developer-feature-list` | 1 | 1 |
| `diagnostics-storage-read` | 1 | 1 |
| `memory-list` | 1 | 1 |
| `memory-read` | 1 | 1 |
| `memory-save` | 2 | 2 |
| `project-branches-read` | 1 | 1 |
| `query-execute` | 4 | 4 |
| `query-transaction-execute` | 1 | 1 |

The engine's own longest durations: `query-execute` 51,369 ms (the script's stopwatch: 51,373 ms, the refused count of symbols), `context-assemble` 6,302 ms (6,305 ms). Writers since the process started: 8 admitted, none refused, the longest wait 0.2 ms. The process held 275 MB and had used 110 seconds of CPU.

The two faults of the earlier record are still there and are now the engine's own numbers: the count of symbols refused after 51 seconds, and one memory found by its word in 6.3 seconds.

## Added the same day: what holds the writer

A second pull request. Six memories were saved during the reading of a fresh clone with the first version: the engine reported 38 writers waiting 148 seconds between them, one for 28 seconds. So the wait is for the slot, and something holds it. `writer_slot.holders` now says how long each kind of work held it:

| Kind of work | Times | Held in all | Longest | Average |
|---|---|---|---|---|
| `AttunementCommand` | 14 | 116,264 ms | 28,016 ms | 8,305 ms |
| `AttunementReplanPreview` | 1 | 6,034 ms | 6,034 ms | 6,034 ms |
| `SaveMemory` | 6 | 28 ms | 8 ms | 5 ms |
| `ControlTransition`, one and several | 24 | 52 ms | 3 ms | 2 ms |

132 seconds after the engine started; the six saves took 12 ms, 25.5 s, 1.4 s, 8.7 s, 2.1 s and 2.1 s. The cause of the write wait is named; it is not fixed in this pull request. A kind of work is the engine's type for the request the writer carried, so no caller's text becomes a name and no call site changed.

## Surfaced

- The table of the earlier run was already there, so the row was written in 53 ms.
- Twelve of the proof's fourteen steps held; the two that did not are the refused counts.

## Not done

- Keys, pages and bytes from the read evidence; how long the writer slot is held and by what; the measurements while a project is being read; the cost of measuring at the dispatch boundary; WebSocket requests; the diagnostic level. Each is in the plan under "E1 as built" with its reason.
- Nothing shows these in Connectome yet. That is package C4, and the Developer area's copy and export.
- macOS reports no process memory or CPU time.

## Checks

- `cargo test -p rrd-contract`: 216 passed. `cargo test -p rrd-engine --lib`: 589 passed, 12 ignored. `cargo test -p rrd-server --lib`: 11 passed. `cargo test -p rrd-client --lib --tests`: 38 passed (the `sdk_conformance_server` example does not link on this Windows machine, `LNK1140`, as before this change)
- `cargo clippy -p rrd-contract -p rrd-engine -p rrd-server -p rrd-client --all-targets -- -D warnings`: clean
- `python scripts/dev/real_project/test_store_proof.py`: 6 passed
- `check_generated_surfaces`, `check_code_shape`, `check_architecture`, `check_selected_tests`, `check_documentation`: pass
