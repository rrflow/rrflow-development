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
