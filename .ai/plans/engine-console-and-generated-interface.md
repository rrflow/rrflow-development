# Plan: the engine proven by hand, statement by statement, and an interface generated from its folders

**State:** proposed 2026-12-29, third version. Nothing here is built. No file moves until section 11 is answered.

**Built from:** three read-only research sessions and one run of a reference database; then two audits by each of the four specialist agents (`ui`, `warden`, `security`, `normalization`). Section 12 lists what each earlier version got wrong.

**To bind in step 0:** the alpha outcome and roadmap item this serves. Candidates: the closure evidence of [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md); packages E3 and C2 of [the measurement plan](../../docs/roadmap/engine-measurement-view-engineering-plan.md).

## 1. What this delivers

In the query editor that exists, and on the command line, a person types a statement and the answer carries the trace of that statement through the engine.

| Step the person takes | What they see |
|---|---|
| Define a table with typed columns | transaction admission, the write-ahead log entry, the hot tier holding it; each with its time |
| Write records and a relation | the same trace, and which indexes were maintained |
| Query | the plan, the index used, the tier that answered |
| Describe the project | every table, column, index and relation of the project the session is in |
| Stop the engine and start it | the data still there |

A part that is skipped shows as absent, because each line of the trace is reported by the part itself.

## 2. What exists and what does not

| A person can | Today |
|---|---|
| Define or drop a table, a domain, a tag, a parameter | yes: rrflowQL schema statements (`rrflow/ql/src/syntax/schema.rs`), applied through `rrd/engine/src/engine/query_transaction.rs` |
| Read the catalogue back as statements | yes: `rrflow/ql/src/schema/description.rs` |
| Define an index by a statement | no |
| Write a record or a relation by a statement | no: typed mutation bindings only |
| See each statement's time and its trace | no |
| Count or filter a large kind | refused above about 5,500 records ([POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md) item 36) |

## 3. Engine packages

Each extends what exists. One proof for each.

