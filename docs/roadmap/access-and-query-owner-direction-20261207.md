# Accounts and access, rrflowQL, RRD and the rules taxonomy: owner direction of 2026-12-07

**Status:** active owner direction record; not an accepted decision, plan or status
**Coordinate:** `rrflow://rrflow-instance/data/work-package/access-and-query-owner-direction`
**Owner:** records what the repository owner said on 2026-12-07 about RRFlow's own accounts and access, what rrflowQL is, the fast-path and slow-path split, what RRD is, who owns schema, and how the rules and the root `ARCHITECTURE.md` are organized; the [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority
**Verified against:** `main` at `a724c89b5` on 2026-12-07, by reading the files named below; rows marked "not checked" were not read
**Continues:** [owner direction of 2026-12-05](storage-features-owner-direction-20261205.md)

## The owner's words

The owner wrote these in their own project chat on 2026-12-07. They reached this repository's session word for word. Times are UTC. Typos and capitals are the owner's and are kept.

**18:18, asking for the rules rewrite and the devtool:**

> No I asked that you properly rewrite and ensure that my constraints are properly being organized taxonomy clear provenance and separate files and folders I also need all of my rules and constraints and todo and have a dynamic devtool I can even properly evolve into a devtool for all context engineering where we have a tool that will parse and identify and will have its own sqlite and capable of allowing us to identify things authored by the AI and properly have it so the devtool is commercial grade since for vibecoders and developers it should make the UI easy to absorb and navigate different routes and tabs

**19:34, on keeping code because it is used:**

> We need to audit and ensure we are authoring this properly just because they are used does not make it right you are to understand we are in pre release and I have not seen this ever operate as I have requested

**20:52, answering which crate owns schema (the choices offered were rrflowQL, rrflowDB or a new schema crate):**

> rrflowQL

**20:55, on `ARCHITECTURE.md`:**

> The yes will.come.you need to audit and explain how the fuck this is not being built with this translated and fully defined in my existing documentation it needs to have artitecture.md properly be organized by taxonomy and then also provide direct links the AI can warp to them for deeper and reasoning and context and planning

**23:30, after being given a list of ten decisions:**

> what decisions could I possibly need to make

**23:40, the access model:**

> record users, JWT access, and  system access, RBAC, bearer access,

**23:43, what rrflowQL and RRD are:**

> rrflowQL is the unified, multi-modal query and execution language for the rrflow engine (rrflowDB, rrflowKV, rrflowLSM, rrflowCLS, and rrflowMX), designed to deliver every capability of SurrealQL while compiling directly into native Rust execution paths over Apache Arrow DataFusion
> rrflowQL must implement a Fast-Path / Slow-Path Execution Split
> RRD is literally just rrflow running, the daemon as you would have systemd etc right?

"rrflowCLS" is read as rrflowCLD; no crate named rrflowCLS exists or is planned. The question about RRD was answered yes: RRD is the server process itself, and systemd or another service manager starts and restarts it.

**23:45, accounts:**

> RRFLOW HAS FUCKING LOGIN AND PASSSOWRD/ACCOUNTS LIKE ANY OTHER AI ENGINE/PLATFORM WOULD I SPECIFICALLY SAID THIS AND GOT THE OPPOSITE DOCUMENTED MOTHER FUCKER

**23:46, build:**

> STOP FUCKING PROMISINMG AND BUILD THE FUCKING CODE SO I CAN FINALLY FUCKING START TESTING AND OPTIMIZING THIS WHY THE FUCK DO I HAVE TWO YEARS AND FUCKING NOTHING GET THE FUCKING SURREAL CODE AUTHORED AS RRFLOW GET IT HTE FUCK OUT OF CONNECTOME AND GIVE ME THE FUCKING UI MEASUREMENTS AND INTERNAL BUILDS TO GROW AND EVOLVE AND ESTABLISH BASELINE CONFIGURATIONS AND SUGGESTED DEFAULTS MOTHER OF FUCKING GOD AT THIS POINT IF EEL LIKE I HAVE NOTHING

## What it says, mapped to the records

