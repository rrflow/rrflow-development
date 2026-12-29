# 2026-12-29: the reading of a project no longer holds the writer while it reads

## Asked

- "start moving towards me truly be able to load this project and have it indexed" (2026-12-29)
- "I STILL ... CANT EVEN LOAD A LARGE PROJECT INTO RRFLOW PROPERLY" (2026-12-17)

Both are in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md). The gap is [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md).

## Change brief

| | |
|---|---|
| Outcome | POAM-105: a write made while a project is being read is not kept waiting by reading |
| Before | an attunement Step took the project's one writer and then walked, hashed, read and parsed files while holding it. Measured on a fresh clone of this repository: the reading held the writer 116 of the first 132 seconds; a memory saved meanwhile waited up to 25 seconds |
| After | a Step reads and parses with no writer held and takes the writer to prepare its tables and to commit. What it read is checked again under the writer |
| Failure oracle | a batch committed over states, a job or an inventory that changed after they were read; the same request answered twice; a write refused that was admitted before |
| Research | none |
| Trace and debug | the engine's own `metrics-read`, `writer_slot.holders`; each part of a Step that takes the writer has its own name there |
| Stop conditions | any attunement test failing; a check that was made under the writer no longer being made |

## What changed

| Where | What |
|---|---|
| `rrd/engine/src/engine/attunement/control.rs` | Inventory and Parse Steps give the writer back before their work and are handed a way to take it again; Start and Resume observe the installed source before taking the writer; the replay of an answered request is one function, used at entry and again under the writer |
| `rrd/engine/src/engine/attunement/parse/step.rs` | the writer is held to see that the tables and indexes exist, released, and taken again to commit. Under it: the request was not answered meanwhile, the job is byte for byte the one loaded, the tables are as prepared, and every file's state is as it was read |
| `rrd/engine/src/engine/attunement/inventory.rs` | the project's files are walked and hashed with no writer held. Under the writer: not answered meanwhile, the same job, and the same accepted Inventory the proposal reused |
| the same file | `WriterFor` and three names (`InventoryPublish`, `ParsePrepare`, `ParseCommit`) the measurements report the holder by |
| `rrd/engine/src/engine/metric.rs` | a borrowed request's elided lifetime is left out of a holder's name |

Why this is safe: the records of a batch and the job's transition commit as one, and the store refuses both when the job is not the bytes that were loaded (`commit_with_control_builder`: "control-CAS ... rejection drops all staged effects"). The checks under the writer are the same facts looked at directly, so a stale Step is refused with a plain reason before it does the work of committing.

## Measured

A fresh clone of this repository each time (4,101 files), debug build, Windows, memories saved eight seconds apart from the moment the engine listened.

| | Before (`0bcafb98` with holders) | After |
|---|---|---|
| Seconds observed | 132 | 169 |
| The reading held the writer | 122 s (93%) | 74 s (44%) |
| Writes made | 6 | 16 |
| Writes answered in under 60 ms | 1 | 10 |
| Each write, ms | 12, 25515, 1439, 8733, 2062, 2090 | 14, 1634, 18606, 3201, 17, 33, 56, 36, 31, 7088, 30, 44, 1170, 16, 39, 4394 |
| Files read at the end | not counted | 273 |

What still holds the writer, after:

| Kind of work | Times | In all | Longest |
|---|---|---|---|
| `ParseCommit` | 13 | 32.9 s | 8.1 s |
| `InventoryPublish` | 2 | 27.5 s | 19.9 s |
| `AttunementCommand` | 20 | 7.5 s | 3.8 s |
| `AttunementReplanPreview` | 1 | 5.7 s | 5.7 s |

## Not done

- **The commits themselves are long.** Publishing the Inventory holds the writer 20 seconds and a batch of parsed files up to 8. Part of the first is a second walk of the project's files made just before the commit (`recheck_source` in `inventory/publication.rs`), which is under the writer still. What the rest is made of is not known: nothing measures the parts of a commit yet (package E2 of [the measurement plan](../../docs/roadmap/engine-measurement-view-engineering-plan.md)).
- **A debug build only.** No release build was measured.
- **`AttunementReplanPreview`** derives a plan under the writer; not changed.
- **No test fails on the old code for the wait itself.** The 97 attunement tests pass before and after; the proof of the wait is the run above. A test that holds a Step in its parsing and saves a memory meanwhile needs a hook the Step does not have.
- A Step other than Inventory and Parse (Connect) still observes the source under the writer.

## Checks

- `cargo test -p rrd-engine --lib`: 590 passed, 12 ignored
- `cargo clippy -p rrd-engine --all-targets -- -D warnings`: clean
- `check_code_shape`, `check_architecture`, `check_documentation`, `cargo fmt --check`: pass
