# RRFlow as a bi-temporal memory engine on PostgreSQL's capabilities: owner direction of 2026-11-30

**Status:** active owner direction record; not an accepted decision, plan or status
**Coordinate:** `rrflow://rrflow-instance/data/work-package/engine-identity-owner-direction`
**Owner:** records what the repository owner said on 2026-11-30 and maps each part to what `main` holds; the [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority
**Verified against:** `main` at `a47fd00a3` on 2026-11-30, by reading the named files; rows marked "not checked" were not read
**Continues:** [owner direction of 2026-11-24 to 2026-11-29](engine-structure-owner-direction-20261129.md)

## The owner's words

Typos are the owner's and are kept.

> ignore surrealDB they are a competitor i should of ignored that but you need to make sure the code is truly clean and represented by this. We are taking postgres, and deconstructing it while maintaining its fully capabilities. This means concurrent writes, sequential configurable and built so we can trace, optimize enhance debug, and grow this once we have the initial version. We want this properly understood so that rrflow is truly being developed as a true bi-temporal memory engine. Stay in audit mode and understand I am asking for senior dev advice not cheering my idea on falsely but grounded in facts. Since we want to have rrflow be an advance memory system seamlessly working where the graph still allows AI dynamic multiple parallel thinking instances that then produce concite, but direct verbose planning and instructions reasoning, and we have different internal guidance and nudges for the AI to utilize where our templates and different skills and boundaries get properly established where we have golden patterns established that have readme, system, and then agents.md work where we have them warp the AI directly to the knowledge boundaries of that project reasoning in the brain. We start to have canonical headers machine code generated that also guide the code and reasoning database grow together, the relationships, the vectorDB all working with rrflowQL graph reasoning where it allows based on the prompt to have a semantic router modular that is properly imported and used, as for the classifier, the ability to implement a system one controller, and have toggle for our internal build to enable dev tools that are actually taken the time where they are all modular code but properly built for easily absorbing the data/information

The same day the owner pasted two texts about memory tiers and bi-temporal storage. They read as another assistant's output, so they are context here, not the owner's words; they are kept in the owner's local `.ai/chats/2026-11-30.md`.

## What it changes

- **SurrealDB is a competitor, not a model.** This corrects the owner's own words of 2026-11-25 ("every capability of surreal is rpresented faithfully in my engine") and 2026-11-26 ("Use surrealDB github scaffolding for inspiration"); the owner says so ("i should of ignored that"). The proof that follows the engine restructure is now ACID and PostgreSQL's capabilities. SurrealDB stays in the Lab's comparison set as a competitor that is measured, nothing more.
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

## Records changed with this record

- [Framework](../architecture/code-structure-and-conventions.md): SurrealDB removed as a layout source; PostgreSQL named as the capability reference; package 11 is ACID and PostgreSQL capabilities.
- [Roadmap](rrflow-1.0.md): the proof after the restructure is ACID and PostgreSQL's capabilities.
- [POAM-096](../poam/rrflow-1.0-alpha/poam-096.md): the client supplies a claim's transaction time.
