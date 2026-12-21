# The framework names what stands at the root of a boundary

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/boundary-entry-points-20261221`

**Owner:** [the development framework](../../../architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary), section 4, package 14; the [owner direction of 2026-12-21](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)

**Starting revision:** the branch of pull request 641.

## Change brief

- **Outcome:** the owner, 2026-12-21: "I have zero organization this is chaos right now. That needs to stop. The default Readme, Agents.MD are suppose to be organized warp links stored at the root of each major boundary so they are concise and tailored for AI"; ".ai is not being utilized properly at all"; architecture requirements "should be linking to clear named ADRs".
- **Current behavior:** the framework gave no place to a `README.md` or an `AGENTS.md` below the repository root, to a record of what a session did, or to the scripts that prove the engine on this repository. A file with no place in the framework may not be created.
- **Target behavior:** the framework says what a boundary is, which two files stand at its root and what each holds, how `.ai/` is laid out, where the real-project scripts live, and that an architecture requirement is a decision record. Nothing is created yet.
- **Scope:** `docs/architecture/code-structure-and-conventions.md`: 1.1, a new 1.7, two rows of section 3, packages 14 to 18 of section 4. No code, no check.
- **Failure oracle:** none executable: this package is the rule. The checks come with package 15.
- **Research, trace and debugging decisions:** none.
- **Stop conditions:** creating any of the files; changing the repository's `AGENTS.md`. Neither was done.

## What was read

Sections 1 and 3 of the framework, whole. `architecture.toml` (header and limits). `docs/architecture/workspace-map.md` (its generated form and what it draws on). `.ai/README.md`. `docs/decisions/README.md`. `docs/research/README.md` (naming). The list of files at the root of each crate and top-level folder.

## What it decides

| Question | Answer in 1.7 |
|---|---|
| What is a boundary | the repository, each crate, and `sdks/`, `scripts/`, `deploy/`, `docs/`, `.ai/` |
| What stands at its root | `README.md` (at most 60 lines) and `AGENTS.md` (at most 40): links to owning records, no rules of their own |
| Who writes a crate's | a generator, from `Cargo.toml`, `architecture.toml`, the crate's subjects, its component page and the decision records that name it |
| What `.ai/` holds | `README.md`, `AGENTS.md`, `lessons.md`, `sessions/`, `plans/`, and the untracked `chats/` |
| Where the real-project scripts live | `scripts/dev/real_project/` |
| Where an architecture requirement is written | a decision record named for its subject, linked from the direction record and from the boundaries it binds |

## Not done

- Everything 1.7 describes: packages 15 to 18.
- The line limits are a first choice; no file has been written against them yet.
- Whether the per-change journals under `docs/evidence` stay is still the owner's open decision (section 5, item 1); a session record does not replace them here.
