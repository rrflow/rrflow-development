# 2026-12-25: Home shows the engine reading the project

## Asked

The owner sent back, with no words of their own, the end of the previous report: the three faults the run of 2026-12-24 found, the gaps, and the two next steps it proposed ("fix fault 2 first", "then a `--preview` switch on the dev launcher"). Read as: go on with those two. That reading is the session's, not the owner's words, so nothing was added to the owner direction record.

## Changed

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 673 | merged before this session's work | the run script, yesterday's numbers | `scripts/dev/real_project/app_run.mjs` |
| Connectome 196 | open, auto-merge requested | the panel "Reading this project" on a project's Home | `connectome/src/features/runtime/home/reading.ts`, `reading-panel.tsx` |
| this record's pull request | open | `--preview` on the dev launcher; the run script records what Home says; the run's numbers | `scripts/dev/connectome_dev.py`, `scripts/dev/real_project/app_run.mjs`, `docs/poam/rrflow-1.0-alpha/poam-105.md` |

## Found on the way

- No engine change was needed for the panel. The engine already keeps one `source-parse` record per file with its symbol and chunk counts, rrflowQL already has `SUM` and `GROUP BY`, and the job list already names the step. Read: `rrd/engine/src/engine/attunement/follow.rs`, `parse/step.rs`, `parse/records/facts.rs`, `rrd/contract/src/attunement/job.rs`; in Connectome `src/features/runtime/home/project-home.tsx`, `runs/runs-view.tsx`, `api/queries.ts`, `src/rrflow/attunement.ts`. Not read: the Tauri side of the query call.
- The grouped read answers in 0.3 s where counting the symbol records timed out (POAM-105, item 27).
- A fresh installation is read in two passes; the first does not read (POAM-105, new item 28).
- Connectome's mock file for browser tests stood nine lines under its size limit; the mocked pass went into `tests/smoke/support/reading-pass.ts`.

## Proven

- The panel on a real project: the table in [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md#home-shows-the-reading-2026-12-25).
- `--preview`: the window's own title read "Connectome Preview"; the owner's `RRFlow/Connectome` was compared before and after and had not changed.
- Checks and their counts are in the two pull requests.

## Not done

- The engine's pointer to Connectome is not moved; it moves in an engine pull request that needs the panel.
- The "Records & relations" card on Home; a run to the last file; the release build; edits during a run; the launcher's default target directory.
- Still the owner's: whether the draft replaces `AGENTS.md`, and the five cards.

## Later the same day: the first PostgreSQL package (H-08a)

Asked: "so I am truly capturing postgres/sqlite functionality under rrflowDB now so we have our vectorDB but capable of having documents, tables/columns/ for memories etc", answered from the records and the code (one store with documents, tables, relations and vectors is built; working as PostgreSQL or SQLite is not), and then "so do it" to starting H-08a. Both are in the owner direction record.

Built, in one pull request: the lab crate `lab/compatibility`, the profile's definitions under `eval/compatibility/postgresql-core-1/` (137 cells, 189 cases, allowlists, 15 limits, the reference locked by digest), and the locked PostgreSQL 18.6's recorded answers to the 179 cases the harness can run.

Read first: [the PostgreSQL contract](../../docs/reference/protocol/postgresql.md) whole, Gate H's H-08 and H-12 sections, sections 1.1 to 1.4 and 3 of the framework, `architecture.toml`'s lab entries, the manifests of `lab/systems`, `lab/core`, `lab/runner` and `lab/experiments`, and `rrflow/mx/src/error.rs`. Not read: the other lab crates' sources, `rrflow/cx`'s outbound PostgreSQL adapter.

Proven: the reference answered 179 cases and gave the same answers twice; against itself 144 required cases pass; a served engine answers none (no listener). The crate's 22 tests pass, among them that a server with no listener never passes.

Not done in H-08a: locking and running the seven clients; the `pgwire` and `sqlparser` evaluation. Four choices of mine are on [a question page](../questions/2026-12-25-postgresql-profile-cases.md).

One thing to know: the `postgres` driver's two value traits require a boxed error type in their signatures. The file that implements them imports the standard error under another name, so the repository's count of boxed errors does not see it. Nothing else in the crate returns a boxed or string error.

## Later still: the whole repository, and the owner on the 64 MiB limit

The 90-minute run ended: 1,617 source files read at about 25 minutes, an edit made during the run learned 941 s later, and two new items in [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md#the-whole-repository-with-an-edit-during-the-run-2026-12-25). Connectome 197 (the panel keeps its last answer through a refused refresh) and engine 675 (H-08a, first part) merged. The engine's pointer to Connectome moved with the run's pull request.

The owner asked why 64 MB is a hard cap and named "a layer that symlinks into shards for reasoning". Answered from the code: it is a default, set in the installation's record, with no way for a person to change it. The words and that answer are in the owner direction record. The shards idea was asked back and nothing is built on it.

A mistake of this session: a check of a merge conflict was written to read files from a path the Windows Python could not open, failed, and the merge was committed by the same command before the check had run. The check was run again properly afterwards and showed the resolved file equal to main's plus the one new section.
