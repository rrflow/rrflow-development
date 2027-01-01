# Development framework: structure and conventions

**Status:** active standard; rewritten 2026-11-28 on the owner's order to establish one opinionated framework before any new code. It replaces the alignment plan of 2026-11-25 that stood in this record; that text is in Git history
**Coordinate:** `rrflow://rrflow-instance/data/architecture/code-structure-and-conventions`
**Owner:** the folder layout, file and folder names, size limits, module, error, configuration and dependency rules for the engine workspace and Connectome, and how each rule is enforced
**Measured at:** engine `main` `4bfa78ec3`, Connectome `c39d8888`, 2026-11-28

The owner's words: "truly boring predictable platform industry folder and file names", "patterns repeated", "framework being built opinionated", "schemas are minimum requirements", folders "allowed to go 4 deep for now", "configurations properly grouped". A rule without a check that fails CI is not a rule; section 3 says which rules have one today.

How to use this record: before creating, moving or naming a file, find its place in section 1. If it has no place there, the framework is extended here first, in its own pull request.

## 1. The pattern

### 1.1 Repository

```
rrflow/<component>/   the product's components                package rrflow-<component>
rrd/<part>/           the daemon (RRD), the running service   package rrd-<part>
lab/<part>/           measurement from outside the product    package rrflow-lab-<part>
sdks/<language>/      generated language clients
deploy/               deployment manifests
scripts/              CI and repository tooling
docs/                 owning records, reference, evidence
connectome/           the UI, a submodule with its own repository
connectome-ml/        ConnectomeML (planned, owner 2026-12-04): Connectome's own model orchestration, calling the engine's public contract
architecture.toml     every crate, what it may use, and the limits
.ai/                  working records of AI-assisted engineering (1.7)
.claude/              one AI client's stubs onto .ai/ and scripts/ (1.7); not a boundary
```

A crate sits exactly one folder below its group and is named for it. `architecture.toml` is the only hand-written list of crates.

### 1.2 Components and what each may use

The owner's table of 2026-11-26, with the owner's renaming of 2026-12-20: the cluster row was rrflowCX and is rrflowDS, and rrflowCX is the knowledge paths. `rrflow-core` (shared types) may be used by all of them.

| Component | Crate | Owns | May use |
|---|---|---|---|
| rrflowLSM | `rrflow/lsm` | hot disk persistence | none |
| rrflowCLD | `rrflow/cld` | cold and warm columnar storage | none (`rrflow/arrow` for row types) |
| rrflowMX | `rrflow/mx` | in-memory working state | none |
| rrflowTX | `rrflow/tx` | timestamps, read stamps, commit, conflicts | lsm, mx |
| rrflowKV | `rrflow/kv` | key-value routing across memory, hot and cold (the routing across tiers is not built) | tx, lsm, cld, mx |
| rrflowDS | `rrflow/ds` | cluster transport, consensus, replication; compute nodes over object storage | kv, tx |
| rrflowCX | `rrflow/cx` | knowledge paths to other stores | not stated by the owner; the code uses core and vector search |
| rrflowQL | `rrflow/ql` | lexer, parser, planner, execution | kv, tx, mx |
| rrflowDB | `rrflow/db` | the multimodal coordinator | all of the above |

The daemon is `rrd/engine` (composition), `rrd/server` (network surface), `rrd/contract` and `rrd/client` (how a caller reaches it). Nothing else carries `rrd-`.

Each component has one page under [`docs/reference/components/`](../reference/components/README.md): what it is, what it owns and may use beside what the code does, its public surface, how a write and a read pass through it, its settings, what it is compared with, how it is proven, and what is not built (owner, 2026-12-03). A pull request that changes what a page describes corrects the page.

In the owner's words ([owner direction](../roadmap/engine-structure-owner-direction-20261129.md)):

- rrflowKV: "A low-level, versioned, embedded, ACID-compliant, key-value database for Rust" (2026-11-25).
- rrflowTX: "TT transaction time" (2026-11-25); "as fast as fast as fast as possible […] hudnreds thousands of questios", with "default rulings we can over[ride]" that the devtools tune (2026-11-28). Its `config.rs` holds those defaults.
- rrflowDS, then named rrflowCX: "connections distrubuted services so we can scale", for a hosted offering with free and paid tiers (2026-11-25). "rrflowDS separetes stateless compute nodes from object storage S3/azure blobs/GCS/ multi node clusters" (2026-12-19).
- rrflowCX: "knowledge paths i.e you are migrating from surrealDB or have pinecone nexus, qdrant, you can conect these and extend your reasoning/RAG capabilities and reach" (2026-12-19); "rename to DS and then create the knowledgepaths as CX" (2026-12-20).
- rrflowMX: two owner statements disagree, "a memory and knowledge layer for AI agents" (2026-11-25) and the table above (2026-11-26); "our vectorDB MX" (2026-11-30) may be a third, or a list of two parts ([owner direction](../roadmap/engine-identity-owner-direction-20261130.md)). `rrflow/mx` follows the table until the owner rules (section 5).

### 1.3 Inside every crate

```
<group>/<folder>/
  Cargo.toml
  src/
    lib.rs            module declarations and re-exports only, at most 200 lines
    error.rs          the crate's one Error enum and `pub type Result<T>`
    config.rs         every tunable of the crate with its default; absent when there is none
    <subject>.rs      one subject: its public surface
    <subject>/        the subject's parts
      config.rs       the subject's tunables, when it has its own
      <part>.rs
      tests.rs        unit tests of the subject
    dev/              debug and inspection code used only to develop the crate, behind the
                      `dev` feature. The trace of a request is product code (1.5, C15)
  tests/              tests that use only the public API
  benches/  examples/
```

