# .ai

Working records of AI-assisted engineering on this repository. They are plans, lessons and what each session did, and, in `decisions/`, the architecture decisions. Apart from `decisions/` they are not product documentation and not an authority: `AGENTS.md` at the repository root and the owner records it names decide. The layout is owned by [the development framework, 1.7](../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

| Path | What it is |
|---|---|
| [AGENTS.md](AGENTS.md) | How a session uses this folder. |
| [lessons.md](lessons.md) | What went wrong in earlier sessions and the rule that replaced it. Read before planning. |
| [sessions/](sessions/) | One record for each session: what was asked, what changed, what was proven, what is open. Newest last. |
| `questions/` | The conflicts, overlaps and unclear points put to the owner, each with its files, its options and the answer. Written for a reader who is not technical. Pages: [organization](questions/2026-12-21-organization.md), [pull request flow](questions/2026-12-21-pull-request-flow.md), [the top files](questions/2026-12-21-top-files.md), [adapters and decisions](questions/2026-12-21-adapters-and-decisions.md), [the folder for each boundary](questions/2026-12-23-boundary-pattern.md), [the editor's spotlight](questions/2026-12-23-editor-spotlight.md), [the cards](questions/2026-12-23-cards.md), [the PostgreSQL profile's cases](questions/2026-12-25-postgresql-profile-cases.md). |
| [agents/](agents/) | One file for each specialist agent: what it owns, what it reads first, what it runs, and its baseline. [intake](agents/intake.md), [warden](agents/warden.md), [security](agents/security.md), [ui](agents/ui.md), [normalization](agents/normalization.md). |
| [workflows/](workflows/README.md) | Scripts that drive several agents at once, one folder for each: [research](workflows/research/README.md). |
| [limits.toml](limits.toml) | What AI agents may spend, read before each of them starts ([the rule](../docs/operations/agent-sessions.md#what-agents-spend)). |
| `runs/` | What workflow runs have found and what agents have spent, written by `scripts/dev/agents/`. Not tracked. |
| [vscode/](vscode/README.md) | The internal editor extension: questions, sessions, agents and decisions in a side panel, with answering by choice and copying by part. |
| [plans/](plans/) | One file for each plan in progress. [engine-restructure.md](plans/engine-restructure.md) is the working log of the engine restructure; [agents-md.md](plans/agents-md.md) is the plan for the repository's `AGENTS.md`; [boundary-docs.md](plans/boundary-docs.md) proposes one folder of records for each boundary; [project-baseline.md](plans/project-baseline.md) comes before the others: a very large project loaded, with its links, vectors and tables seen within minutes; [answers-at-project-size.md](plans/answers-at-project-size.md) makes the running engine answer on a repository of this size; [command-line-and-local-serving.md](plans/command-line-and-local-serving.md) gives it one command to run and one to ask. |
| [docs/](docs/README.md) | One folder for each code boundary, holding its records under fixed names with warp points to its code: [rrflowdb](docs/rrflowdb/README.md), [rrflowlsm](docs/rrflowlsm/README.md). The pattern is [pattern.toml](docs/pattern.toml). Two written as the example; the rest follow. |
| [decisions/](decisions/README.md) | The decision records, `NNNN-<subject>.md`, and their index. The one part of this folder that is an authority; checked and indexed by machine. |
| `notes/` | Raw notes: the history and reasons behind a rule. They decide nothing. [The list](notes/README.md). |
| `chats/` | Every owner prompt, one file per UTC day, written by `scripts/dev/prompt_log.py`; and `edits-<day>.md`, each change the owner saved from the plugin's edit window. Not tracked ([how direction is recorded](../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered)). |

## Sessions

Made from the records' headings by `scripts/knowledge/render_navigation.py`.

<!-- rrflow:generated-index:start -->
| Session | Subject |
|---|---|
| [2026-12-19](sessions/2026-12-19-real-project-scale.md) | the engine on this whole repository |
| [2026-12-20](sessions/2026-12-20-boundaries-sessions-upgrade.md) | boundaries, plans, a recorded session, and upgrade |
| [2026-12-21](sessions/2026-12-21-workers-fold-restore.md) | workers with stores of their own, restores, organization |
| [2026-12-22](sessions/2026-12-22-editor-view-and-agents.md) | an editor view of the AI work, and four specialist agents |
| [2026-12-23](sessions/2026-12-23-boundary-folders.md) | a folder of records for each boundary |
| [2026-12-24](sessions/2026-12-24-agents-md-step-one.md) | step 1 of the `AGENTS.md` plan, nothing removed |
| [2026-12-25](sessions/2026-12-25-home-shows-reading.md) | Home shows the engine reading the project |
| [2026-12-26](sessions/2026-12-26-ci-decision-and-instruction-search.md) | a decision record for CI, and the search for instruction files |
| [2026-12-27](sessions/2026-12-27-developer-features-and-branches.md) | developer features held by the engine, and a project's Git branches |
| [2026-12-27](sessions/2026-12-27-disk-and-parked-files.md) | the disk cleared, and what was parked under `target/` checked against `main` |
| [2026-12-27](sessions/2026-12-27-memories-saved.md) | memories can be saved, by several processes at once |
| [2026-12-29](sessions/2026-12-29-direction-recorded-not-quoted.md) | direction is recorded in engineering terms, adapters are named for what they adapt, and the plan for the engine proven by hand |
| [2026-12-29](sessions/2026-12-29-engine-measures-itself.md) | the engine measures its own work, and one operation returns it |
| [2026-12-29](sessions/2026-12-29-engine-seen-storing.md) | the engine seen storing on this repository, and what it cost |
| [2026-12-29](sessions/2026-12-29-files-linked.md) | the files of a loaded project are linked by what they use of each other |
| [2026-12-29](sessions/2026-12-29-link-and-metric-by-part.md) | the linking step and the measurement code are split by part |
| [2026-12-29](sessions/2026-12-29-reading-off-the-writer.md) | the reading of a project no longer holds the writer while it reads |
| [2026-12-29](sessions/2026-12-29-view-folder-pattern.md) | the framework states the interface's view-folder pattern |
| [2026-12-29](sessions/2026-12-29-write-statements.md) | statements that write a record and a relation |
| [2026-12-31](sessions/2026-12-31-client-tool-scripts.md) | the framework gives a client-tool script a place |
| [2026-12-31](sessions/2026-12-31-intake-and-research-run.md) | an intake specialist, and research as one saved run |
| [2027-01-01](sessions/2027-01-01-baseline-plan-and-current-rows.md) | the project baseline is planned, and statements read a table's current rows |
| [2027-01-01](sessions/2027-01-01-bounded-runs-and-local-landing.md) | research runs with a ceiling and a trace, and a landing that waits for no CI |
| [2027-01-01](sessions/2027-01-01-research-records-and-connectome-checks.md) | fourteen research records linked, and Connectome's checks run from this machine |
| [2027-01-01](sessions/2027-01-01-workflows-and-limits.md) | agent workflows nested under .ai, and what agents spend limited before it is spent |
<!-- rrflow:generated-index:end -->
