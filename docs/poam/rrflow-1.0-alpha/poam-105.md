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
