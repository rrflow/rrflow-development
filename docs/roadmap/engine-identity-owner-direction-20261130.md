# RRFlow as a bi-temporal memory engine on PostgreSQL's capabilities: owner direction of 2026-11-30

**Status:** active owner direction record; not an accepted decision, plan or status
**Coordinate:** `rrflow://rrflow-instance/data/work-package/engine-identity-owner-direction`
**Owner:** records what the repository owner said on 2026-11-30 and maps each part to what `main` holds; the [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority
**Verified against:** `main` at `a47fd00a3` on 2026-11-30 for the first table, at `dabe4e114` with Connectome at `c39d8888` for the later sections, and at `7c29d3048` for the re-authoring map, by reading the named files; rows marked "not checked" were not read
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

Then, four more messages. The second is shortened where marked.

> Please make sure my documentation, my notes are clear.  surrealdb, qdrant, these are not to be inside the codebase.  We are ensuring that rrflow has the capabilities and competes with surrealDB.  We should be able to be faster while providing the same deep reasoning.  We should be able to trigger QWdrant like capabilities HNSW, BM25, they get authored inspired by Qdrant which is much better then surrealDB and having LSM and CLD and our vectorDB MX QL etc

> Connectome needs to have its surrealDB code reauthored to be rrflow […] I cannot have regression but properly improved and aligned to my actual code

> dont even worry about the license

> just focus on no regression properly having rrflow code support those capabilities and get them reauthored with better cleaner UI that is established by connectome already

## What it changes

In one place, the relationship to each product:

| Product | What it is to RRFlow | What enters RRFlow's code or Connectome's |
|---|---|---|
| SurrealDB | The competitor. RRFlow must have its capabilities and be faster, with the same deep reasoning. It was never a model; the owner's words of 2026-11-25 and 2026-11-26 described how the owner envisioned RRFlow working | Nothing: no code, dependency or name |
| Qdrant | The reference for search capabilities, which the owner rates "much better then surrealDB": HNSW, BM25, filtered and hybrid search. RRFlow authors them itself, on rrflowLSM, rrflowCLD, rrflowMX and rrflowQL, and the engine triggers them | Nothing: no code, dependency or name |
| PostgreSQL | The transaction capability bar: concurrent writes, configurable isolation, and the rest of "its fully capabilities" | None today |

- **Records corrected.** Records written by agents had turned SurrealDB into a model to copy ("Modelled on SurrealDB's repository" in the restructure plan; a layout source in the framework) and read the owner's words of 2026-11-28 ("full permission to use their code to advance") as permission to bring Qdrant code into `rrflow-vector`. All are corrected. `AGENTS.md`, the agent bootstrap and the framework now state the table above in the same words.
- **The engine's code is clean, with a check.** `check_architecture.py` fails any file in `rrflow/`, `rrd/` or the root `Cargo.toml` that names either product (`rules.reference_products` in `architecture.toml`).
- **Connectome's inherited client is re-authored as RRFlow, with no regression.** The owner ruled on 2026-11-30, settling the choice this record had asked: each inherited view is rebuilt in Connectome's runtime pattern, on capabilities the RRFlow engine supports, and the old view and its client code go only when the replacement reproduces or improves every captured state. Where the engine lacks the capability, the engine is built first. The map is [below](#connectome-re-authoring-map).
- **The license is not analysed further**, on the owner's word. Connectome's `NOTICE` is not changed.
- **rrflowMX.** "our vectorDB MX" can be read as rrflowMX being the vector database, or as a list (a vector database, rrflowMX, rrflowQL). Today vector search is `rrflow/vector` and rrflowMX is in-memory working state (`rrflow/mx/src/lib.rs`). What rrflowMX is was already an open owner decision (framework section 1); this is recorded there, not decided.
- Which PostgreSQL capabilities the initial version claims is not yet written down (framework decisions).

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
| Lab: `lab/` (15), `eval/` (36), `scripts/evaluation/` (2) | 53 | Adapters that start each product as an outside process and measure it as a competitor, their settings, workloads and results; none contains either product's code | Kept: "faster" can only be shown by measuring the competitor. The owner can overrule |
| Evidence: `docs/evidence/` | 96 | Dated results and records of past comparison runs | Kept with the Lab |
| Other engine records: POA&M 14, roadmap 15, reference 9, research 9, architecture 6, history 4, objectives 1, decisions 1, and the execution inventory | 60 | Competitor comparisons, capability references with links to the products' documentation, past plans | Kept. A search of these files for lines naming either product beside model, copy, port, adopt, layout, scaffold, fork, vendor or dependency wording found three kinds only: rules against copying ("does not make Qdrant a dependency", "Do not import SurrealDB, Qdrant, … as a"), the owner's own quoted words, and descriptions of Connectome's inherited client. None presents either product as a model or a code source, so the planned restatement is dropped |
| Connectome running code | 58 | `src/vendor/rrflow-client.ts` re-exports SurrealDB's JavaScript client under the name `RRFlow`; 55 files under `src/` import it or a SurrealDB package, or list one; `@surrealdb/wasm` runs a SurrealDB engine in the browser (`src/connection/rrflow.tsx`, `src/adapter/mini.tsx`); SurrealQL's WASM parser backs `src/shared/util/rrflowql/v2.tsx` and `v3.tsx`; four dependencies in `package.json` and their build settings in `vite.config.ts`; `tests/visual/seed.surql` | Re-authored as RRFlow, view by view, with no regression (owner, 2026-11-30): the [map](#connectome-re-authoring-map) |
| Connectome `NOTICE` | 1 | The attribution for the code Connectome took from its upstream client | Not changed |

## Connectome re-authoring map

Measured on 2026-11-30 with Connectome at `c39d8888` and the engine at `7c29d3048`. The inherited views are the nine that `src/routes/c/$connection/-database-views.tsx` mounts. Their 49 captured states are in `tests/visual/baseline/inherited/38142b7/manifest.json`, in both themes. "Engine" lists endpoints in the engine's catalogue (`rrd/contract/src`); "Connectome" lists what the runtime areas under `src/routes/runtime/$id/` already show. A capability marked "none found" was searched for and not found; it was not proven absent.

| Inherited view and its captured states | Engine has | Connectome runtime has | Missing |
|---|---|---|---|
| Query: three starters, seeded and graph-traversal queries, the result-mode menu and five result modes (combined, individual, graph, table, live), variables, saved, history | `/v1/query`, `/v1/query/live/poll`, `/v1/subscriptions/open` and `close`, `/v1/query/export` | Workbench › Query lab (`src/features/runtime/query-lab/`): starters, variables, rows, answer | Connectome: no result-mode switch, saved queries or history found in the Query lab. Engine: none found missing |
| Explorer and inspector: table list, a record, a relation table, the record creator, the inspector's content and relations, the geography drawer | `/v1/data/schema`, `/v1/query`, `/v1/transactions` with preview and commit; rrflowQL has a geometry kind (`rrflow/ql/src/plan/fields.rs:234`) | Knowledge › Tables (`src/features/runtime/tables/`); Knowledge › Records with an inspector (`src/features/runtime/records/`) | Connectome: creating and editing a record; a map for geometry values. Whether the client's `previewChange` and `commitChange` cover a record write was not checked |
| Designer: schema graph, table drawer, options, help, the table creator | Schema read: `/v1/data/schema` | Schema data in the Tables and Records tabs | Engine: no schema-definition statement or endpoint found in `rrflow/ql/src` or the catalogue. Connectome: a schema graph tab |
| Documentation: per-table API documentation | `/v1/schema/openapi`, `/v1/schema/endpoints` | System › API (`src/features/runtime/api/`, `api-reference/`) | Compare with the capture; 12 files in `src/features/documentation/` use the old client |
| Import and export: export and import dialogs, backup and restore in settings | `/v1/backups`, `/v1/backups/list`, `/v1/restores`, `/v1/query/export` | The client has `createBackup` and `restoreBackup` (`src/rrflow/session.ts`); no runtime view calls them | Connectome: a Storage view of them. Engine: no file-import endpoint found |
| Authentication: the access list and a user | `/v1/sessions`, machine API keys only | System › Policies (what it shows was not checked) | Engine: no user accounts or access definitions |
| Functions: the list and one function | None found | None | Engine: user-defined functions |
| Parameters: the list and one parameter | None found; query variables exist | Query lab variables | Engine: stored parameters |
| GraphQL (built behind `VITE_FFLAG_GRAPHQL_VIEW`) | None found | None | Engine: a GraphQL endpoint |

Shared pieces, used by several views:

| Piece | Today | RRFlow replacement | Missing |
|---|---|---|---|
| Client and value types | `RRFlow` imported in 23 places, `escapeIdent` 17, `RecordId` 13, then `Table`, `StringRecordId`, `Duration`, `Uuid`, `CborCodec` and six more, from the SurrealDB client | Connectome's RRFlow client (`src/rrflow/`) and types from the engine's `/v1/schema/openapi` | Whether `src/rrflow/client` is generated from the engine was not checked |
| Editor syntax checking | SurrealQL's WASM parser, two versions (`src/shared/util/rrflowql/v2.tsx`, `v3.tsx`) | rrflowQL's own lexer and parser (`rrflow/ql`) | Engine: a parse-and-check operation, or a WebAssembly build of the rrflowQL parser; neither exists |
| Sandbox and embedded runner: onboarding, the embed generator, the runner | SurrealDB's engine compiled to WebAssembly, run in the browser (`src/connection/rrflow.tsx`, `src/adapter/mini.tsx`) | A local RRFlow instance, as the development loop already starts, or a WebAssembly build of RRFlow | Engine: either one, chosen in its package |
| Namespaces and databases: two creation dialogs and two lists | SurrealDB's namespace and database | Domains: one engram per project, and a domain is its catalogue namespace ([instance topology](../architecture/instance-topology.md)) | Engine: no domain operation in the catalogue |
| Shell: overview, command palette, connection menu, settings | Mostly no engine dependency; three shell dialogs use the old client (`src/shell/components/App/modals/data/data-export.tsx`, `data-import.tsx`, `table.tsx`) | Kept and restyled in the runtime pattern | With the views they serve |

How each step lands, so that nothing regresses:

1. Connectome's first package adds a ratchet check: the list of files that import the inherited client or a SurrealDB package, which may only shrink. No new file can take the old client from then on.
2. One view per package, in this order: Query, Explorer and inspector, Documentation, Import and export (the engine has what they need); then each view whose engine capability is missing, after its engine package: Designer, Authentication, Functions, Parameters, GraphQL, the sandbox and runner, and namespaces as domains.
3. Each package re-authors the view in the runtime pattern (a route file per tab under `src/routes/runtime/$id/`, the feature under `src/features/runtime/`), captures it in both themes, and compares every captured state of the old view. It deletes the old view and its client imports in the same package only when every state is reproduced or improved.
4. A view whose engine capability is missing stays as it is until the engine package lands.
5. The client, the WASM engine, the parser and their four dependencies go with the last view that uses them.

## The Connectome direction against Connectome `main`

Read on 2026-11-30 at `c39d8888`.

| The owner's words | In Connectome | Gap |
|---|---|---|
| "when we do a build the routes and then the UI page itself allow us to group via tabs" | Built for the runtime areas. An area is a folder under `src/routes/runtime/$id/` whose `route.tsx` declares `staticData.area`; each route file in it that declares `staticData.menu` is a tab. The router's build plugin writes `src/app/router/routeTree.gen.ts`, and the rail and tabs are generated from it. `scripts/check-menu.mjs` keeps the 17 August views as a floor | The inherited views sit behind one route with a hand-written list (`src/routes/c/$connection/$view.tsx`). A third level of tabs would put files five folders below `src/`, past the limit of four |
| "boring predictable hypermodular colocated patterns" | Features colocated under `src/features/`; `scripts/check-architecture.mjs` fails a feature that imports another and a folder of more than 12 source files | 19 top-level folders under `src/`. Two layouts side by side: 101 PascalCase folders and 118 `index.tsx` files from the inherited client, beside kebab-case files in `src/features/runtime/`. Three naming rules disagree: `src/GOVERNANCE.md`, `src/features/GOVERNANCE.md` and framework rule C5. 44 files are five folders below `src/` |
| "custom file extensions that copy what the really really really smart people do" | None. One generated file, `routeTree.gen.ts` | A file's kind is not in its name |
| "linked to a base file that has its minimal requirements defined … if its a human required entry we get a todo list if its a machine coded thing the variable then gets populated at build" | One instance: `AreaEntry` and `MenuEntry` (`src/app/router/menu.ts`) type every route's `staticData`, so a new required field fails `tsc` in every route file that lacks it, and the route tree is regenerated at build | No base contract for views, services, state or schemas; no to-do list output |
| "canonical headers that will help us automatically develop documentation that truly changes automatically as the code changes" | 16 of 549 source files open with a doc comment | No header standard; no generated documentation |

The framework section for this, Connectome's file kinds, their base contracts, the header and the generated map, is the next framework package. Two owner statements set different orders, recorded here and asked: on 2026-11-25 the engine, then the ACID proof, then Connectome (the roadmap follows it); on 2026-11-30, "just focus on no regression properly having rrflow code support those capabilities and get them reauthored".

## Records changed with this record

- Second change, the same day: the four later messages; the table of what each product is to RRFlow, stated in the same words in [`AGENTS.md`](../../AGENTS.md), the [agent bootstrap](../reference/agent-bootstrap.md) and the [framework](../architecture/code-structure-and-conventions.md); the third statement on rrflowMX in the framework; the Lab, evidence and other records kept; the Connectome re-authoring map.
- [Framework](../architecture/code-structure-and-conventions.md): SurrealDB and Qdrant removed as layout sources; the permission to use Qdrant code removed from the open decisions; the vector review kept as capabilities and gaps; PostgreSQL named as the capability reference; package 11 is ACID and PostgreSQL capabilities.
- [`AGENTS.md`](../../AGENTS.md) and the [agent bootstrap](../reference/agent-bootstrap.md): products RRFlow is compared with are capability references only.
- [Restructure plan](../../.ai/plan-engine-restructure.md): no longer "modelled on" another product.
- `architecture.toml` and `scripts/ci/check_architecture.py`: the `reference_products` rule.
- [Roadmap](rrflow-1.0.md): the proof after the restructure is ACID and PostgreSQL's capabilities.
- [POAM-096](../poam/rrflow-1.0-alpha/poam-096.md): the client supplies a claim's transaction time.
