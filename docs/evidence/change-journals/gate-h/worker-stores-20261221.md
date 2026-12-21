# Workers with stores of their own, served and folded by the engine

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/worker-stores-20261221`

**Owner:** [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the [owner direction of 2026-12-21](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward); the [installed lifecycle](../../../reference/deployment/installed-lifecycle.md#workers-with-stores-of-their-own)

**Starting revision:** `main` at the merge of pull request 639.

## Change brief

- **Outcome:** the owner, 2026-12-21: "our agents have their own a-sync store/worker while we work out the concurrent writes"; "never restricting AI and the parallel sessions".
- **Current behavior:** the stores could [fold](fold-worker-store-20261221.md) one into another, and nothing made a worker's store, served one, or folded one for an installed project.
- **Target behavior:** `rrflow worker create`, `serve`, `list`, `fold plan`, `fold apply` and `remove`; a worker's store served by a process of its own beside the running project.
- **Scope:** `rrd/engine/src/engine/installation/worker_store.rs` (new), `open.rs` (`open_installed_store`, `with_installed_binding_of`), `upgrade.rs`, the engine's `worker_store` field and its three gates; `rrflow/cli/src/installed/working.rs` (new) and the command; `rrflow/db/src/fold.rs` (`record_fork`).
- **Failure oracle:** a worker's store that cannot be opened while the project runs, that does not take a write, or that learns the project's files; a fold that loses or repeats a commit; a failed creation that leaves a store behind.
- **Research decision:** none.
- **Trace and debugging decision:** `worker.create`, `worker.serve.listening` and `worker.fold` log lines with the worker, cursors and counts.
- **Stop conditions:** a second serving record or registry entry for one project; a contract change. Neither was made.

## What it does

1. **A worker's store** is a file-by-file copy of the stopped project's store under `.rrflow/rrd/restores/<instance>/worker-<name>`, which then records the project's head as its fork. The project is opened before and after the copy; a copy that differs from it is removed.
2. **Opening one** makes every check an opening of the project makes, against the worker's own store, so it opens while the project runs. Such an engine does not follow the project's files, keep cold history, or take backups.
3. **Serving one** is `rrflow worker serve`: the whole public API on its own address, no serving record, not in the registry.
4. **Folding** is a plan (`check_fold`) and an apply by digest (`fold`), with the project and the worker stopped.
5. **Upgrade** binds every worker's store with the project. **Remove** deletes a stopped worker's store, refused while it holds what the project does not unless discarded.
6. Fold progress (`server/state/fold`) is now in an application backup, so a restored project does not take a worker's commits twice.

## Found on the way

| Found | Where | Done |
|---|---|---|
| A worker's store could not be opened while the project ran: its opening inspected the project's own store | the first run with three processes | the inspection reads the worker's store; the test opens the worker second |
| A store restored from a backup refuses every write when the project has indexes | the second run | a worker's store is a file copy; [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md) item 23 for restores |
| Building an index over a large table fails on one value over 8 MB | the third run, rebuilding the copy's indexes | not used; POAM-105 item 24 |
| A failed creation left a store that recorded no fork, and took 81 to 86 s | the third run | creation cleans up; a copy takes 4.1 s |
| An upgrade left workers' stores bound to the earlier executable | reading | upgrade binds them |

## Evidence

| What | Result |
|---|---|
| `tests/attunement/worker_store.rs`, three tests | a worker's store made, opened with the project already open, not following; both write; refused while running; folded by plan and digest; the plan again refused, a new one empty; upgraded with the project; removed. What both wrote is refused with nothing folded, and removed only by discard. A name that is no worker's is refused |
| `parse_step::a_workers_store_of_a_parsed_project_reads_and_writes_through_its_indexes` | the copy answers through `commit_index:source-symbol-name` with the project's rows, takes a write, and plans a fold of it |
| Clone of this repository, release build, 2026-12-21: 1,595 files, 127,721 commits, 357 MB store | upgraded (binding 5); `alpha` and `beta` made in 4.1 s each |
| The same: project on 9677, `alpha` on 9678, `beta` on 9679, 200 notes written to each at the same time through the public API | 39.5, 39.8 and 39.7 commits a second; slowest commit 30 ms; no stale retry |
| The same: three writers into the project's one store | 29.0 commits a second each, slowest 63 ms |
| The same: the workers' processes killed, then both folded | 200 commits each; the project at commit 128,921 holds all 1,400 notes (200 from each of seven writers) |
| Suites, lint, checks | see the pull request |

So three stores took 119 commits a second where one took 87. It is one disk and one machine: the gain is that no writer waits for another, not three times the speed.

## Not done

- **A worker's server stops only by interrupt.** It has no serving record; in the run above the processes were killed and their stores opened and folded afterwards.
- **The project and the worker are stopped for create and fold.** Nothing folds into a running project.
- **A worker does not catch up**, a conflict is refused and not resolved, and objects are not carried, as in the [fold](fold-worker-store-20261221.md).
- **A worker's store is as large as the project's** (357 MB each here).
- **Connectome shows no workers**, and no engine operation makes or folds one: it is the command line only.
- The copy is not taken under a lock: it is checked against the project afterwards.
- Linux and macOS were not run locally. The fold was not timed.
