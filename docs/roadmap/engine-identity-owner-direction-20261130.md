# RRFlow as a bi-temporal memory engine on PostgreSQL's capabilities: owner direction of 2026-11-30

**Status:** active owner direction record; not an accepted decision, plan or status
**Coordinate:** `rrflow://rrflow-instance/data/work-package/engine-identity-owner-direction`
**Owner:** records what the repository owner said on 2026-11-30 and maps each part to what `main` holds; the [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority
**Verified against:** `main` at `a47fd00a3` on 2026-11-30 for the first table, and at `dabe4e114` with Connectome at `c39d8888` for the later sections, by reading the named files; rows marked "not checked" were not read
**Continues:** [owner direction of 2026-11-24 to 2026-11-29](engine-structure-owner-direction-20261129.md)

## The owner's words

Typos are the owner's and are kept.

> ignore surrealDB they are a competitor i should of ignored that but you need to make sure the code is truly clean and represented by this. We are taking postgres, and deconstructing it while maintaining its fully capabilities. This means concurrent writes, sequential configurable and built so we can trace, optimize enhance debug, and grow this once we have the initial version. We want this properly understood so that rrflow is truly being developed as a true bi-temporal memory engine. Stay in audit mode and understand I am asking for senior dev advice not cheering my idea on falsely but grounded in facts. Since we want to have rrflow be an advance memory system seamlessly working where the graph still allows AI dynamic multiple parallel thinking instances that then produce concite, but direct verbose planning and instructions reasoning, and we have different internal guidance and nudges for the AI to utilize where our templates and different skills and boundaries get properly established where we have golden patterns established that have readme, system, and then agents.md work where we have them warp the AI directly to the knowledge boundaries of that project reasoning in the brain. We start to have canonical headers machine code generated that also guide the code and reasoning database grow together, the relationships, the vectorDB all working with rrflowQL graph reasoning where it allows based on the prompt to have a semantic router modular that is properly imported and used, as for the classifier, the ability to implement a system one controller, and have toggle for our internal build to enable dev tools that are actually taken the time where they are all modular code but properly built for easily absorbing the data/information

The same day the owner pasted two texts about memory tiers and bi-temporal storage. They read as another assistant's output, so they are context here, not the owner's words; they are kept in the owner's local `.ai/chats/2026-11-30.md`.

Later the same day, about Connectome:

> we need to get connectome properly demonstrating proper boring predictable hypermodular colocated patterns for react that when we do a build the routes and then the UI page itself allow us to group via tabs, we have an opionated dev framework being developed so that we are establishing proper golden patterns and custom file extensions that copy what the really really really smart people do.  We want to remember this is managed by a solo user so we want to properly have it so when we are building utils or services they are properly linked to a base file that has its minimal requirements defined and then when that changes or grows every file automatically updates with it so if its a human required entry we get a todo list if its a machine coded thing the variable then gets populated at build properly
> we have canonical headers that will help us automatically develop documentation that truly changes automatically as the code changes.  we adopt real world senior really really smart practices

And then, correcting how the records had treated SurrealDB and Qdrant:

> surrealDB was never a model in my framework it was just a reference for how envisioned my code working qdrant is not in my code either again just referring to its capabilities please do not let them be in my codebase oh my god

## What it changes

- **SurrealDB was never a model.** The owner's words of 2026-11-25 ("every capability of surreal is rpresented faithfully in my engine") and 2026-11-26 ("Use surrealDB github scaffolding for inspiration") described how the owner envisioned RRFlow working. Records written by agents turned them into a model to copy: the restructure plan said "Modelled on SurrealDB's repository", and the framework listed SurrealDB as a source of its layout. Both are corrected here. The proof that follows the engine restructure is ACID and PostgreSQL's capabilities.
- **Qdrant is a capability reference, and its code is not used.** The framework had read the owner's words of 2026-11-28 ("full permission to use their code to advance") as permission to bring Qdrant code into `rrflow-vector`, and listed Qdrant as a source of its layout. The owner's words above replace that reading. The framework's vector review is kept as RRFlow's capabilities and gaps, without the comparison product.
- **Neither is in the codebase.** No name, code or dependency of either enters the product. `check_architecture.py` now fails any file in `rrflow/`, `rrd/` or the root `Cargo.toml` that names one (`rules.reference_products` in `architecture.toml`). Where they still appear is the next section.
- **PostgreSQL is the capability reference.** "Deconstructing it while maintaining its fully capabilities" means the components together must do what PostgreSQL does. Which capabilities the initial version claims is not yet written down (see the framework's open decisions).

## Each part against `main`

| The owner's words | On `main` | Gap |
|---|---|---|
| "concurrent writes" | Transactions run concurrently on snapshots, but each store publishes one commit at a time: the persistent store takes its write lock for the whole commit (`rrflow/db/src/rrflow_kv/transaction.rs`), rrflowMX one mutex (`rrflow/mx/src/store.rs`) | No concurrent commit path; no group commit measured |
| "sequential configurable" | Snapshot isolation with first-committer-wins write conflicts, fixed (`rrflow/tx`) | No isolation level to choose; nothing prevents write skew, which PostgreSQL's `SERIALIZABLE` does |
| "trace, optimize enhance debug" | Trace targets per library; diagnostic snapshot operations in the contract | No `dev/` folder or `dev` feature in any crate (framework 3) |
| "a true bi-temporal memory engine" | Valid time and a known-at log cursor are both query inputs (`AT VALID … KNOWN …`) | A claim's transaction time is supplied by the client ([POAM-096](../poam/rrflow-1.0-alpha/poam-096.md)); "known at" is a cursor, not a time |
| "the graph still allows AI dynamic multiple parallel thinking instances" | Not checked | — |
| "templates and different skills and boundaries … golden patterns … readme, system, and then agents.md … warp the AI directly to the knowledge boundaries of that project" | This repository has that shape for itself (`README.md` warp points, `AGENTS.md`); attunement proposes project integration (`rrflow/attunement`) | Whether the engine generates those files for a project was not checked |
| "canonical headers machine code generated that also guide the code and reasoning database grow together" | The workspace map is generated from `architecture.toml` | No generated file header |
| "the relationships, the vectorDB all working with rrflowQL graph reasoning" | rrflowQL has graph traversal and joins; vector search has bi-temporal visibility | Filtered vector search runs the filter after the graph search (framework 6) |
| "a semantic router modular that is properly imported and used, as for the classifier, the ability to implement a system one controller" | LFG (classifier) and SWAG (System One router) are external integrations | The 98% routing target of 2026-11-17 has no labelled set; the classifier measured 54.5% |
| "toggle for our internal build to enable dev tools" | No `dev` feature; the CLI's feature list has none | Not built |

## Where SurrealDB and Qdrant still appear

Measured with `git grep -i -E "surreal|qdrant"` on 2026-11-30, engine at `dabe4e114` with this record's changes, Connectome at `c39d8888`.

| Where | Files | What it is | What happens to it |
|---|---|---|---|
| Engine product code: `rrflow/`, `rrd/`, root `Cargo.toml` | 0 | Three comments and one test name, in `rrflow/ql/src/bm25.rs` and `rrflow/db/src/lexical.rs`, named the BM25 reference; none had code or a dependency | Removed with this record; now a hard check |
| Engine instruction and framework records: `AGENTS.md`, agent bootstrap, framework, roadmap, restructure plan | 0 | Named as references to adapt code from, or as layout models | Corrected with this record |
| Lab: `lab/` (15), `eval/` (36), `scripts/evaluation/` (2) | 53 | Adapters that start each product and measure it as a competitor, their settings, workloads and results | **Owner ruling**: keep as measurement of outside systems, or remove |
| Evidence: `docs/evidence/` | 96 | Dated results and records of past comparison runs | **Owner ruling**, with the Lab |
| Other engine records: POA&M 14, roadmap 15, reference 9, research 9, architecture 6, history 4, objectives 1, decisions 1, and the execution inventory | 60 | Capability comparisons, parity items, past plans, links to the products' documentation | Next package: each restated as an RRFlow capability; the two research inventories named for the products are rewritten as capability lists. The owner's own words quoted in owner-direction records stay verbatim |
| Connectome running code | 58 | `src/vendor/rrflow-client.ts` re-exports SurrealDB's JavaScript client under the name `RRFlow`; 55 files under `src/` import it or a SurrealDB package, or list one; `@surrealdb/wasm` runs a SurrealDB engine in the browser (`src/connection/rrflow.tsx`, `src/adapter/mini.tsx`); SurrealQL's WASM parser backs `src/shared/util/rrflowql/v2.tsx` and `v3.tsx`; four dependencies in `package.json` and their build settings in `vite.config.ts`; `tests/visual/seed.surql` | All of it is the inherited client behind the inherited views. **Owner ruling** on how it goes (below) |
| Connectome `NOTICE` | 1 | The MIT attribution for the code Connectome took from its upstream client | Stays while any of that code remains: the MIT License requires the notice in every copy of a substantial portion. It goes with the last of that code |

How the inherited client leaves Connectome is a conflict between owner statements, recorded here and asked, not decided:

- 2026-11-30: "please do not let them be in my codebase".
- 2026-10-24 and later: no visual regressions; every inherited screen is captured first and a replacement must match or improve it; inherited views are re-authored in place, not dropped.

What makes the choice smaller: the 49 reachable inherited screens and states are already captured in both themes, with a digest per image (`tests/visual/baseline/inherited/38142b7/`). The shipped application cannot reach them: every new connection opens the RRFlow runtime, and an inherited connection fails right after it connects (`tests/visual/README.md`). The choice is between deleting the inherited client now, then re-authoring each view from its captures on the RRFlow SDK; and re-authoring each view first, deleting the client with the last one.

## The Connectome direction against Connectome `main`

Read on 2026-11-30 at `c39d8888`.

| The owner's words | In Connectome | Gap |
|---|---|---|
| "when we do a build the routes and then the UI page itself allow us to group via tabs" | Built for the runtime areas. An area is a folder under `src/routes/runtime/$id/` whose `route.tsx` declares `staticData.area`; each route file in it that declares `staticData.menu` is a tab. The router's build plugin writes `src/app/router/routeTree.gen.ts`, and the rail and tabs are generated from it. `scripts/check-menu.mjs` keeps the 17 August views as a floor | The inherited views sit behind one route with a hand-written list (`src/routes/c/$connection/$view.tsx`). A third level of tabs would put files five folders below `src/`, past the limit of four |
| "boring predictable hypermodular colocated patterns" | Features colocated under `src/features/`; `scripts/check-architecture.mjs` fails a feature that imports another and a folder of more than 12 source files | 19 top-level folders under `src/`. Two layouts side by side: 101 PascalCase folders and 118 `index.tsx` files from the inherited client, beside kebab-case files in `src/features/runtime/`. Three naming rules disagree: `src/GOVERNANCE.md`, `src/features/GOVERNANCE.md` and framework rule C5. 44 files are five folders below `src/` |
| "custom file extensions that copy what the really really really smart people do" | None. One generated file, `routeTree.gen.ts` | A file's kind is not in its name |
| "linked to a base file that has its minimal requirements defined … if its a human required entry we get a todo list if its a machine coded thing the variable then gets populated at build" | One instance: `AreaEntry` and `MenuEntry` (`src/app/router/menu.ts`) type every route's `staticData`, so a new required field fails `tsc` in every route file that lacks it, and the route tree is regenerated at build | No base contract for views, services, state or schemas; no to-do list output |
| "canonical headers that will help us automatically develop documentation that truly changes automatically as the code changes" | 16 of 549 source files open with a doc comment | No header standard; no generated documentation |

The framework section for this, Connectome's file kinds, their base contracts, the header and the generated map, is the next framework package. Its order against the engine packages is the owner's call: the roadmap puts Connectome after the engine restructure and the ACID and PostgreSQL proof.

## Records changed with this record

- [Framework](../architecture/code-structure-and-conventions.md): SurrealDB and Qdrant removed as layout sources; the permission to use Qdrant code removed from the open decisions; the vector review kept as capabilities and gaps; PostgreSQL named as the capability reference; package 11 is ACID and PostgreSQL capabilities.
- [`AGENTS.md`](../../AGENTS.md) and the [agent bootstrap](../reference/agent-bootstrap.md): products RRFlow is compared with are capability references only.
- [Restructure plan](../../.ai/plan-engine-restructure.md): no longer "modelled on" another product.
- `architecture.toml` and `scripts/ci/check_architecture.py`: the `reference_products` rule.
- [Roadmap](rrflow-1.0.md): the proof after the restructure is ACID and PostgreSQL's capabilities.
- [POAM-096](../poam/rrflow-1.0-alpha/poam-096.md): the client supplies a claim's transaction time.
