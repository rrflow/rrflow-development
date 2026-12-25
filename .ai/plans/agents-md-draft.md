# Draft: the new `AGENTS.md`, for the owner to compare

**State:** a draft (step 3 of [the plan](agents-md.md)). [`AGENTS.md`](../../AGENTS.md) is unchanged. It replaces that file only when the owner says so.

- **Length:** 150 lines, within the 150 to 175 the owner set. Today's file is 282.
- **Links:** written here so that they open from this folder (`../../`); in the real file that prefix is dropped and nothing else changes.
- **What the documentation check reads in `AGENTS.md`:** all seven fragments are present, including the journal folder, which stays until step 2 changes the check.
- **Confirmed by machine on 2026-12-24:** of the 256 non-blank lines of today's `AGENTS.md`, every one but two runs also stands, word for word, in the record that owns it or in a note. The two: lines 72 to 74, a pointer that stays as a link here; and lines 180 to 187, which stand in the framework joined into one line.

Everything below the line is the file.

---

# RRFlow engineering instructions

The one instruction entry point for work in this repository, for any AI provider. It holds no rule of its own: each line is a few words and a link to the record that owns the rule. If a line here and its owner disagree, the owner is right and this file is corrected. Pre-release: there is one implementation, no compatibility, no legacy path and no fallback.

## Never

