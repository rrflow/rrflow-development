# 2026-12-27: the disk cleared, and what was parked under `target/` checked against `main`

## Asked

- "take a moment to clear all of your old builds and PRS up if they are merged because you have 100s of GBs being taken up"
- "first clear the diskspace"
- Why there are private builds and why it is not all merged; then that the parked code be absorbed at once.
- That a large project loads and gets vectors from its content, before anything else.

Each is in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-27-clear-the-old-builds-a-staff-only-ui-and-plugins-that-work-with-the-chat).

## Deleted

| What | How it was chosen | Freed |
|---|---|---|
| 65 folders under `target/` | each held only compiler output (the cache tag, `debug`, `release`) and had not changed for 35 to 69 days; checked again at the moment of deletion | free space on D: went from 43 GiB to 1,116 GiB |
| 13 folders in the session's scratch folder | the session's own test clones, engine copies and browser profiles | about 3 GiB |
| Six merged local branches | `git branch -d`, which refuses an unmerged branch | none |

Left in place: `target/debug` (the current build, with 4,807 compile-cache folders); Connectome's build folder; three folders that mix a build with other files; and every file under `target/` that is not compiler output.

One of the 65 was the dev launcher's own app build of 2026-11-22; its next run rebuilds it.

## What is parked under `target/`, against `main`

Git ignores `target/`. Earlier sessions left files there that are not builds. Checked on this day:

| Kind | Count | Check | Result |
|---|---|---|---|
| Git bundles | 3 | every head in each bundle tested as an ancestor of `main` | all in `main` |
| Patch files, 2026-10-23 to 2026-11-03 | 23 | every function, type, constant and test a patch adds (about 300 names) looked for in `main` | all found. The paths the patches name mostly no longer exist: the crates were renamed since |
| The 12 smallest of them, checked a second way | 12 | each added line looked for in `main` | what differs is old crate names, an old endpoint count (44) and old digests |
| Source snapshots made from a commit (`.tar`) | 6 | the commit each records tested as an ancestor of `main` | all in `main` |
| Source snapshots of a working tree (`.tar`) | 3, about 2,100 to 2,400 files each | the content of every file looked for in this repository's history | every file's content is in the history |
| `rrflow-connectome-windows-20261019.zip` | 5 files | read | a delivery: built files and a receipt, no source |
| `rrflow-merge-recovery-20261020.zip` | 264 files | the two commits the merge was joining tested as ancestors of `main`; names defined in its 39 never-committed files looked for in `main` | both commits in `main`. Nine names differ: five are today's names under the renames since (the estate key, the value type, the model family and its validation); four are helpers of one test file and were not found under those names |

So no code parked there is missing from `main`, with one open point: four test helpers in a file that was in conflict on 2026-10-20.

Not checked: about 410 scripts and about 2,600 notes, results and logs in 255 folders. They are evidence and tooling of earlier packages, not engine code; whether each is recorded where it belongs was not looked at.

## Not done

- The protection on `main` was not changed.
- The stale part of the current build's cache was not removed.
- Nothing under `target/` other than the 65 build folders was deleted.

## Later the same day: the alarm gate, and a loaded project given vectors from outside

- The owner asked for the alarm as machine code. `scripts/dev/alarm_gate.py` is bound to three hooks and merged as engine 686; it refused the session three times while being built, once for uncommitted work and twice for a fault of its own that was then corrected.
- The owner decided the engine is model-free: embeddings come from outside as float arrays. Recorded as engine 685; the plan for memories, tables and vectors was corrected.
- First run of that path: [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md#a-loaded-project-given-vectors-from-outside-the-engine-2026-12-27). 1,664 vectors written beside the chunk records of a fresh clone by a process outside the engine, an HNSW index built, and a search answered through the index that agrees with exact search in 9 of 10. The arrays were a stand-in, not an embedding model, so the run proves storage, indexing and search and nothing about meaning.
- Five gaps in the engine found by the run (items 31 to 35), among them: no read for "chunks without a vector", and a commit preview too large for any client.
- The machine ran short of memory twice and stopped the engine and the process; the third run was bounded and stopped by the session itself.

Read before writing the process: `lab/systems/src/adapters/rrflow.rs` (the requests), `rrd/contract/src/vector.rs`, `transaction.rs`, `commit.rs`, `data.rs`, `sdks/python/src/rrd_client/client.py`. A delegated search read the endpoint, attunement and inference code; its findings were not checked again except where the run exercised them.

