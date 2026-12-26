# 2026-12-26: a decision record for CI, and the search for instruction files

## Asked

- "locked in?"
- "you understand we are building sqlite functionality natively in rust for our rrflowdb"
- "no postgres is absolutely fine, my problem is this. I am realizing that CI is not being done properly, it is wrong and it is not even properly all about us having this end result [...]"
- "but you understand that postgres is wrong in that we are not using postgres [...] are you drifting?"
- "so first. The CI itself and tests yes we need an ADR that will ensure. Also right now when I type a prompt, what is injected as your instructions. Can we extend this one extension [...]"

Each is whole in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-26-sqlite-functionality-natively-in-rust-in-rrflowdb).

## Changed

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 679 | merged | the owner's words on SQLite, two readings | the direction record |
| engine 680 | merged | the owner's words: PostgreSQL is not what is being built | the direction record |
| this record's pull request | open | ADR-0012; the extension's sixth view | `.ai/decisions/0012-ci-proves-the-end-result.md`, `.ai/vscode/strays.js`, `.ai/vscode/extension.js`, `.ai/vscode/package.json` |

## Found on the way

- The session had drifted: a day went to the PostgreSQL profile's cases while the core the owner describes did not move. Said to the owner; the PostgreSQL clients are not next.
- CI has 16 jobs and none runs the end result. The table in ADR-0012 says so line by line, with what the session did and did not examine.
- The search finds no stray on this repository: nine instruction files where they are expected, two templates. Git's own list of tracked files agrees on the instruction files.
- A test found a fault in the search before it shipped: `.ai/agents/README.md`, an index, was taken for an agent's instructions.
- Two journals were taken for templates because their names contain the word; a name now counts only when it ends in it.

## Proven

- The extension's tests: 42 pass, among them a walk of a made-up project that finds a stray three folders down, skips `node_modules`, and remembers what it found.
- The search over this repository: 845 folders in 43 steps of 20, 78 ms in all.

## Not done

- The extension was not looked at in the editor by the session; it was installed for the owner to open.
- The outcomes file, the check that reads it and the real-project lane of ADR-0012.
- Where a decided scope is recorded; the templates' taxonomy.

## Later the same day: the research and the plan for memories, tables and vectors

Asked: "it should be optional and only ran when truly necessary. I need to have the plans to have pure rust where i can have memories saved, columns and rows for my db to then work with vectorDB if research is lost or not clearly found it needs to be deep researched and planned out with strict practices".

Done, in one pull request of records: ADR-0012 now says the real-project run is started by a person and is never part of the gate; three read-only searches of the repository; five researchers on primary sources and a sixth who wrote [the research record](../docs/rrflowdb/research/memories-tables-vectors-architecture-research.md) from their notes; [the plan](../docs/rrflowdb/plans/memories-tables-vectors-pure-rust.md), proposed and waiting for the owner.

A record of 2026-12-21 was wrong and is corrected: it said the storage crates link no C. rrflowLSM depends on `ring`. Checked by the session in the source and with `cargo tree`.

Checked by the session on this build: the C compressor reaches the query code through `datafusion-datasource`, whose default features are on; `datafusion` itself is already built with defaults off.

Not done: nothing in the plan is built. The research was read through a summarising fetcher and its quotes were not re-read at the source. The searches' findings, other than the two above, were not checked again by the session.
