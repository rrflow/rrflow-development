# Draft: the new `AGENTS.md`, for the owner to compare

**State:** a draft (step 3 of [the plan](agents-md.md)), rewritten on 2026-12-24 to the owner's direction of that day: links, organized by taxonomy, every section in one shape. [`AGENTS.md`](../../AGENTS.md) is unchanged. It replaces that file only when the owner says so.

- **Length:** 152 lines, within the 150 to 175 the owner set. Today's file is 282.
- **One shape for every domain:** a summary of at most three sentences, **Go to** (the index of that domain's records), **Then** (at most five deeper links). Only **Limits** is a list, because each of its lines is a rule that holds everywhere.
- **The taxonomy is the one the records already have:** the groups follow the classes in the records' own coordinates (operations, architecture, boundary, decision, reference, objective, roadmap, evidence, research) and each **Go to** is that class's index record.
- **Taken out since the first draft, because they were lists copied from their owners:** the twelve steps, the commands of the checks, the eleven decisions one by one, the ten component pages one by one. Each is one link now.
- **Links:** written here so that they open from this folder (`../../`); in the real file that prefix is dropped and nothing else changes.
- **What the documentation check reads in `AGENTS.md`:** all seven fragments are present, including the journal folder, which stays until step 2 changes the check.
- **Nothing is lost:** confirmed by machine on 2026-12-24, of the 256 non-blank lines of today's `AGENTS.md` every one but two runs also stands, word for word, in the record that owns it or in a note. The two: lines 72 to 74, a pointer that stays as a link here; and lines 180 to 187, which stand in the framework joined into one line.

Everything below the line is the file.

---

# RRFlow engineering instructions

The one instruction entry point for work in this repository, for any AI provider. It holds no rule of its own. Every section is one domain and has the same three parts: a summary of at most three sentences written for the AI that reads it, **Go to** (the index of that domain's records), and **Then** (at most five deeper links). If a line here and the record it links disagree, the record is right and this file is corrected.

## Limits

Pre-release: one implementation, no compatibility, no legacy path, no fallback. These hold in every domain below, and nothing below loosens them.

- **Never force push or rewrite history.** [Repository enforcement](../../docs/operations/ci.md#repository-enforcement)
- **Never push anywhere but `rrflow/rrflow-development`** (remote `development`); `origin` is the official repository. State the destination URL before every push. [Gate J](../../docs/roadmap/rrflow-1.0/gate-j.md)
- **Never push to `main`.** Work lands as a pull request merged on a green gate. [Pull request limits](../../docs/operations/ci.md#pull-request-limits)
- **Never stash, archive or park work** outside a branch with an open pull request. [End](../../docs/operations/agent-sessions.md#end)
- **Never call work done that is not done and verified.** [Claims](../../docs/operations/agent-sessions.md#claims)
- **Never remove or weaken a failing check or test,** or re-run a failure away. [Merge alarms](../../docs/operations/ci.md#merge-alarms)
- **Never print or commit a secret.**
- **Never bring in another product's code, dependency or name.** [Where the pattern comes from](../../docs/architecture/code-structure-and-conventions.md#2-where-the-pattern-comes-from)
- **Never change the version** from `1.0.0`. [Roadmap](../../docs/roadmap/rrflow-1.0.md)

## Work

### Session

Start from the last session record, the questions waiting for the owner and the lessons; do not build past an open question. Say what was read and what was not; a claim about code names the file. A session ends only when `python3 scripts/ci/check_session_end.py` passes.

- **Go to:** [operations](../../docs/operations/README.md)
- **Then:** [session standard](../../docs/operations/agent-sessions.md) · [claims](../../docs/operations/agent-sessions.md#claims) · [machine resources](../../docs/operations/agent-sessions.md#machine-resources) · [end](../../docs/operations/agent-sessions.md#end)

### Change

Read the code, the tests and the diff first, and write the change brief in the pull request description before the work. Verify with the smallest test first, then the owning suite, and report what passed, what failed and what was not run. Record the work as one linked record under `docs/evidence/change-journals/`, then run `python3 scripts/knowledge/render_navigation.py`.

- **Go to:** [change-authoring routine](../../docs/roadmap/rrflow-1.0-execution-map.md#codebase-grounded-change-authoring-routine)
- **Then:** [the twelve steps as they stood](../../.ai/notes/the-twelve-steps.md) · [evidence-record template](../../docs/roadmap/rrflow-1.0-execution-map.md#evidence-record-template) · [implementation traceability](../../docs/roadmap/rrflow-1.0-execution-map.md#implementation-requirements-traceability)

### Landing

One package is one short-lived branch and one pull request, merged when its checks pass on the developer's machine: `python scripts/dev/land.py land`. CI is no condition of a merge until the owner declares a release. This repository-owned pull request and its checks cannot be replaced by a Git, editor, provider, prompt or session hook. An open `merge-blocked` or `Main is red` issue is repaired before new work.

- **Go to:** [CI and runner operations](../../docs/operations/ci.md)
- **Then:** [development gate](../../docs/operations/ci.md#development-gate-and-qualification-matrix) · [pull request limits](../../docs/operations/ci.md#pull-request-limits) · [merge alarms](../../docs/operations/ci.md#merge-alarms) · [why the process is this strict](../../.ai/notes/landing-process-history.md)

### Checks

Before a pull request, run the checks that read what you changed; the gate runs all of them. They are the scripts under `scripts/ci/`, the structure test of `rrd-engine`, the crate's own tests, and the editor plugin's tests. A new file is `git add`ed first, because the structure test reads tracked files.

- **Go to:** [what a machine enforces today](../../docs/architecture/code-structure-and-conventions.md#3-what-a-machine-enforces-today)
- **Then:** [development gate](../../docs/operations/ci.md#development-gate-and-qualification-matrix) · [the plugin's tests](../../.ai/vscode/README.md)

### Owner direction

A durable direction of the owner's is recorded in the current direction record, in engineering terms and never quoted; the rule is the one linked below.

- **Go to:** [the current direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md)
- **Then:** [the rule](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered) · [questions waiting for the owner](../../.ai/questions/)

## Code

### Structure and names

Before creating, moving or naming a file, read sections 1 and 3 of the framework and put the file where section 1 puts it. A file with no place means the framework is extended first, in its own pull request. `rrflow/mx` is the crate to copy.

- **Go to:** [architecture](../../docs/architecture/README.md)
- **Then:** [the pattern](../../docs/architecture/code-structure-and-conventions.md#1-the-pattern) · [workspace map](../../docs/architecture/workspace-map.md) · [the adopted words](../../.ai/decisions/0009-agent-branches-and-merge.md)

### Components

Each part of the engine is a boundary with a folder of records: what it is, where its code is, and its state. Two folders are written, rrflowDB and rrflowLSM; every other part has one page. An upstream library is a reference input: map its behavior to one boundary, and do not copy its tree.

- **Go to:** [boundaries](../../.ai/docs/README.md)
- **Then:** [rrflowDB](../../.ai/docs/rrflowdb/README.md) · [rrflowLSM](../../.ai/docs/rrflowlsm/README.md) · [every component page](../../docs/reference/components/README.md) · [one engine](../../docs/reference/components/one-engine.md) · [the folder pattern](../../.ai/docs/pattern.toml)

### Decisions

A settled architecture question is a decision record; read the one that covers your change before proposing another design. Two govern all work: one engine authority, `RrdEngine`, and free reasoning with a closed contract only where state is saved or an outside effect happens.

- **Go to:** [decisions](../../.ai/decisions/README.md)
- **Then:** [0001, one engine authority](../../.ai/decisions/0001-single-engine-authority.md) · [0002, reasoning and effects](../../.ai/decisions/0002-adaptive-reasoning-governed-effects.md) · [0010, first-party code](../../.ai/decisions/0010-first-party-code-lives-in-this-repository.md) · [0011, generated things](../../.ai/decisions/0011-generated-things-have-one-owner.md)

### Contracts

The stable contracts of the product are reference records, grouped by subject. Durable recall, routine state, outside effects and permission to change something are explicit capabilities composed through `rrd-engine`. A hook or a client holds no rule, state or authority of its own.

- **Go to:** [reference](../../docs/reference/README.md)
- **Then:** [security](../../docs/reference/security/README.md) · [storage](../../docs/reference/storage/README.md) · [query](../../docs/reference/query/README.md) · [data](../../docs/reference/data/README.md) · [protocol](../../docs/reference/protocol/README.md)

## Product

### Identity and plan

`README.md` owns identity, invariants and current maturity; the objective owns the measurable outcomes; the roadmap owns order and completion evidence; the list of open gaps owns what is missing. A supporting record cannot change their status. A verified new deficiency goes into the list of open gaps.

- **Go to:** [the planning chain](../../docs/README.md#the-planning-chain)
- **Then:** [`README.md`](../../README.md) · [objective](../../docs/objectives/rrflow-1.0-alpha.md) · [roadmap](../../docs/roadmap/rrflow-1.0.md) · [open gaps](../../docs/poam/rrflow-1.0-alpha.md)

### Evidence

Existing types, files, compilation and mocks are inventory, not proof. A status changes only with the acceptance evidence its owning record names. Proof of the product is the installed product run on this repository itself.

- **Go to:** [evidence](../../docs/evidence/README.md)
- **Then:** [the owner's direction of 2026-12-17](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-17-the-product-runs-on-the-rrflow-project-itself)

### Other products

One product is the competitor, one is the search reference, and PostgreSQL is what RRFlow deconstructs. None is a model, and none of their code, dependencies or names enters the engine or Connectome; a check fails an engine product file that names one. Adapters for outside systems: [ADR-0013](../decisions/0013-adapters-for-outside-systems.md).

- **Go to:** [research](../../docs/research/README.md)
- **Then:** [where the pattern comes from](../../docs/architecture/code-structure-and-conventions.md#2-where-the-pattern-comes-from) · [0007, PostgreSQL compatibility](../../.ai/decisions/0007-rrflowdb-postgresql-compatibility.md)

## Running

### Install and run

Install, upgrade, back up and restore are a plan and then an apply by digest. Installation and attunement preview everything and switch nothing on without authorisation. The development build is Connectome over this checkout's engine: `python scripts/dev/connectome_dev.py`.

- **Go to:** [deployment](../../docs/reference/deployment/README.md)
- **Then:** [installed lifecycle](../../docs/reference/deployment/installed-lifecycle.md) · [installation and attunement](../../docs/reference/agent-bootstrap.md#installation-and-attunement) · [independent engine](../../docs/reference/agent-bootstrap.md#independent-engine-and-project-integration) · [development loop](../../docs/reference/client/connectome.md#development-loop)

### Connectome

Connectome is the optional UI, a separate repository pinned at `connectome/`; it supplies nothing the engine needs. Its work goes through its own repository's pull requests, and the engine's pointer to it never gets a pull request of its own. A view that needs something the engine lacks means the engine changes first.

- **Go to:** [client](../../docs/reference/client/README.md)
- **Then:** [checkout and boundary](../../docs/reference/client/connectome.md) · [the pointer rule](../../docs/operations/ci.md#the-connectome-pointer-has-no-pull-requests-of-its-own)

## `.ai`

### Records of the work

`.ai` holds what a session reads first and writes last: one session record for a day of work, the questions put to the owner as cards, plans, raw notes, and lessons. Read what the owner changed in the plugin at the start of a turn.

- **Go to:** [what each folder is](../../.ai/README.md)
- **Then:** [how a session uses it](../../.ai/AGENTS.md) · [questions](../../.ai/questions/) · [plans](../../.ai/plans/) · [notes](../../.ai/notes/README.md) · [lessons](../../.ai/lessons.md)

### Specialist agents

Five specialists, each a file that says what it owns, what it does not touch and what it runs.

- **Go to:** [how a session uses `.ai`](../../.ai/AGENTS.md)
- **Then:** [intake](../../.ai/agents/intake.md) · [warden](../../.ai/agents/warden.md) · [security](../../.ai/agents/security.md) · [UI](../../.ai/agents/ui.md) · [normalization](../../.ai/agents/normalization.md)

### Editor plugin

The plugin under `.ai/vscode/` shows the owner the cards, the instructions and the code of a boundary in windows of their own, and takes their answers and edits. `/clyffy show ...` opens a page from a chat.

- **Go to:** [the editor plugin](../../.ai/vscode/README.md)

### Provider files and hooks

`CLAUDE.md` and `GEMINI.md` are one-line forwards to this file and hold no rule. A hook is a thin stub onto one RRFlow command.

- **Go to:** [host hooks](../../docs/reference/agent-bootstrap.md#host-hooks)
- **Then:** [0004, hooks as stubs](../../.ai/decisions/0004-host-hooks-as-alias-stubs.md)
