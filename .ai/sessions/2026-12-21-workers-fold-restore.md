# 2026-12-21: workers with stores of their own, restores, organization

## Asked

- "never restricting AI and the parallel sessions"; "our agents have their own a-sync store/worker while we work out the concurrent writes".
- "Next: make the merge usable", then "go".
- "while I am frustrated you should not break process and we have drifted massively. .ai is not being utilized properly at all. I have zero organization this is chaos right now. That needs to stop."
- Architecture requirements "should be linking to clear named ADRs"; rrflowDB PostgreSQL-compatible; research on Turso; the store for building a project kept apart from the database for serving it.

## Changed

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 637 | merged | The owner's direction of the day against the source | `docs/roadmap/engine-identity-owner-direction-20261130.md` |
| engine 639 | merged | A worker's store folds into the store it forked from | `rrflow/kv/src/repository/runtime/fold.rs`, `rrflow/db/src/fold.rs`, `rrflow/kv/tests/snapshot/fold.rs`, `rrflow/db/tests/fold.rs` |
| engine 640 | merged | `rrflow worker create`, `serve`, `list`, `fold`, `remove` | `rrd/engine/src/engine/installation/worker_store.rs`, `open.rs`, `rrflow/cli/src/installed/working.rs` |
| engine 641 | open | A restored project keeps its indexes; `rrflow worker stop` | `rrflow/kv/src/repository/control.rs`, `rrflow/kv/src/access/index/backfill.rs`, `rrflow/ql/src/index/repository.rs`, `rrd/engine/src/engine/backup.rs`, `rrflow/kv/tests/index_restore.rs` |
| engine 642 | open | The framework names what stands at the root of a boundary | `docs/architecture/code-structure-and-conventions.md` (1.7) |
| this record's pull request | open | `.ai` to the layout of 1.7 | `.ai/` |
| Connectome 195 | merged | Pinned to the engine of 636; what is kept from an AI session is a choice in Access > Policies and preferences | `src/rrflow/configuration.ts`, `src/features/runtime/policies/rules.tsx` |

Later the same day, all merged unless marked:

| Pull request | What | Files that matter |
|---|---|---|
| engine 641 | A restored project keeps its indexes; `rrflow worker stop` | as above |
| engine 642, 643, 644 | The framework's 1.7; `.ai` laid out; ADR-0007 to ADR-0009 and the Turso research | `docs/architecture/code-structure-and-conventions.md`, `.ai/`, `docs/decisions/`, `docs/research/turso-capability-inventory.md` |
| engine 645, 646, 647 | `.ai/questions/`: the first eight questions, the owner's answers, both ways of landing pull requests, the table for `AGENTS.md` | `.ai/questions/2026-12-21-*.md` |
| engine 648 | The research the owner asked for before ADR-0008 | `docs/research/project-data-separation-architecture-research.md` |
| this record's pull request (open when written) | The owner's answers; ADR-0008 and ADR-0009 in the adopted terms | `docs/decisions/0008-project-context-store-and-application-database.md`, `0009-agent-branches-and-merge.md` |

## Decided by the owner that day

- The session record replaces the per-change journal for new work.
- The repository's `AGENTS.md` is shortened to links after its six homeless rules are moved.
- The terms: merge, branch, agent, system catalog, project context store, application database; two stores and a catalog.
- How work is landed and how an AI waits for checks are defaults set in a view, not questions; an AI does not poll.
- A turn is three things, each to be measured: one step of the AI, one exchange, one agent's pass.

## Proven

On a clone of this repository (1,595 files, about 128,000 commits, a 357 MB store), with release builds:

- A worker's store made in 4.1 s. The project and two workers written at once by three processes, 200 commits each: 39.5 to 39.8 commits a second each, against 29.0 each for three writers into one store. Both folds admitted all 200; the project held all 1,400 notes.
- A backup (24 s) restored (168 s) and published over the project: text search and path lookup through the commit indexes gave the same rows before and after, and it took writes.
- A worker's server stopped by request in 204 ms with its writes kept.

## Found by running it

- A worker's store could not open while the project ran (fixed in 640).
- A restored store refused every write when the project had indexes (fixed in 641). Its first fix exceeded the store's 16 MB batch at this size, and its second moved the catalogue revision so publication refused it; both were found only on the clone.
- Building an index over a large existing table fails on one value over 8 MB (open, POAM-105 item 24).
- The default build links C: QuickJS, zstd, lzma and the tree-sitter grammars. It is not pure Rust.

## Went wrong

- An owner message used the engine's earlier product name; a test forbids it outside the lineage records, the gate failed and a merge alarm opened on 637. The quote carries a marked substitution.
- For some minutes every new process on the machine took about a minute to start; a build was stopped by the low-memory guard. A release build takes 10 to 25 minutes here.
- The scripts that ran all of the above are in a session folder that is not kept. They belong in `scripts/dev/real_project/` (framework package 16, not done).

## Open

- Not carried out: the journal rule in `AGENTS.md` and the checks; the six rules moved and `AGENTS.md` shortened; the rename of `worker` and `fold` in code and commands; any view for defaults; roles; flags; measurements; a count of turns.
- Not answered: whether "pure Rust" covers the whole program; whether the earlier product name stays replaced in the quote; what rrflowMX is.

- A fold needs the project stopped, refuses a conflict whole, and carries no objects; a worker does not catch up. Connectome shows no workers.
- Research on Turso returned from a delegated reader and is not yet a research record; no decision record is written for PostgreSQL compatibility, the two purposes, or workers.
- Framework packages 15 to 18: boundary entry points, the real-project scripts, the repository's `README.md` and `AGENTS.md` cut to warp links, decision records.
- No measurement, no person or role in access control, no view of a session's work.