| # | Subject | Files |
|---|---|---|
| E-0 | Today's files brought to the framework | `rrd/engine/src/engine/attunement/link.rs` becomes `link.rs` with `link/{join,records,step,tests}.rs`, its tunables in `config`; the batch publishing it borrows from `parse` becomes a part of its own. `rrd/engine/src/engine/metric.rs` keeps the registry; the platform probes move to `metric/process.rs` |
| E-A | Index definition as a schema statement | `rrflow/ql/src/syntax/schema.rs`, `syntax/schema/{parse,checks}.rs`, `syntax/words.rs`, `schema/definition.rs`, `schema/description.rs`, `index/types.rs`, `index/validation.rs`; `rrd/engine/src/engine/query_transaction.rs` |
| E-B | Statements that write a record and a relation | new `rrflow/ql/src/syntax/mutation.rs` (parts in `syntax/mutation/{parse,tests}.rs`); new `rrflow/ql/src/mutation.rs` with `mutation/tests.rs`, beside `schema.rs` and compiled without the `execution` feature, which binds a statement to the schema; the word reader moved from `syntax/schema/words.rs` to `syntax/words.rs`, which two subjects now use; new `rrflow/ql/tests/write_statements.rs` and `rrd/engine/src/engine/tests/query_transaction/statements.rs`; changes to `syntax/ast.rs` (`TransactionProgram`), `syntax/parse.rs`, `syntax/schema.rs`, `syntax/schema/parameter.rs`, `rrd/engine/src/engine/query_transaction.rs` and `transaction.rs`. `MUTATE $x` stays as the parameter form |
| E-C | Describe | `rrd/engine/src/engine/data.rs`, `rrflow/ql/src/schema/description.rs`. The session's project only |
| E3 | The trace of one request (the measurement plan's package) | new `rrd/contract/src/request_trace.rs`; new `rrd/engine/src/runtime/request_trace.rs` beside `read_evidence.rs`. Returned on the response; nothing is written to the runtime log |
| E-E | Count and filter without copying | `rrflow/ql/src/execute/{run,rows,read_path}.rs`, `plan/planner.rs` |

The trace type is closed: unknown fields denied; each step holds a part, a step, an outcome, durations, counts, digests and catalogue identifiers of the caller's own project. It has no text, bytes, map or principal field. It is produced for the caller's own request, under that request's action.

New security actions for define and describe are added with E-A and E-C.

## 4. Connectome: the folder pattern

Areas, layers and layer names stay as they are in `connectome/structure.json`. What changes is the inside of a view.

```
src/features/<area>/
  area.json                     label, order, icon, explanation
  <view>/
    view.json                   the view's declaration (section 5)
    ui/                         what renders
      <View>.page.tsx           the entry: takes no props
      <Part>.section.tsx        a part that reads data through the view's model
      <Part>.tsx                a part that only renders what it is given
      <part>.recipe.ts          its styles' recipe
    model/                      state and pure logic; reads the project context
      use<View>.ts
    api/                        this view's calls to the engine
      <view>.queries.ts
```

The entry contract of a view:

- The generated route imports `ui/<View>.page.tsx` and nothing else from the view.
- `ui/` imports the `ui` layer's primitives and its own `model/`. It never imports `rrflow/`.
- `model/` reads the project context from `project/` (the connection, the session key, session gating) and calls `api/`.
- `api/` is the only folder of a view that imports `rrflow/`.

The wiring that 21 route files hold today moves into each view's `model/`. Two-area composition stays where `STRUCTURE.md` puts it, in `sections/`. The folder names `components`, `hooks`, `services`, `state` go; eight view folders carry them. The suffixes of framework rules C5 and C10 are kept, as above.

Primitives stay in the top-level `ui` layer. Subject code now in it (graph, inspector, change, writes) moves to the feature that owns the subject, so that `ui` holds primitives only. `devkit` stays a layer.

Views added, each to an area that exists, with the names the measurement plan already gives them:

| View | Tab label | Shows |
|---|---|---|
| `engine/tx` | rrflowTX | transaction admission and the writer slot: waits, and what held the slot. Needs `DiagnosticsRead`; principals are not shown |
| `engine/db` | rrflowDB | the catalogue as the engine describes it |
| `engine/text-index` | Text index | BM25 indexes and their entries |
| `access/grants` | Grants | after [POAM-098](../../docs/poam/rrflow-1.0-alpha/poam-098.md)'s operations exist and grants are persisted and audited |

The statement trace is shown in `query/editor`, which exists. No view is added for it and none is removed anywhere.

The lab is the existing workbench (`reasoning/workbench`), which the owner's direction of 2026-11-12 names as one thing with the lab. It moves out of a project to a page of its own beside the projects, as the decided record `connectome/.agents/parking-lot/007` says, because a lab run is not about one project and its process is not the engine's.

Each area is captured view for view before it is moved and compared after. The capture is first given the stand-in engine the smoke tests use.

## 5. One declaration for each view

Already generated from what a route file declares: the rail, the tab strips, their tooltips, the window title, deep links. Still typed by hand: the route file, what a view needs from the engine, the menu check's floor list, moved-view aliases, tab counts, the palette's places.

```json
{
  "id": "engine.tx",
  "title": "rrflowTX",
  "explanation": "One write happens at a time. This shows who waited and what held the writer slot.",
  "icon": "gate",
  "order": 4,
  "needs": { "operations": ["metrics-read"], "changes": [], "capabilities": [] },
  "count": null,
  "tabs": [{ "id": "waits", "title": "Waits", "explanation": "…" }],
  "params": {},
  "aliases": [],
  "moved_from": [],
  "shown_by_default": true,
  "opens": "tab",
  "leads_to": ["engine.lsm", "engine.measurements"]
}
```

A generator writes from these: the route file, `VIEW_NEEDS`, the floor list, the aliases, the palette's places. Whether a view is shown is an operator setting stored in the engine; `shown_by_default` is only its default.

The navigation rule, made mechanical:

- The way back is generated, not typed: a view's area, and the view the reader arrived from when the window knows it.
- The avenues are `leads_to`. A target that does not exist fails the build.
- Any view named by three or more `leads_to` is reported, so the redundant ones can be removed.
- The same report is added for the records: `scripts/knowledge/render_navigation.py` already builds their link graph and gains inbound counts and orphans; framework section 1.7 states the rule.

## 6. The primitives, in the `ui` layer

| Kind | Primitive | Today |
|---|---|---|
| A view's page | `ViewPage` | each view lays out its own |
| Figures | `StatGrid`, `Stat` | `Stat` exists (13 files); `Paper` directly in 99 |
| A table of records, with pages | `DataTable`, `Pagination` | exist (2 files each); raw `Table` in 43 |
| Detail of one thing | `InspectorPanel` (exists), `DetailWindow` | 21 direct `Modal`s, 6 `Drawer`s |
| Explanation at the pointer | `Explained`, `Hint`, `Term` (exist, 48 files), fed from `view.json` and field metadata | 13 direct `Tooltip`s |
| A notice; loading, empty, refused | `Notice`, `ViewState` | `Alert` in 90 files |
| Form fields | `Field` set | `TextInput` in 54, `Select` in 41 |
| A status | `StatusBadge` | `Badge` in 86 |
| Inner tabs | `TabSet`, from `view.json` | `SegmentedControl` in 11 |
| Two panes | `SplitPane` | per view |
| Steps of a trace | `StepList` | none |
| Preview then apply | `ChangeReview` | `change/`, `writes/` |
| Work in progress | `ActivityDock`, at the bottom of the project frame (`src/project/frame/Shell.tsx`), with a status-bar item | neither exists |

## 7. Windows

In `platform/` and `src-tauri/`: a window opened on a given view; a remembered place for each window; one owner of the project session when two windows show one project; a label and a minimal capability for a view window, with the view id validated in Rust.

Found by the audit and outside a view window: every window today has file read and write, program launch and updater install; the content security policy is unset; project delete and namespace drop are plain application commands. These are a security package of their own, before step 4.

## 8. The lab

| # | Subject | What changes |
|---|---|---|
| L-A | Comparison kinds | the lab's system and test definitions gain storage engine, column format, query, graph and whole engine |
| L-B | Lab adapters for systems that are libraries | one thin lab adapter for each embedded comparator, in `lab/` and outside the product, named for what it adapts, behind one trait, run in its own process. The Fjall baseline moves from `rrflow/kv` to the lab. RRFlow's own cold tier format joins the column comparison |
| L-C | A launcher in Rust | starts and stops a system on Windows and Linux |
| L-D | A registry of lab runs and a lab service | ids, list, cancel, durable progress. The lab stays its own process |
| L-E | The lab page | lists systems and tests from definitions, starts a lab run, shows it in `ActivityDock`, renders the report from what the report declares |

Before L-B: machine approval covers the whole system definition and the SHA-256 of the adapter program, checked when it runs; the runner enforces the capabilities a definition declares; an adapter runs with a cleared environment, a folder of its own and loopback only; a trusted key is scoped to named systems; the signing key's protection is real on Windows.

## 9. The internal editor extension

`.ai/vscode/` gains views for: plans; rules, each with its owning record; to-do, from the open items of plans and session records; the specialist agents' runs (which, what each read, what it found, what it cost); and the engine serving this repository.

The engine view and any view of memories never show or store a credential, a token, headers, memory text, record content or statement text; write nothing under the repository; read loopback only; use read actions only; show this project's names only.

## 10. Order

0. Records. The direction of 2026-12-29 written in engineering terms. A decision record `.ai/decisions/0013` for adapter naming; the ten records stating the earlier rule link to it. `docs/operations/agent-sessions.md` owns how direction is recorded; `AGENTS.md:63-70`, `.ai/AGENTS.md:13,37`, `.ai/README.md:17` and framework lines 8, 182, 210, 344 link to it, and its merge-queue lines 7, 21, 88 are corrected. `docs/reference/storage/rrflowkv-benchmark-harness.md` owns the Fjall baseline's path; the seven stale records link to it. The outcome and roadmap item are bound.
1. Framework lines 102-116, 118-131, 133-149, 161-182, 303, 324, 332-334 and section 1.7; `connectome/structure.json`; `connectome/STRUCTURE.md` lines 16-26, 36-44, 53-68, 79-99. Merged before step 3.
2. E-0, then E-A, E-B, E-C, E3, each with its proof; then the five steps of section 1 from the command line on this repository.
3. `query/editor` in the pattern, with the generator and the trace shown. Proof: the five steps in the window.
4. The window security package; then each other area moved to the pattern, one area a package.
5. E-E.
6. The lab.
7. The extension's views.

The framework's section 4 puts the engine restructure before Connectome work. Steps 3 and 4 come earlier here; that section is changed in step 1.

## 11. Decided by the owner on 2026-12-29

1. **The interface's framework.** Connectome stays React for now. Svelte is a question for Connectome only and is not taken up in this plan. The internal session tooling (the editor extension, the specialist agents, the workflows) is not Svelte. A research run of the same day ranked "stay on React for the framework-neutral groundwork" first from three independent lenses; this plan is that groundwork.
2. **How direction is recorded.** In engineering terms, not quoted. Step 0 follows this.

Still the owner's to confirm: section 1 as the definition of proof.

## 12. What the earlier versions got wrong

First version, found by the first audit:

- Said the engine has no statement that defines a table and none that describes. It has both; it lacks statements that write.
- Replaced the nine areas; about 20 of 38 views had no home.
- Said a view is declared by hand in twelve places and 43 route files are mechanical.
- Used new words for things with adopted names.
- Named a permission that does not exist; let describe list every namespace.

Second version, found by the second audit:

- Put the primitives in `shared`, the bottom layer, which may import nothing.
- Moved `devkit` into `features`; it is a layer.
- Put the lab inside a project; composed two-area views in `project/`, which may not import a feature.
- Added a console, a text view and a transactions view whose names or content already exist.
- Gave no entry contract for a view, and no file for the trace.
- Made the way back one typed value, and an orphan check that could never fail.

## Not read, and so not relied on

Most feature view bodies; the lab's driver; server authentication between projects; framework sections 2 and 5 to 9; eight decision records beyond their titles.