- `rrflow/mx` is the reference: the first crate written to this layout from its first file. A new crate copies it.
- Four names have a fixed meaning in every crate: `lib`, `error`, `config`, `tests`. Every other file or folder is named for its subject, as a noun a platform engineer would use (`store`, `segment`, `index`, `commit`, `snapshot`, `planner`).
- A file sits at most four folders below `src/`, `tests/`, `benches/` or `examples/`.
- No `mod.rs`, no `#[path]`. A module is `name.rs`, or `name.rs` plus `name/`.
- Never `utils`, `common`, `helpers`, `misc`, `kernel`, `foundation`, `shared` or `base`. If the honest name is "things other code needs", the contents belong to their owners.
- Nothing is re-exported from a second crate to keep an old path alive. A user names the crate that owns the type.
- A rename or a move happens in one pass. The compiler and the tests show what broke, and it is fixed in the same branch.

Three kinds of code, each with one place (the owner's "golden patterns for our services, and utils and app wide for feature specific", 2026-11-25):

- **A service** is a running process or the part of one that owns its lifecycle. It belongs to the daemon, `rrd/`, and follows 1.6.
- **Code that more than one subject uses** lives in the lowest crate that owns its subject and is named for that subject. In Rust a crate is the unit of sharing, so no folder is named for being shared. In Connectome it lives in the `ui` or the `shared` layer (1.5), the only place the word is used.
- **Code for one feature** stays in that feature's folder with its tests, colocated.

### 1.4 Configuration

- A tunable is declared once, in the `config.rs` of the crate or subject that reads it, as a typed field with a default.
- The module is named `config`. Not `configuration`, `settings` or `options`.
- A component owns its own defaults. The daemon composes them and is the only place a default is overridden from a file, the environment or an operation.
- Not built: one file an operator can open that shows every tunable, grouped by component. Section 5, decision 2.

### 1.5 Connectome

The UI mirrors the engine. A feature is one area of a project, named for the part of the engine it shows; inside it, one folder for each view, holding everything that view needs. The areas are the routes' own: `access`, `activity`, `engine`, `knowledge`, `query`, `reasoning`, `system`, `overview`, and `workspace` for the application's own pages. Below the features is `project`, the open project that two or more areas stand on. Connectome's `STRUCTURE.md` has the table of which area shows which Rust and which views each area holds.

This is the one statement of a view's shape. The lists of features of 2026-11-28 and 2026-12-11 that stood here, and the rule that a subject's files sit in a feature's `components/`, `hooks/`, `services/` and `state/`, are replaced by it; they are in Git history.

```
src/
  app/                        the composition root: entry, providers, the router
  routes/                     one file for each address, generated from the views' declarations
  sections/                   a block composed from two or more areas (C13)
  features/<area>/
    area.json                 the area's declaration: its place on the rail
    <view>/
      view.json               the view's declaration: its tab, what it needs, where it leads
      ui/                     what renders
        <View>.page.tsx       the entry: takes no props
        <Part>.section.tsx    a part that reads data through the view's model
        <Part>.tsx            a part that only renders what it is given
        <Part>.recipe.ts      the style recipe of the component it is named for
      model/                  state and pure logic; reads the project context
        use<View>.ts
      api/                    this view's calls to the engine
        <view>.queries.ts
  devkit/                     panels for developing Connectome itself (C15)
  project/                    the open project every area stands on
  shell/  navigation/         the window's frame; where the application can go
  ui/                         the component library: one primitive for each kind of element (C12)
  editor/  platform/          the code editor; the desktop and browser adapters
  rrflow/                     the engine's client and its types
  config/  shared/            settings; cross-cutting code with no subject
src-tauri/src/                the same crate pattern as 1.3
```

A view's `ui/`, `model/` and `api/` hold files and no folders, so a file sits at most four folders below `src/`. A view that outgrows a folder (more than 12 source files) is split into two views. `components`, `hooks`, `services` and `state` are not folder names. A view has no `index` file.

**The entry contract of a view.** Inside a view, imports run `ui/` to `model/` to `api/` and never back:

- The route of a view is generated from its `view.json`. It imports `ui/<View>.page.tsx` and nothing else from the view; no route file is written by hand.
- `ui/` imports the rendering layers (`ui`, `editor`), `shared`, and its own `model/`. It never imports `rrflow` or its own `api/`, for a type either: `model/` names the shapes `ui/` renders.
- `model/` reads the project context from `project/` (the connection, the session key, session gating), reads the address from `navigation`, and calls its own `api/`. It never imports `rrflow`.
- `api/` is the only folder of a view that imports `rrflow`, the engine client layer. It imports nothing else of the view.
- A page takes no props. Where one page is shown at several addresses, or reads a value from the address, its `model/` reads that value by name from the string-keyed form `navigation` gives (the address's parameters and what follows `?`), and `view.json` declares each name under `params`. A feature may not import `routes`, so a page never reads a route's own typed search.

| Id | Rule |
|---|---|
| C1 | Dependencies run one way, downward, through the layers Connectome's `structure.json` declares. A feature never imports another feature; what two features need together is composed above them, in a section (C13). The rule is one value in the declaration (`never`; `through-index` is the other), and it is `never` |
| C2 | arktype is the only runtime schema library. Engine schemas are generated, never hand-copied. Every `JSON.parse`, configuration load and import is validated |
| C3 | The configuration store has one schema with versioned migrations. A load that fails validation is reported, never silently patched |
| C4 | TS and TSX files have at most 400 lines |
| C5 | Area and view folders are kebab-case; a component is `PascalCase.tsx`, a hook `useThing.ts`, a schema `thing.schema.ts`; one component per file; no `index.tsx` except an area's `index.ts`, which no other area may import while C1 is `never`. A file's kind is in its suffix: `.page.tsx` for the one component a route shows, `.section.tsx` for a block that reads data, `.recipe.ts` beside the component it styles and carrying its name, `.queries.ts`, `.schema.ts`, `.store.ts` |
| C6 | No screen is deleted before its replacement reproduces it (`tests/visual/PARITY.md`) |
| C7 | Every setting is rendered from its schema: no hand-written settings form |
| C8 | The dev UI shows measured values from the engine, never a placeholder |
| C9 | Cross-cutting code is not a starting place. A file is in a cross-cutting layer (`ui`, `shared`) only when two or more boundaries already use it; with one user it stays with that user. A boundary is a layer or, inside `features`, one feature |
| C10 | Three kinds of interface code are told apart by what they do, not by size: a page is what a route shows, and takes no props; a section is a block that reads data through its view's `model/`; a component shows what it is given and reads nothing |
| C11 | A view is the folder above and keeps the entry contract. A view's `ui/` folder is not the `ui` layer. The checker tells them apart by position alone: a file's layer is its first folder below `src/`, so `src/features/<area>/<view>/ui/` is in the layer `features` and the boundary `features/<area>`, and an import is judged by the path it resolves to (`~/ui/...` is the layer; `./` and `../model/` stay inside the view) |
| C12 | The `ui` layer holds one primitive for each kind of element (a view's page frame, figures, a table of records, the detail of one thing, an explanation at the pointer, a notice, a form field, a status, inner tabs, two panes, the steps of a trace, preview then apply, work in progress) and nothing about one subject. A view composes primitives; it does not lay out its own. Code that several areas and `project` use is never moved into a feature, because `project` may not import a feature and a feature may not import another. Decided from the importers on 2026-12-29: `ui/graph` (drawing a graph it is given; three areas and `project` use it) and `ui/inspector` (the inspector panel and its open state; two areas, `project` and `ui` itself use it) stay in `ui`. `ui/change` and `ui/writes` call the engine's session to preview and apply, so they are subject code: they go to `project/change` and `project/writes`, and what is left in `ui` is the primitive that shows a preview it is given |
| C13 | `sections/` holds what is composed from two or more areas: `src/sections/<name>/<Name>.section.tsx` and what only it needs. It imports features and the layers below; only a route imports it. The folder is created by the pull request that adds the first such composition and not before; a view shown by a section names it in its `view.json` |
| C14 | Navigation is generated from one declaration for each view (`view.json`) and one for each area (`area.json`), whose fields `structure.json` declares; nothing about a view's tab, tooltip, title, address, needs or aliases is typed anywhere else. A view opens as a tab, a window or an overlay, as its declaration says. Every view shows one way back, then the avenues of its own boundary (1.7): the way back is generated (the view's area, and the view the reader came from when the window knows it); the avenues are the `leads_to` of its declaration. A `leads_to` that names no view fails; a view that three or more views lead to is reported; a view that no area's tabs and no `leads_to` reach is an orphan and fails |
| C15 | The trace of a request is product code, not development tooling. What the engine returns for a request and the view and primitive that show it are in every build and sit with their subjects (`query/editor`, the `ui` layer). `devkit`, and `dev/` in a crate (1.3), hold only code for developing the product itself |

Connectome's `structure.json` is the machine-readable form of C1, C5, C9, C11 to C14 and the folder limit; `scripts/check-structure.mjs` enforces it in `pnpm check`; `STRUCTURE.md` there is how these rules read in that repository. Whether the cross-cutting folder keeps the name `shared`, which 1.3 bans for engine crates, is not settled; see [the owner direction](../roadmap/engine-identity-owner-direction-20261130.md).

**A rule is turned on with a baseline, never with an exemption.** On 2026-12-29 no view has a `view.json`, and eight view folders are named `components`, `hooks`, `services` or `state`. The checks of C11, C13 and C14 are turned on in the pull request that moves the first view (`query/editor`) into the pattern. On that day every view not yet in the pattern is written once to the list of recorded breakages (`structure-baseline.json`), which may only shrink; a view leaves the list in the pull request that moves it. No rule gets an exempt folder to make today's tree pass.

An area is added here first, in its own pull request. A view is added by its `view.json`, in an area that exists.

### 1.6 Processes

The owner, 2026-11-25: "separate clean processes and ability to pause services to patch or stop clearly".

- One process per project instance, never a shared namespace (section 9). **Replaced by the owner on 2026-12-03, not yet rebuilt:** one running engine serves several projects, each in a namespace ([owner direction](../roadmap/engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03), [POAM-098](../poam/rrflow-1.0-alpha/poam-098.md)). A process of its own stays a choice for each project, behind one router (owner, 2026-12-04); each project has its own storage directory. `main` still runs one process for each project.
- Every service has one lifecycle state type: `starting`, `serving`, `paused`, `draining`, `stopped`. Pause (to patch), resume, drain and stop are operations on it, and the only way a service changes state.
- The lifecycle code lives in one `lifecycle` subject in `rrd/engine`; components do not start or stop themselves.

Not built: start, serve, register and stop exist; pause, resume and drain do not, and managed instances are not registered or stoppable in every form ([POAM-088](../poam/rrflow-1.0-alpha/poam-088.md)).

### 1.7 Entry points at a boundary

The owner, 2026-12-21: "The default Readme, Agents.MD are suppose to be organized warp links stored at the root of each major boundary so they are concise and tailored for AI." And: "my requirements that discussed architecture, that should be linking to clear named ADRs and folders properly organized".

A **boundary** is the repository; each crate (`rrflow/<component>`, `rrd/<part>`, `lab/<part>`); and each top-level folder that is not a group of crates: `sdks/`, `scripts/`, `deploy/`, `docs/`, `.ai/`. Connectome is a repository of its own and follows the same rule there.

Every boundary has two files at its root:

```
README.md    what this boundary is, for a person or an AI arriving: one sentence, what it owns,
             what it may use, its parts, and links. At most 175 lines.
AGENTS.md    what an AI working inside reads and runs: the records that govern this boundary,
             in reading order; the commands that prove a change here; the decisions that bind it.
             At most 175 lines.
```

- **Its size and order are the owner's** (2026-12-22): "concise instructions, 150-175 lines warpoints/ grouped by taxonomy". The repository's `AGENTS.md` is 150 to 175 lines, its links grouped under the taxonomy's headings (process, structure, decisions, product, each component). A crate's entry points are far shorter. The limits of 60 and 40 lines that stood here for a day were this record's writer's, not the owner's.
- **Links, not rules.** A rule has one owning record. An entry point names the record and links it; it does not restate it. The repository's `AGENTS.md` stays the one instruction entry point, and a boundary's `AGENTS.md` adds no authority to it.
- **A link is a warp point:** a relative link to the owning record or to a heading in it.
- **One way back, then the avenues.** An entry point shows first the one way back, to the boundary above it, and then the avenues of its own boundary: its parts and the records that govern it. It does not point across to another boundary's parts; the way there is back and down. The same rule holds for a view in Connectome (1.5, C14).
- **Redundant pointers are reported, and nothing is an orphan.** A target that three or more entry points link is reported, so that the redundant links can be removed; a record that no entry point reaches is an orphan and fails. Not built: `scripts/knowledge/render_navigation.py` already builds the records' link graph and gains the inbound counts and the orphans; Connectome's own check is named in C14.
- **A crate's two files are generated** (`scripts/ci/boundary_entry_points.py`) from what already owns each fact: the crate's `Cargo.toml` description, its entry in `architecture.toml` (what it may use, and an optional `reads` list of the records that govern it), its subjects, its [component page](../reference/components/README.md) when it has one, and the decision records that name it. They are not edited by hand, and a stale one fails the check.
- **The other boundaries' files are written by hand** to the same shape and limits.
- **An architecture requirement of the owner is a decision record:** `.ai/decisions/NNNN-<subject>.md`, named for its subject. The owner direction records hold the direction, [recorded in engineering terms](../operations/agent-sessions.md#owner-direction-is-recorded-not-remembered), and link the decision; a boundary's entry points link the decisions that bind it.

`.ai/` holds the working records of AI-assisted engineering and, since 2026-12-22, the decision records. It is tracked, except `chats/` and `runs/`. Everything in it but `decisions/` is working material and no authority:

```
.ai/
  README.md     what is here
  AGENTS.md     how a session uses this folder
  lessons.md    what went wrong, and the rule that replaced it
  sessions/     <date>-<subject>.md, one for each session: what was asked, what changed (pull
                requests and files), what was proven and how, what is open
  plans/        <subject>.md, one for each plan in progress; removed when its last package lands
  questions/    <date>-<subject>.md: the conflicts, overlaps and unclear points put to the owner
  decisions/    NNNN-<subject>.md, the decision records, and their index. They moved here from
                docs/ on the owner's order (2026-12-22: "yes move it"); they are checked and
                indexed as every record of docs/ is, and docs/decisions/ keeps a pointer
  docs/         <boundary>/, one folder for each code boundary, named as the product names it
                (rrflowdb, rrflowlsm), holding that boundary's records with warp points to its
                code and back. Every one has README.md, boundary.md and status.md; decisions.md,
                research/, plans/ and notes/ are fixed names present when needed; anything else
                is declared in docs/pattern.toml, which the check enforces (owner, 2026-12-23).
                Two are written as the example; existing records move in stages
  notes/        <subject>.md: raw notes, the history and reasons behind a rule (owner, 2026-12-22:
                "extra context properly organized under .ai whether its just raw notes or part of
                an ADR"). A note decides nothing and may be rough; what it explains links to it
  agents/       <subject>.md, one for each specialist agent: what it owns, what it reads first,
                what it runs, and its baseline
  vscode/       the internal editor extension that shows all of the above (owner, 2026-12-22)
  workflows/    README.md, their index, and <subject>/, one folder for each workflow that drives
                several agents: README.md (what it does, its stages, its arguments), workflow.js
                (the script), workflow.test.js (its tests) and variants/<name>.json (a named set
                of arguments, one for each way it is run). Nothing else
  limits.toml   what AI agents may spend on this project, read before each of them starts
  runs/         <run>.md, what a workflow run has found so far, and what completes one that
                stopped; not tracked
  chats/        every owner prompt, one file a day; not tracked
```

A session's record is written in the pull request of the work it describes. It is what shows the owner the last work until the engine holds that trace itself ([session plan](../roadmap/client-session-extension-engineering-plan.md)).

A page in `questions/` is written for a reader who is not technical (owner, 2026-12-21: "when you have conflict or confusion or overlap we should be able to clearly for non technical provide vscode view […] with colored text and have the filepath location of the files"). Each item says in plain words what disagrees, names every file by its path as a link, gives the options, and carries one of three marks, which the editor's preview shows in colour: **conflict** (two records or rules say different things), **overlap** (two things do the same job), **unclear** (nothing says). The owner is asked in the editor, by a direct question or by a choice; the page records the answer, the day, and which way it was asked. An answered item names the record that now holds the decision.

**A specialist agent** (owner, 2026-12-21 and 2026-12-22: "each can be specialist focus on their taxonomy UI, security, normalization, warden"; "clear specialized agents with instructioins, and have like other commercial products offer with baseline") is one file in `agents/`, named for its subject and at most 80 lines. It says which paths the agent owns and which it must not touch; the records it reads first, as links; the commands that prove its work; and its **baseline**: what it does when nothing else is said, and what it never does. It holds no rule that an owning record holds.

**A workflow** is a script that an AI client runs to drive several agents: a research run, for example. It is one folder in `workflows/`, named for its subject (owner, 2027-01-01); the fixed names above are this record's. Neither its script nor a variant holds a rule of the repository: where a rule applies, it points at the specialist or the record that owns the rule, or takes the rule as an argument from the session that runs it. Its tests run without the client, with stand-ins for the client's functions (`node --test`), and the gate runs them. A **variant** is a named set of arguments, never a copy of the script; its name starts with the workflow's.

**A client's own folder holds stubs.** A client finds agents, commands and workflows in a folder of its own (`.claude/` for one client). What is there points at its owner under `.ai/` or `scripts/` and holds no rule of its own, the pattern that [ADR-0004](../../.ai/decisions/0004-host-hooks-as-alias-stubs.md) sets for hooks. A workflow's stubs are generated, one for each variant ([ADR-0011](../../.ai/decisions/0011-generated-things-have-one-owner.md)), and are not edited by hand. A file in the client's workflow folder that no variant makes, such as a copy saved from the client, fails the check.

**What agents may spend is data.** `limits.toml` holds the limits, each with the measurement or the reason behind it; the program that reads it before an agent starts is `scripts/dev/agents/limits.py`. A limit is changed there, by the owner or on the owner's word, and not in code. A workflow may also give each of its stages a limit of its own in steps, minutes and dollars, as arguments with defaults; the same program holds its agents to them.

**What a run took is kept.** The client deletes its records after a while. `scripts/dev/agents/workflows.py trace RUN --keep` writes a run's measurements, as numbers and with no text of the run, on one line of `docs/evidence/agent-runs.jsonl`. A default of a workflow cites the runs it was set from.

**The internal editor extension** lives in `vscode/`: plain JavaScript with no build step, its logic in modules that run and are tested without the editor (`node --test`), and one entry file that only wires them to the editor. It reads the files of `.ai/` and of `.ai/decisions/`; it is a view of them and holds no state of its own. It presents a page on the editor's ordinary surfaces (owner, 2026-12-22: "vscode existing blank popup windows, and spotlight, contributor and other API UI events we can piggbyback off of"): a panel, commands in the palette, a view, a status-bar item, a notice, and a link a session calls. It is the repository's tool, not a product: nothing in the engine or Connectome depends on it.

The scripts that install, index and exercise a clone of this repository with a built binary live in `scripts/dev/real_project/`, not in a session's own folder.

Not built: all of 1.7. On 2026-12-21 the repository's `README.md` has 519 lines and its `AGENTS.md` 282; no crate, nor `sdks/` or `scripts/`, has either file; `.ai/` has no `sessions/` or `plans/`; the owner's architecture statements since 2026-11-30 are in one direction record and in no decision record. Section 4, packages 14 to 18.

### The rule as it stood in `AGENTS.md`

From [`AGENTS.md`](../../AGENTS.md) (the structure block; lines 46 to 59 on 2026-12-24), word for word; only the targets of links are repointed:

> **Owner direction, 2026-11-28.** Before creating, moving or naming any file,
> read sections 1 and 3 of
> [the development framework](../../docs/architecture/code-structure-and-conventions.md)
> and place the file where section 1 puts it. `rrflow/mx` is the crate to
> copy; [the workspace map](../../docs/architecture/workspace-map.md) shows what
> exists.
>
> - Boring, predictable, platform-industry names. Four fixed names per crate:
>   `lib`, `error`, `config`, `tests`. Everything else is a subject noun.
> - At most four folders below `src/`. Tunables in `config`. No `utils`,
>   `common`, `helpers`, `misc`, `kernel`, `foundation`, `shared`, `base`.
> - A file with no place in the framework means the framework is extended
>   first, in its own pull request. Do not invent a folder.
> - Say what was read and what was not. A claim about code names the file.

## 2. Where the pattern comes from

Temporal's repository, read on GitHub on 2026-11-28 at the owner's request. No code was taken; the shape was.

| | Components | Running service | Configuration | Inside a component |
|---|---|---|---|---|
| Temporal | `service/frontend`, `history`, `matching`, `worker` | `cmd/` | top-level `config/`, and `configs/` inside each service | `queues/`, `shard/`, `replication/`, `workflow/` |

What it shows is what section 1 fixes: a folder per component named for its subject; the running service apart from the components; one named place for configuration; subject folders inside a component. It uses `common`; this repository does not.

Other products are not sources of this layout or of code (owner, 2026-11-30, [owner direction](../roadmap/engine-identity-owner-direction-20261130.md)). SurrealDB is the competitor: RRFlow must have its capabilities and be faster, with the same deep reasoning. Qdrant is the reference for search capabilities (HNSW, BM25, filtered and hybrid search), which RRFlow authors itself on rrflowLSM, rrflowCLD, rrflowMX and rrflowQL. Neither is a model, and none of their code, dependencies or names enters RRFlow's code or Connectome's; `check_architecture.py` fails an engine product file that names one (`rules.reference_products`). Outside the product, an adapter for an outside system is named for what it adapts ([ADR-0013](../../.ai/decisions/0013-adapters-for-outside-systems.md), which owns that rule). PostgreSQL is what RRFlow deconstructs: its capabilities are the transaction bar the components together must meet, and rrflowDB's [PostgreSQL core profile](../reference/protocol/postgresql.md) (H-08) lets RRFlow work as PostgreSQL, optimized for AI and SQL scripts, properly ACID (owner, 2026-12-02). RRFlow authors that profile itself: no PostgreSQL code or dependency enters, only the protocol and SQL it implements.

The same rule as it stood in [`AGENTS.md`](../../AGENTS.md) (lines 168 to 180 on 2026-12-24), word for word:

> SurrealDB is the competitor: RRFlow must have its capabilities and be faster,
> with the same deep reasoning. Qdrant is the reference for search capabilities
> (HNSW, BM25, filtered and hybrid search), which RRFlow authors itself on
> rrflowLSM, rrflowCLD, rrflowMX and rrflowQL. Neither is a model, and none of
> their code, dependencies or names enters RRFlow's code or Connectome's (owner,
> 2026-11-30; `check_architecture.py` fails an engine product file that names
> one; Connectome's inherited client is re-authored view by view, with no
> regression, on capabilities the engine authors first). PostgreSQL is what
> RRFlow deconstructs: its capabilities are the transaction bar, and rrflowDB's
> PostgreSQL core profile (Gate H, H-08) lets RRFlow work as PostgreSQL,
> optimized for AI and for SQL scripts, properly ACID (owner, 2026-11-30 and
> 2026-12-02). RRFlow authors that profile itself: no PostgreSQL code or
> dependency enters, only the protocol and SQL it implements.

**How an upstream library may be adapted** (from [`AGENTS.md`](../../AGENTS.md), word for word):

> Upstream Rust libraries are reference inputs, not architecture. Before adapting code from Lance, Fjall, or another library, map the useful behavior, algorithm, failure semantics, and provenance to one canonical RRFlow boundary and its owning roadmap gate. Adapt it to RRFlow naming, types, transaction authority, physical model, budgets, and tests. Do not copy an upstream crate tree, public model, compatibility surface, or hidden runtime and rename it RRFlow.

## 3. What a machine enforces today

"Hard" fails any violation. "Ratchet" lists the violations that existed when the rule landed and fails a new one or a growing one.

| Rule | Engine | Connectome |
|---|---|---|
| Crate at `<group>/<folder>`, named for it | hard (`check_architecture.py`) | n/a |
| A crate uses exactly the crates its entry lists, all listed above it | hard; six dependencies the table forbids are recorded as `pending` | n/a |
| Banned folder and module names | hard | **not enforced**; on 2026-12-29 the only folder under `src/` with a banned name is the layer `src/shared` itself (1.5) |
| File size (800 source, 1,500 test, 200 entry; 400 TS) | ratchet (`check_code_shape.py`) | ratchet (`check-file-size.mjs`); 43 files listed |
| No `mod.rs`, no `#[path]` | ratchet; no `mod.rs` is left since 2026-12-20, 21 `#[path]` uses are listed | n/a |
| At most four folders deep | ratchet since 2026-11-28; six files listed | **not enforced** |
| Tunables in a module named `config` | ratchet since 2026-11-28; eight modules listed | **not enforced** |
| One `error.rs` per crate | partly: string and boxed errors are counted; the file is not required | n/a |
| `lib.rs` holds declarations only | partly: its line limit only | n/a |
| Unit tests in `tests.rs`, public-API tests in `tests/` | **not enforced**; `rrd/engine/src/engine/tests/` is inside `src` | **not enforced** |
| Development code in `dev/` behind a feature | **not enforced**; no crate has a `dev` folder | **not enforced** |
| `rrflow-core` cannot grow or gain a module | hard | n/a |
| Workspace lints, `cargo-deny` | **not enforced**; no `[workspace.lints]`, `clippy.toml` or `deny.toml` | n/a |
| One-way imports (C1) | n/a | yes, since 2026-12-28 (`check-structure.mjs`, every layer; its shrinking list is empty on 2026-12-29) |
| File naming (C5) | n/a | yes, since 2026-12-28 (`check-structure.mjs`); the 3 files named `index.tsx` are route files, which keep the router's names |
| `README.md` and `AGENTS.md` at every boundary, within their limits; a crate's generated and current (1.7) | **not enforced**; only the repository root has them, at 519 and 282 lines | **not enforced** |
| A session's record in `.ai/sessions/` in the pull request of its work (1.7) | **not enforced** | n/a |
| A conflict, overlap or unclear point is on a page in `.ai/questions/` before work proceeds on a guess (1.7) | **not enforced** | n/a |
| A boundary's folder under `.ai/docs/` has its three fixed files, names its code, and holds nothing undeclared (1.7) | hard (`check_documentation.py`, from `.ai/docs/pattern.toml`); two boundaries written | n/a |
| A specialist agent's file within its limit, with its four parts (1.7) | **not enforced** | n/a |
| A workflow's folder has its fixed files and nothing else, its tests pass without the client, and the client's folder holds exactly the stubs its variants make (1.7) | hard: `scripts/ci/client_stubs.py --check` in the repository invariants, and the tests in the documentation job; one workflow written | n/a |
| Neither a workflow's script nor a variant holds a rule of the repository (1.7) | **not enforced** | n/a |
| An agent starts only within `.ai/limits.toml` (1.7) | hard on a machine whose client runs the hooks of `scripts/dev/agents/limits.py`; the gate runs its tests and cannot hold a session | n/a |
| A stage of a workflow keeps to the steps, minutes and dollars its workflow gave it (1.7) | hard on the same machine, by the same hooks; a model's answer cannot be cut short, so a stage can end one answer late | n/a |
| The editor extension's modules pass their tests (1.7) | hard: `node --test` in the documentation job | n/a |
| The view folder and its entry contract (1.5, C11) | n/a | **not enforced, not built**: no view has a `view.json`; eight view folders are named `components`, `hooks`, `services` or `state`. Turned on in `scripts/check-structure.mjs` with the first view moved, against a baseline that only shrinks |
| Subject code out of the `ui` layer (1.5, C12) | n/a | **not enforced**; `ui/change` and `ui/writes` are still there |
| Generated navigation: every `leads_to` names a view, no orphan view, three or more pointers to one view reported (1.5, C14) | n/a | **not built**: `scripts/check-navigation.mjs` in `pnpm check`, written with the generator |
| One way back, then the avenues; inbound counts and orphans of the records (1.7) | **not built**: `scripts/knowledge/render_navigation.py` builds the link graph and reports neither yet | n/a |

Connectome's `src/GOVERNANCE.md` (2026-03), which required PascalCase component folders with an `index.tsx` each and contradicted C5, is removed; this record is the owner.

**The binding condition of C11.** Until the view rules are enforced, `views.enforced` in `structure.json` is `false`. The package that moves the first view implements this in the gate: it fails when any `view.json` exists under `src/features/` while `views.enforced` is `false`. So no view enters the pattern unchecked.

## 4. Order of work

One package, one branch, one pull request. A package is complete when nothing of the old shape remains.

| # | Package | State |
|---|---|---|
| 1 | Layout and names: `rrflow/`, `rrd/`, `lab/` | merged 2026-11-27 (pull request 521) |
| 2 | `rrflow-mx` | merged 2026-11-28 (pull request 523) |
| 3 | This framework | this pull request |
| 4 | `rrflow-tx`: the transaction contract, its write set, `Durability` and the transaction over rrflowMX, with its own `error.rs` | this pull request. Not yet in it: read stamps, semantic commit planning, the engine's transaction admission, and a `config.rs` (isolation and the conflict rule are fixed today) |
| 5 | `rrflow-kv` out of `rrflow-db` | the whole crate moved to `rrflow/kv` as `rrflow-kv` in the pull request for this branch; rrflowQL, rrflowCX, vector search, the engram and security crates now use `rrflow-kv` and none uses `rrflow-db`. Not yet: `rrflow-db` returns as the commit coordinator (package 7), and the semantic commit, repositories and snapshots it owns still live in `rrflow-kv` |
| 6 | `rrflow-ql`, `rrflow-ds`, `rrflow-vector`, `rrflow-engram`, `rrflow-security` cut to what the table allows; `pending` is empty | |
| 7 | `rrflow-db` is what remains | begun 2026-12-20: `rrflow/db` holds the storage coordinator, logical archives and backups, over a named restore surface of the store. Not yet: the semantic commit, the repositories and the read paths ([rrflowDB](../reference/components/rrflowdb.md)) |
| 8 | `rrflow-core` reorganized: a module stays only while two crates use it | |
| 9 | `rrd-engine`: one folder per component it composes; tests out of `src`; the six deep files and eight config modules fixed | |
| 10 | The rules of section 3 marked "not enforced" for the engine | |
| 11 | Proof: ACID, and PostgreSQL's capabilities (owner, 2026-11-30) | |
| 12 | Connectome: the view folder of 1.5, one area per pull request, visual parity before and after; `query/editor` first, with the generator ([plan](../../.ai/plans/engine-console-and-generated-interface.md)) | the rules: this pull request |
| 13 | macOS: the runner on every full-matrix run, then a review of the macOS code paths | |
| 14 | Entry points at a boundary (1.7): this extension of the framework | this pull request |
| 15 | The generator and its check; `README.md` and `AGENTS.md` for every crate; the hand-written ones for `sdks/`, `scripts/`, `deploy/`, `docs/` | |
| 16 | `.ai/` to the layout of 1.7: `sessions/` with the sessions of 2026-12-19 to 2026-12-21, `plans/`, its own `AGENTS.md`; the real-project scripts into `scripts/dev/real_project/` | |
| 17 | The repository's `README.md` and `AGENTS.md` cut to warp links within their limits; each rule they carry moved to, or already in, one owning record | |
| 18 | Decision records for the owner's architecture statements since 2026-11-30, each linked from the direction record and from the boundaries it binds | begun 2026-12-21: ADR-0007 (PostgreSQL compatibility), ADR-0008 (the building store and the serving database), ADR-0009 (workers with stores of their own), and the Turso research record. Not yet: the other statements, and the links from boundaries, which package 15 creates |

Packages 14 to 18 come before 6 to 13 (owner, 2026-12-21: "I have zero organization this is chaos right now. That needs to stop").

The working log is [`.ai/plans/engine-restructure.md`](../../.ai/plans/engine-restructure.md). This table orders the engine restructure only; the order across the product is the [roadmap](../roadmap/rrflow-1.0.md)'s, and the in-place conversion of Connectome's inherited views onto RRFlow, package 12 with it, proceeds now (owner, 2026-12-01; [map](../roadmap/engine-identity-owner-direction-20261130.md#connectome-re-authoring-map)).

**Proof for every package:** the workspace compiles with every target; the tests that passed before pass after, and none is removed or ignored; the OpenAPI digest is unchanged; the candidate gate passes; after the merge the full matrix is started by hand on the new `main`, and a macOS job that did not run is not a pass.

## 5. Decisions the owner has not made

1. **Evidence records.** `docs/evidence` holds 1,415 of the 1,694 files under `docs/`; the engine's three groups hold 1,494 files together. None of the reference repositories keeps a per-change record tree. Options: keep as it is; move evidence to its own repository or branch; stop writing a journal per package and rely on the pull request. `AGENTS.md` requires the journal today.
2. **One configuration file.** Whether the repository gets a top-level `config/` holding the default configuration, as Temporal has.
3. **`eval/`, `lab/`, `fixtures/`.** Three top-level folders hold measurement inputs and results. Whether `eval/` and `fixtures/` move under `lab/`.
4. **Which PostgreSQL capabilities the initial version claims.** The owner's bar is PostgreSQL "while maintaining its fully capabilities" (2026-11-30). The list, and the oracle for each item (PostgreSQL's own regression tests, sqllogictest, an isolation checker), is not written down.
5. **Six conflicts between owner statements**, listed in the [owner direction of 2026-11-29](../roadmap/engine-structure-owner-direction-20261129.md): what rrflowMX is; Parquet and Vortex in the product; the second-brain and DevUniverse names; Linux-only pull-request lanes; rrflowCLD canonical after compaction or a copy first; publishing the saved prompts (answered 2026-12-29: they are not published and not quoted, [agent sessions](../operations/agent-sessions.md#owner-direction-is-recorded-not-remembered)).

## 6. Review of 2026-11-28

Read before this framework was written. Each line says what was read.

- **Bi-temporal.** Supported on the query path, on two independent inputs: valid time, and the runtime log cursor the reader knew. Every rrflowQL query must say `AT VALID <time> KNOWN <cursor|HEAD>` (`rrflow/ql/src/syntax/parser.rs`), GraphQL requires `validAt` and `knownAt`, and `valid_time_and_known_at_are_stable_across_profiles_and_rrflow_kv_reopen` (`rrflow/ql/tests/query.rs`) proves an older cursor returns the value before its correction, for a record and for a claim. Three limits were read in code:
  - The "known" axis is a log cursor, not a wall-clock time. No operation takes "as known at time T".
  - The claim keyspace and the claim operations (`as_of`, `claim_as_of`) read on valid time only; a later correction always wins. `ReadDataSnapshot` takes valid time only and reads at the current head.
  - Defect found and fixed on 2026-11-29: the query path ordered a claim's versions by log cursor, while the core reducer orders them newest valid time first and then newest transaction time. A backdated claim displaced the claim in force, and corrections recorded out of order resolved to the older one. Both now resolve through `rrflow_core::temporal::resolve_claim_versions`, the one order every reader uses; `rrflow/ql/src/execute/rows/tests.rs` holds the three cases.
- **rrflowMX.** One lock around every read, a copy of every value returned, and no removal of old versions. Correct as the reference side of the conformance tests; not a hot-path design. (`rrflow/mx/src/store.rs`, read in full.)
- **Errors.** `rrflow-db` has one error enum with 45 variants that every layer shares. (`rrflow/kv/src/error.rs`.)
- **Vector search.** `rrflow/vector/src` was read and compared, capability by capability, with an established vector engine. No benchmark was run; every line is from reading code. It is kept as RRFlow's capabilities and gaps only (owner, 2026-11-30).

  | Capability | RRFlow today | Missing |
  |---|---|---|
  | HNSW | single-threaded build; links as `Vec<Vec<usize>>` serialized as JSON; a new visited set per search; no deletes | parallel build, compressed links, a pooled visited set, deletes |
  | Filtered search | the filter runs on layer-0 results; payload index kinds exist only as catalogue definitions | payload indexes, a cardinality estimate that chooses the filter strategy, per-value links |
  | Scalar, product and binary quantization | one global scale; product codebooks sampled, not trained; never used inside HNSW | trained quantizers, used inside the graph search |
  | TurboQuant | 4, 2, 1.5 and 1 bit, with a QJL inner-product estimator | nothing found |
  | Vector storage | `f32` only; immutable generations; no appendable storage | `f16` and `u8` storage, appendable storage, indexed multi-vector |
  | Sparse vectors | pairwise merge per candidate | an inverted index |
  | BM25 | transactional postings and an analyzer with stemming and identifier splitting | posting compression and pruning |
  | Distance and SIMD | four metrics, AVX2 and NEON, for `f32` | kernels for other element types |
  | Segment merge, vacuum, optimizers | none; immutable generations with a catalogue swap | merging and vacuuming generations |
  | Hybrid query (fusion, MMR, grouping) | declared in the contract; not in the vector crate | an implementation here; whether the engine executes them elsewhere was not checked |
  | GPU indexing | traits and a registry; the only implementations are test fakes | an implementation |
  | Bi-temporal visibility in every vector path; content-addressed artifacts | present | nothing |

  Order in which the gaps matter most, each written in the subject it belongs to: (1) payload indexes with the cardinality estimate and filter strategy; (2) compact HNSW links, parallel build and the visited pool; (3) the sparse inverted index, whose postings could also serve BM25; (4) trained quantizers; (5) an id tracker with a deleted bitmap.
- **Not reviewed:** every other component against what a senior engineer would build; Connectome's code (only its structure was measured); the 1,415 evidence records.

## 7. Standalone crates

A crate that could become its own repository is marked `standalone` in `architecture.toml`. Its dependencies of every kind are only other standalone crates, and `cargo test -p <crate> --locked` passes alone. Every first-party dependency is declared once in the root manifest and used with `workspace = true`, so moving a crate out is one edit. Standalone today: `rrflow-core`, `rrflow-arrow`, `rrflow-lsm`, `rrflow-cld` (one recorded exception: a test uses `rrflow-kv`), `rrflow-mx`, `rrflow-tx`.

## 8. The workspace map

[`workspace-map.md`](workspace-map.md) is generated from `architecture.toml` and the folders: every group, crate and subject as one outline, and the dependency graph. `python scripts/ci/workspace_map.py` writes it; `check_architecture.py` fails when it is out of date. The outline opens as a mind map in any tool that reads a Markdown outline.

## 9. Pods and lanes

This implements S6 of the [kernel contract](../roadmap/kernel-contract.md#36-s6-project-engram-instance-and-pod), using the 2026-11-13 research and the [multi-project probe of 2026-11-13](../evidence/surreal-projects-20261113/README.md).

**Lab pod** (`eval/lab/pod.sh`, new on 2026-11-11):
- RRFlow runs as a sibling container under the same limits as every other system.
- Servers get cpuset and memory limits, but no CPU quota, which is measured to inflate tail latency.
- Build is separated from measurement by a quiet window, judged by pressure stall.
- Warmup is not scored; at least 5 interleaved repetitions run, reported as a median with a confidence interval.
- A run whose spread exceeds 5% is marked "inconclusive".
- Pressure stall and host load are recorded every second, including Windows-side CPU.
- `.wslconfig` is pinned and recorded, `autoMemoryReclaim` is off, and the VM clock is checked against the host.
- Every resource is labelled for reaper-style cleanup of orphaned containers.
- A socket proxy limits the runner to the lab's own containers.

**Instances and lanes:**
- One process or container per project, never a shared namespace (that is the probe's result).
- Per-instance CPU weight, memory high and max, I/O weight and a pids cap.
- Background compaction and indexing run at idle priority.
- Caches are per instance.
- Lanes, with defaults:
  - `count` 4;
  - `max_in_flight` 2 per lane;
  - `queue_depth` 16;
  - `queue_timeout_ms` 2,000;
  - deficit round-robin between lanes;
  - a refusal when a lane is full.
- Enforcement: cgroups v2 on Linux, Job Objects on Windows.

**Accepted when:**
- Another project's write storm raises a project's p95 by at most 1.25× across 10 interleaved repetitions.
- Jain's fairness index across equal lanes is at least 0.9.
- Canary records never cross projects.
- A soak of 30 minutes or more shows memory, handles and threads levelling off after warmup and returning to baseline after a lane closes.