| Subject | Owner's words today | Earlier record | Agrees? |
|---|---|---|---|
| Accounts | RRFlow has its own logins, passwords and accounts, with record users, JWT access, system access with RBAC, and bearer access | [README](../../README.md) "Authentication, authorization, read stamps" invariant and "authenticated daemon"; three lines written by AI sessions on 2026-12-05 said RRFlow does no auth (listed below) | README agrees; the three lines contradict the owner and are corrected in this pull request |
| rrflowQL | RRFlow's own multi-model language, every capability of SurrealQL, compiled to native Rust over Arrow DataFusion | README line 41 called rrflowQL "relational, SQL-like"; the 2026-11-26 crate table puts the DataFusion planner in rrflowQL ([structure record](engine-structure-owner-direction-20261129.md)); "SurrealQL ... is what rrflowQL is suppose to be" (2026-12-05) | the crate table and the 2026-12-05 words agree; README line 41 is corrected in this pull request |
| Fast and slow paths | rrflowQL must split execution into a fast path and a slow path | README invariant "rrflowQL fast and analytical paths over stamped Arrow/DataFusion work" | yes |
| RRD | RRD is RRFlow running as a daemon, started by a service manager | crate table: RRD is the daemon | yes |
| Schema | rrflowQL owns schema | the crate table names no schema owner; `architecture.toml` places schema types in `rrflow-core` | the owner settles the gap; the code departs |
| Decisions | do not put to the owner a decision their own recorded words already answer | none | new |
| Code that is used | being used is no reason to keep a design in pre-release; show it operating | [AGENTS.md](../../AGENTS.md) "no compatibility, no legacy" (2026-11-16) | yes |
| Rules and `ARCHITECTURE.md` | rules, constraints and todos in a taxonomy with provenance, one file each; `ARCHITECTURE.md` by taxonomy with direct links | none | new; the root [ARCHITECTURE.md](../../ARCHITECTURE.md) and [rules index](../reference/rules/README.md) start it |

## Each part against `main`

Read on `main` at `a724c89b5`. A claim names the file.

- **Bearer access: built.** RRD checks bearer tokens on every HTTP request (`rrd/server/src/http/auth.rs`) against keys the engine issues (`rrd/engine/src/engine/token_key.rs`).
- **System access with RBAC: partial.** Principals are users, services or nodes with roles and grants (`rrflow/security/src/model.rs`, `PrincipalKind` and `Role`). No owner, editor and viewer roles at instance, namespace and project level exist.
- **JWT access: partial.** RRD issues and checks HS256 tokens it signed itself (`rrflow/security/src/repository.rs`, `rrd/engine/src/engine/security.rs`). Tokens from another issuer are not accepted.
- **Accounts with passwords: missing.** No account record, password hash or sign-in operation exists.
- **Record users: missing.** No sign-in maps a person to a record with table and field permissions.
- **rrflowQL over DataFusion: departs.** rrflowQL plans with its own planner (`rrflow/ql/src/lib.rs`) and hands DataFusion only finished rows (`rrflow/ql/src/fusion.rs`).
- **Fast and slow paths: missing.** Every query copies its rows into memory first; F-01 in [Gate F](rrflow-1.0/gate-f.md) is open.
- **Schema in rrflowQL: departs.** Schema types sit in `rrflow-core` and again in `rrd/contract`, with converters between them.

### Follow-up, 2026-12-13

> I need to know tests are getting created through a proper check list that will ensure our tests are properly being organized and properly using playwright to then test the actual user experience not just individual 200s and hundreds and hundreds of tests that are just wasting CI, time and money when it is not demonstrating flow or intent

The [test admission checklist](rrflow-1.0-execution/change-authoring.md#test-admission-checklist) governs new and extended coverage. The December 7 schema inventory above is historical. The [S0 engineering plan](connectome-conversion-engine-packages-engineering-plan.md#54-schema-9-rows) tracks the current public schema text and the remaining persisted type and commit boundaries.

## Records changed with this record

- [Capability coverage list](../reference/components/capability-coverage.json): row `security.users` changes from `rejected` ("Owner: RRFlow does no auth") to `missing`. The rejection was written by an AI session on 2026-12-05 (`a9c64ca79`, pull request #563) and quotes no owner words.
- [Capability coverage list journal](../evidence/change-journals/gate-c/capability-coverage-list-20261205.md): its summary line said users and access methods were rejected because "RRFlow does no auth"; corrected to point here. Same commit.
- [Agent branches, time travel and filtered vectors engineering plan](agent-branches-time-travel-filtered-vectors-engineering-plan.md): its binding rules said "the engine does no authentication" (`ec9ce6481`, pull request #565, AI-written); removed.
- [README](../../README.md) line 41: "relational, SQL-like query and planning layer" replaced with the owner's definition.

No owner quote anywhere in this repository says RRFlow does no authentication.

**Not changed here and still departing:** README line 24 and its topology invariant, and [instance topology](../architecture/instance-topology.md#locked-alpha-topology), still say one RRD for each project. The owner's answer of 2026-12-03 in the [identity record](engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03) is one running engine serving many projects. The capability list's `scope.namespaces` row is still `rejected`, against the same answer. Both are listed in [ARCHITECTURE.md](../../ARCHITECTURE.md) and are corrected in a later increment.
