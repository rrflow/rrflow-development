# 2026-12-27: memories can be saved, by several processes at once

## Asked

- "so we want pure rust capabilities for storing memories and context and enhanced WAL like features for ensuring we capture and absorb concurrent processes"

The words are in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md). "Capture and absorb concurrent processes" was read two ways, and both taken as wanted: many writers into one store at the same time, and each process writing a store of its own that is absorbed later (owner, 2026-12-20). This package is the first reading, for memories. The second is not in it.

## Change brief

| | |
|---|---|
| Outcome | [Plan](../docs/rrflowdb/plans/memories-tables-vectors-pure-rust.md) part 1, steps 1.1 and 1.2 |
| Before | no operation saved, listed or read a memory; the MCP server had one tool, which reads |
| After | four engine operations and the same four as MCP tools; a memory replaced or closed is kept |
| Failure oracle | several processes save at the same moment and one memory is missing or refused afterwards |
| Research | none new; the plan's research record already says to keep the text as given and to close, not delete |
| Stop conditions | a save that can be lost under concurrent writers; any C added to the path (none was: no dependency changed) |

## What changed

| Where | What |
|---|---|
| `rrd/contract/src/memory.rs` | the wire types and their limits: body 16 KiB, source and reason 1 KiB, page 256 |
| `rrd/contract` catalogue, OpenAPI arms, operation reference, `SecurityAction::MemoryWrite` | operations `memory-save`, `memory-list`, `memory-read`, `memory-close`; 62 actions, 102 HTTP operations |
| `rrd/engine/src/engine/memory.rs` | the four operations. A memory is a graph-node record, two versions at most. A write takes the writer slot before it reads. Errors `MemoryNotFound`, `MemoryClosed` |
| `rrd/server`, `rrd/client` | handlers, routes and client methods |
| `rrflow/mcp/src/authority.rs` | a request name unique to its process (see Surfaced) |
| `rrflow/mcp/src/authority/memory.rs`, `main.rs` | tools `rrflow_memory_save`, `_list`, `_read`, `_close` in both the embedded and the daemon profile |
| generated | OpenAPI, five SDK endpoint files, signal catalogue, conformance fixture, storage fixtures, workspace map (`python scripts/dev/refresh_contract.py`) |
| [server reference](../../docs/reference/protocol/server.md#memories), the plan | what a memory is and how concurrent saves behave; steps 1.1 and 1.2 marked done |

Design choices that were mine, not the owner's words: the body is never rewritten; a save with `replaces` closes the older memory in the same commit with reason "replaced"; the memory id comes from the session and the idempotency key, as a task's does; the writer is the session's principal and is absent on an engine that does not enforce access; reads reuse the `MemoryContextRead` action.

## Proof run

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib engine::tests::memory::` | 6 passed: save and replay; close keeps the memory; replace in one commit; 12 sessions on 12 threads saving 6 each, 72 kept with 72 distinct cursors and no refusal; survives close and open; found by its words through `context-assemble` |
| `cargo test -p rrflow-mcp` | 10 passed, among them: 6 separate `rrflow-mcp` processes saving 8 memories each to one running engine over HTTP at the same moment, 48 kept, each written by `local-operator`, then one closed and read back; three processes one after another over the installed engine. The many-process test was then run 12 more times in a row: 12 passes |
| `cargo test -p rrd-contract -p rrd-client -p rrd-server --lib --tests` | 300 passed, 0 failed. The first attempt, which also built the example programs, ended in two Windows linker errors (LNK1140, LNK1103) and ran no test |
| `cargo clippy` on the five changed crates, all targets, warnings as errors | clean |
| `check_documentation`, `check_architecture`, `check_code_shape`, `check_workflow`, `check_selected_tests`, `check_generated_surfaces`, `check_read_closure`, `render_navigation`, `workspace_architecture` (36 tests) | pass |

## Surfaced

- **Two tool-server processes could be refused for naming their requests alike.** The second run of the many-process test failed: one process got `409 Conflict: invocation in progress`. Cause, read in the code: `rrflow-mcp` named each request `rrflow-mcp-<millisecond>-<count>`, with the count starting at 1 in every process, and the engine refuses a request whose name is already in flight (`rrd/engine/src/engine/invocation.rs`). Two servers started in the same millisecond named alike. The same name was the replay key of the session each process creates. Fixed in `rrflow/mcp/src/authority.rs`: a name now carries the process id and 64 bits the standard library seeds per process. This fault was there before memories existed; it needed more than one process at once to show.
- **A known Windows gap showed again.** `cargo test -p rrd-engine --lib`: 573 passed, 1 failed, 12 ignored. The failure is the serving-record test of [POAM-092](../../docs/poam/rrflow-1.0-alpha/poam-092.md), which the ledger held closed; it passed 8 of 8 alone afterwards and this package touches no serving code. Recorded there and the ledger row reopened. Not repaired here.
- `stdio_server_rejects_absent_or_distribution_mismatched_installed_state` in `rrflow/mcp/tests/stdio.rs` failed before this package: commit e13defb05 made refusals plain sentences and the test still looked for the type name. Its expectation now reads the sentence the engine says. That a failing test stood on `main` means the candidate gate does not run this package's tests; not looked into here.

## Not done, and not claimed

- Concurrent saves queue behind the engine's one writer slot. They are all kept; they do not run in parallel. Nothing here changes the write-ahead log.
- A process writing its own store that is absorbed later is not part of this package.
- A memory has no vector, so it is found by words, not by meaning (plan step 1.3).
- A memory's source is one line of text; nothing checks that it still exists (step 1.4). No log of use (step 1.5).
- An install made before this package was not tested for whether its operator holds `MemoryWrite`; a new install's does.
- Not run on a real loaded project; the proofs are tests on fresh stores.