- **Force push or rewrite history.** [Repository enforcement](../../docs/operations/ci.md#repository-enforcement)
- **Push anywhere but `rrflow/rrflow-development`** (remote `development`). `origin` is the official repository and is not pushed until [Gate J](../../docs/roadmap/rrflow-1.0/gate-j.md) passes and the owner authorizes that exact promotion. State the destination URL before every push.
- **Push directly to `main`.** Work lands as a pull request merged on a green gate. [Pull request limits](../../docs/operations/ci.md#pull-request-limits)
- **Stash, archive or park work** outside a branch with an open pull request. [Session end](../../docs/operations/agent-sessions.md#end)
- **Call work done that is not done and verified.** Say what passed, what failed and what was not run. [Claims](../../docs/operations/agent-sessions.md#claims)
- **Remove or weaken a failing check or test,** or re-run a failure away. [Merge alarms](../../docs/operations/ci.md#merge-alarms)
- **Print or commit a secret.**
- **Bring in another product's code, dependency or name.** [Where the pattern comes from](../../docs/architecture/code-structure-and-conventions.md#2-where-the-pattern-comes-from)
- **Change the version** from `1.0.0`. [Roadmap](../../docs/roadmap/rrflow-1.0.md)

## Read first

- [The development framework](../../docs/architecture/code-structure-and-conventions.md), sections 1 and 3, before creating, moving or naming any file.
- [The workspace map](../../docs/architecture/workspace-map.md): what exists and where.
- [The last session record](../../.ai/README.md): what was asked, changed, proven and left open.
- [The questions waiting for the owner](../../.ai/questions/): do not build past one.
- [The lessons](../../.ai/lessons.md): mistakes that became rules.
- [The session standard](../../docs/operations/agent-sessions.md): how a session starts, claims results, uses the machine and ends.

## How to work

The steps as they stood are kept in [a note](../../.ai/notes/the-twelve-steps.md). Each is owned by the [change-authoring routine](../../docs/roadmap/rrflow-1.0-execution-map.md#codebase-grounded-change-authoring-routine) or the [session standard](../../docs/operations/agent-sessions.md).

1. Read `README.md`, its owner link, then the worktree, the code, the tests and the diff.
2. Keep unrelated changes of the owner's; keep each change coherent.
3. Build on the `rrd-engine` composition boundary; no provider-specific state. [ADR-0001](../../.ai/decisions/0001-single-engine-authority.md)
4. Keep every build, install and run dependency in the repository. [ADR-0010](../../.ai/decisions/0010-first-party-code-lives-in-this-repository.md)
5. Before touching installation, attunement, scaffolding or an adapter: [independent engine and project integration](../../docs/reference/agent-bootstrap.md#independent-engine-and-project-integration).
6. Write the change brief in the pull request description before the work.
7. Record the work: one linked record under `docs/evidence/change-journals/`, then `python3 scripts/knowledge/render_navigation.py`. [Evidence-record template](../../docs/roadmap/rrflow-1.0-execution-map.md#evidence-record-template)
8. Verify with the smallest test first, then the owning suite.
9. Report what passed, what failed and what was not run.
10. Existing types, files and mocks are inventory, not proof.
11. Before deleting, moving or rewriting code: [implementation traceability](../../docs/roadmap/rrflow-1.0-execution-map.md#implementation-requirements-traceability).
12. One implementation: carry behavior and tests to the canonical boundary, then remove the other path.

## Process and checks

- **One package, one short-lived branch, one pull request,** merged when `pipeline / ci-gate` is green: `gh pr merge <n> --auto --merge`. [CI and runner operations](../../docs/operations/ci.md)
- **The gate is the process.** This repository-owned pull-request and candidate-CI gate cannot be replaced by a Git, editor, provider, prompt or session hook. [Development gate](../../docs/operations/ci.md#development-gate-and-qualification-matrix)
- **A failure is loud.** An open `merge-blocked` or `Main is red` issue is repaired before new work. [Merge alarms](../../docs/operations/ci.md#merge-alarms)
- **What a machine checks on a pull request.** [Pull request limits](../../docs/operations/ci.md#pull-request-limits)
- **A session ends** only when `python3 scripts/ci/check_session_end.py` passes. [End](../../docs/operations/agent-sessions.md#end)
- **Owner direction is recorded, not remembered.** [The rule](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered); [the current record](../../docs/roadmap/engine-identity-owner-direction-20261130.md)
- **Why the process is this strict.** [A note](../../.ai/notes/landing-process-history.md)

## Checks to run before a pull request

Run the ones that read what you changed; the gate runs all of them. What each enforces: [framework, section 3](../../docs/architecture/code-structure-and-conventions.md#3-what-a-machine-enforces-today).

- `python3 scripts/ci/check_documentation.py`: record headers, owners, links, the boundary pattern.
- `python3 scripts/knowledge/render_navigation.py`: the generated indexes.
- `python3 scripts/ci/check_architecture.py`: crates, layers, forbidden names.
- `python3 scripts/ci/check_code_shape.py` and `check_read_closure.py`: file size and listed patterns, none grown.
- `python3 scripts/ci/check_selected_tests.py`: every test the gate selects by name still exists.
- `python3 scripts/ci/check_workflow.py`: the workflows keep their policy.
- `cargo test -p rrd-engine --test workspace_architecture`: names and tracked files. A new file is `git add`ed first.
- `cargo test -p <crate>`, then the owning suite; `cargo clippy --workspace --exclude rrd-client --all-targets -- -D warnings`.
- `node --test .ai/vscode/model.test.js .ai/vscode/present.test.js .ai/vscode/instructions.test.js .ai/vscode/code.test.js .ai/vscode/extension.test.js`: the editor plugin.

## Structure and names

- **Where a file goes, and what it is called.** [Framework, section 1](../../docs/architecture/code-structure-and-conventions.md#1-the-pattern)
- **What a machine enforces.** [Framework, section 3](../../docs/architecture/code-structure-and-conventions.md#3-what-a-machine-enforces-today)
- **A file with no place** means the framework is extended first, in its own pull request.
- **The crate to copy** is `rrflow/mx`. [Workspace map](../../docs/architecture/workspace-map.md)
- **The adopted words:** agent, branch, merge, system catalog, project context store, application database. [ADR-0008](../../.ai/decisions/0008-project-context-store-and-application-database.md), [ADR-0009](../../.ai/decisions/0009-agent-branches-and-merge.md)
- **A folder of records for each boundary.** [The pattern](../../.ai/docs/README.md), enforced from [`pattern.toml`](../../.ai/docs/pattern.toml)
- **An upstream library is a reference input, not architecture.** Map its behavior to one RRFlow boundary; do not copy its tree and rename it. [How it may be adapted](../../docs/architecture/code-structure-and-conventions.md#2-where-the-pattern-comes-from)

## Decisions

The list with each record's state: [decision records](../../.ai/decisions/README.md).

- [0001](../../.ai/decisions/0001-single-engine-authority.md): one engine authority, `RrdEngine`.
- [0002](../../.ai/decisions/0002-adaptive-reasoning-governed-effects.md): reasoning is free; a closed contract begins where state is saved or an outside effect happens. No schema of thought.
- [0003](../../.ai/decisions/0003-configurable-engram-organisation.md): how engrams are organised is configurable.
- [0004](../../.ai/decisions/0004-host-hooks-as-alias-stubs.md): an editor's or provider's hook is a thin stub onto one RRFlow command.
- [0005](../../.ai/decisions/0005-second-brain-personal-and-org-engrams.md): the second brain lives in personal and organisation engrams.
- [0006](../../.ai/decisions/0006-scoped-policies-and-preferences.md): policies and preferences are scoped.
- [0007](../../.ai/decisions/0007-rrflowdb-postgresql-compatibility.md): rrflowDB is PostgreSQL-compatible.
- [0008](../../.ai/decisions/0008-project-context-store-and-application-database.md): a project has a context store and an application database.
- [0009](../../.ai/decisions/0009-agent-branches-and-merge.md): agents write in branches, and a branch is merged.
- [0010](../../.ai/decisions/0010-first-party-code-lives-in-this-repository.md): everything first-party lives in this repository.
- [0011](../../.ai/decisions/0011-generated-things-have-one-owner.md): generated things have one owner and are never an authority.

## Product and direction

- [`README.md`](../../README.md): identity, invariants, current maturity, and the link to each subject's owner.
- [Alpha objective](../../docs/objectives/rrflow-1.0-alpha.md): the measurable outcomes.
- [Roadmap](../../docs/roadmap/rrflow-1.0.md): dependency order, completion evidence, the release checklist.
- [Open gaps](../../docs/poam/rrflow-1.0-alpha.md): the remediation ledger. A verified new deficiency goes here.
- [The planning chain](../../docs/README.md#the-planning-chain): which of these owns what.
- [Owner direction, current record](../../docs/roadmap/engine-identity-owner-direction-20261130.md): the owner's words, by day.
- **What RRFlow is measured against:** one product is the competitor, one the search reference, and PostgreSQL is what RRFlow deconstructs; none is a model. [Framework, section 2](../../docs/architecture/code-structure-and-conventions.md#2-where-the-pattern-comes-from)

## Components

Records for a component are moving to [`.ai/docs/<component>/`](../../.ai/docs/README.md); two are written.

- rrflowDB, the database as a whole: [records](../../.ai/docs/rrflowdb/README.md), [page](../../docs/reference/components/rrflowdb.md)
- rrflowLSM, bytes on disk: [records](../../.ai/docs/rrflowlsm/README.md), [page](../../docs/reference/components/rrflowlsm.md)
- rrflowKV, keys and records: [page](../../docs/reference/components/rrflowkv.md)
- rrflowTX, time and transactions: [page](../../docs/reference/components/rrflowtx.md)
- rrflowMX, the in-memory leaf: [page](../../docs/reference/components/rrflowmx.md)
- rrflowCLD, cold columnar storage: [page](../../docs/reference/components/rrflowcld.md)
- rrflowQL, the query language: [page](../../docs/reference/components/rrflowql.md)
- rrflowCX, connectors to outside systems: [page](../../docs/reference/components/rrflowcx.md)
- rrflowDS, documents: [page](../../docs/reference/components/rrflowds.md)
- Vector search: [page](../../docs/reference/components/vector-search.md)
- How they run as one engine: [one engine](../../docs/reference/components/one-engine.md); [all components](../../docs/reference/components/README.md)

## Running and installing

- **The development build** is Connectome over this checkout's engine: `python scripts/dev/connectome_dev.py`. [Development loop](../../docs/reference/client/connectome.md#development-loop)
- **Install, upgrade, back up, restore:** plan, then apply by digest. [Installed lifecycle](../../docs/reference/deployment/installed-lifecycle.md)
- **Installation and attunement** preview everything and switch nothing on without authorisation. [Agent bootstrap](../../docs/reference/agent-bootstrap.md#installation-and-attunement)
- **Proof is the installed product run on this repository itself,** not a small fixture. [Owner direction, 2026-12-17](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-17-the-product-runs-on-the-rrflow-project-itself)
- **Machine limits** for builds and tests. [Machine resources](../../docs/operations/agent-sessions.md#machine-resources)

## Connectome

- **A separate repository,** pinned at `connectome/`; it supplies nothing the engine needs. [Checkout and boundary](../../docs/reference/client/connectome.md)
- **Its work** goes through its own repository's pull requests.
- **The engine's pointer to it** never gets a pull request of its own. [The rule](../../docs/operations/ci.md#the-connectome-pointer-has-no-pull-requests-of-its-own)
- **A view that needs something the engine lacks** means the engine changes first.

## `.ai`

- [What each folder is](../../.ai/README.md); [how a session uses it](../../.ai/AGENTS.md)
- [Sessions](../../.ai/README.md): one record a day of work.
- [Questions](../../.ai/questions/): what is put to the owner, as cards.
- [Plans](../../.ai/plans/); [notes](../../.ai/notes/README.md); [lessons](../../.ai/lessons.md)
- Specialist agents, each with what it owns, what it does not touch and what it runs:
  - [warden](../../.ai/agents/warden.md): structure, names, checks and gates.
  - [security](../../.ai/agents/security.md): who may do what: principals, grants, credentials, the audit chain.
  - [UI](../../.ai/agents/ui.md): Connectome and the editor plugin.
  - [normalization](../../.ai/agents/normalization.md): one word for one thing: the adopted terms, names, records that do not repeat each other.
- [The editor plugin](../../.ai/vscode/README.md): shows all of it and takes the owner's answers.

## Provider files and hooks

- `CLAUDE.md` and `GEMINI.md` are one-line forwards to this file and hold no rule.
- A hook holds no rule, state or authority. [Host hooks](../../docs/reference/agent-bootstrap.md#host-hooks)
