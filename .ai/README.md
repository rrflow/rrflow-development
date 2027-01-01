# .ai

Working records of AI-assisted engineering on this repository. They are plans, lessons and what each session did, and, in `decisions/`, the architecture decisions. Apart from `decisions/` they are not product documentation and not an authority: `AGENTS.md` at the repository root and the owner records it names decide. The layout is owned by [the development framework, 1.7](../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

| Path | What it is |
|---|---|
| [AGENTS.md](AGENTS.md) | How a session uses this folder. |
| [lessons.md](lessons.md) | What went wrong in earlier sessions and the rule that replaced it. Read before planning. |
| [sessions/](sessions/) | One record for each session: what was asked, what changed, what was proven, what is open. Newest last. |
| `questions/` | The conflicts, overlaps and unclear points put to the owner, each with its files, its options and the answer. Written for a reader who is not technical. Pages: [organization](questions/2026-12-21-organization.md), [pull request flow](questions/2026-12-21-pull-request-flow.md), [the top files](questions/2026-12-21-top-files.md), [adapters and decisions](questions/2026-12-21-adapters-and-decisions.md), [the folder for each boundary](questions/2026-12-23-boundary-pattern.md), [the editor's spotlight](questions/2026-12-23-editor-spotlight.md), [the cards](questions/2026-12-23-cards.md), [the PostgreSQL profile's cases](questions/2026-12-25-postgresql-profile-cases.md). |
| [agents/](agents/) | One file for each specialist agent: what it owns, what it reads first, what it runs, and its baseline. [intake](agents/intake.md), [warden](agents/warden.md), [security](agents/security.md), [ui](agents/ui.md), [normalization](agents/normalization.md). |
| [vscode/](vscode/README.md) | The internal editor extension: questions, sessions, agents and decisions in a side panel, with answering by choice and copying by part. |
| [plans/](plans/) | One file for each plan in progress. [engine-restructure.md](plans/engine-restructure.md) is the working log of the engine restructure; [agents-md.md](plans/agents-md.md) is the plan for the repository's `AGENTS.md`; [boundary-docs.md](plans/boundary-docs.md) proposes one folder of records for each boundary. |
| [docs/](docs/README.md) | One folder for each code boundary, holding its records under fixed names with warp points to its code: [rrflowdb](docs/rrflowdb/README.md), [rrflowlsm](docs/rrflowlsm/README.md). The pattern is [pattern.toml](docs/pattern.toml). Two written as the example; the rest follow. |
| [decisions/](decisions/README.md) | The decision records, `NNNN-<subject>.md`, and their index. The one part of this folder that is an authority; checked and indexed by machine. |
| `notes/` | Raw notes: the history and reasons behind a rule. They decide nothing. [The list](notes/README.md). |
| `chats/` | Every owner prompt, one file per UTC day, written by `scripts/dev/prompt_log.py`; and `edits-<day>.md`, each change the owner saved from the plugin's edit window. Not tracked ([how direction is recorded](../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered)). |

## Sessions

| Record | Subject |
|---|---|
| [2026-12-19](sessions/2026-12-19-real-project-scale.md) | The engine on this whole repository: conflicts between writers, indexing speed, the owner's checklist |
| [2026-12-20](sessions/2026-12-20-boundaries-sessions-upgrade.md) | Boundaries and names, the measurement and session plans, an AI client's session recorded, `rrflow upgrade` |
| [2026-12-21](sessions/2026-12-21-workers-fold-restore.md) | Workers with stores of their own and their fold, restores that keep their indexes, organization |
| [2026-12-22](sessions/2026-12-22-editor-view-and-agents.md) | The editor extension under `.ai/vscode/` and four specialist agents |
| [2026-12-23](sessions/2026-12-23-boundary-folders.md) | A folder of records for each boundary under `.ai/docs/`: the pattern, two examples, the check, the view |
| [2026-12-24](sessions/2026-12-24-agents-md-step-one.md) | Step 1 of the `AGENTS.md` plan: raw notes, rules copied to their owners, two decision records; nothing removed |
| [2026-12-25](sessions/2026-12-25-home-shows-reading.md) | Home shows the engine reading a project; `--preview` on the dev launcher; the first PostgreSQL package begun |
| [2026-12-26](sessions/2026-12-26-ci-decision-and-instruction-search.md) | ADR-0012, CI proves the end result; the extension finds instruction files and templates |
| [2026-12-27](sessions/2026-12-27-disk-and-parked-files.md) | 1,073 GiB freed by deleting 65 old build folders; what was parked under `target/` checked against `main` |
