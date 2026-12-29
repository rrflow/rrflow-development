# RRFlow architecture map

**Status:** active navigation map; it holds no decision, plan or status of its own
**Owner:** maps every area of RRFlow to the owner's words and to the code, by taxonomy; [README.md](README.md) owns identity and status, and the [rules index](docs/reference/rules/README.md) holds one file per rule

Audited at `main` `a724c89b5` on 2026-12-07, after pull requests #563, #564 and #565 merged. 107 areas. The owner asked for this map on 2026-12-07: "it needs to have artitecture.md properly be organized by taxonomy and then also provide direct links the AI can warp to them for deeper and reasoning and context and planning" ([owner direction of 2026-12-07](docs/roadmap/access-and-query-owner-direction-20261207.md)).

The taxonomy has seven kinds: vision (VIS), architecture (ARC), engine (ENG), process (PRC), answered decisions (DEC), owner direction (QTE), and todos (POA&M entries and gate items). Each entry gets its own file under [docs/reference/rules](docs/reference/rules/README.md). The answered decisions are there now; the other kinds move there in the following increments, and until then this map holds them.

## How to read this file

Status of every section:

- **(a) built to canon**: the owner's canon defines it and the code follows.
- **(b) departs**: the canon defines it and the code does something else.
- **(c) AI-filled**: the canon is silent or contradicts itself, and an AI session wrote the decision that the code follows.

Totals at audit time: **(a) 32 · (b) 44 · (c) 31.** Section 5 answers the open decisions from the owner's own words, so eight (c) entries in this file (ARC-6, ENG-7, ENG-8, ENG-15, ENG-18, ENG-23, ENG-27, ENG-32) are now (b): canon is settled and the code or a record departs from it. ENG-43 was added on 2026-12-07.

Every claim gives `path:line`. An AI agent opens that line to warp to the source; the link goes to the file or heading. Only these files are canon. Everything else under `docs/` was written by AI sessions and is evidence, not authority:

| Short | Canon file |
|---|---|
| README | [README.md](README.md) |
| SPEC | [SPEC.md](SPEC.md) |
| TOML | [architecture.toml](architecture.toml) |
| OD-BT | [bitemporal-reasoning-owner-direction-20261116.md](docs/roadmap/bitemporal-reasoning-owner-direction-20261116.md) |
| OD-DW | [devworld-owner-direction-20261116.md](docs/roadmap/devworld-owner-direction-20261116.md) |
| OD-SD | [storage-and-devassist-owner-direction-20261116.md](docs/roadmap/storage-and-devassist-owner-direction-20261116.md) |
| OD-EB | [engine-baselines-owner-direction-20261119.md](docs/roadmap/engine-baselines-owner-direction-20261119.md) |
| OD-RM | [reference-modules-and-reasoning-fabric-owner-direction-20261120.md](docs/roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md) |
| OD-ES | [engine-structure-owner-direction-20261129.md](docs/roadmap/engine-structure-owner-direction-20261129.md) |
| OD-EI | [engine-identity-owner-direction-20261130.md](docs/roadmap/engine-identity-owner-direction-20261130.md) |
| OD-SF | [storage-features-owner-direction-20261205.md](docs/roadmap/storage-features-owner-direction-20261205.md) |
| OD-AQ | [access-and-query-owner-direction-20261207.md](docs/roadmap/access-and-query-owner-direction-20261207.md) |

In the OD records, only the quoted owner words are canon. The narrative around the quotes was written by AI sessions.

---

## 1. Vision (VIS)

### VIS-1 What RRFlow is: (a)
- Canon: `README.md:3-10`; owner words `OD-ES:14-42` ([section](docs/roadmap/engine-structure-owner-direction-20261129.md#the-owners-words-2026-11-24-to-2026-11-29)); `OD-EI:9` ([section](docs/roadmap/engine-identity-owner-direction-20261130.md#the-owners-words)).
- A bi-temporal reasoning engine. rrflowDB is the native multi-model database, and RRD is the running daemon. Owner, 2026-12-07 ([OD-AQ](docs/roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "RRD is literally just rrflow running, the daemon as you would have systemd etc right?" RRD is the server process itself, which systemd or another service manager starts; one RRD serves many projects (DEC-6).

### VIS-2 Every fact is bi-temporal: (b)
- Canon: `README.md:5` "Every fact it holds carries the time it was true and the time it was known".
- Code: `rrflow/core/src/runtime/model.rs:51-58`. `RuntimeEvent` has no valid time, only claims carry their own transaction time, and rrflowQL's "known" axis is a cursor, not a time.
- Origin: the code dates from Aug 2026 with no AI marker. README:5 was written 15 weeks later (#526, Opus 5.5).

### VIS-3 Every model under one transaction authority: (b)
- Canon: `README.md:38-43`; `SPEC.md:11` "one authoritative runtime change log".
- Code: a second authoritative log at `rrflow/db/src/control.rs:1,12` holds vector collections, the rrflowQL index catalogue and reasoning budgets. `rrflow/core/src/reasoning_tree.rs` is a contract that nothing persists.
- Origin: `e67309b41` (2026-08-23, no marker) and `e63d9fed5` (2026-09-04, no marker). Both predate SPEC and were never revisited.

### VIS-4 Vectors are evidence, never truth: (a)
- Canon: `README.md:36`; `SPEC.md:16-19`.
- Code: `rrflow/vector/src/segment.rs:83,120`; `rrflow/inference/src/lib.rs:1-6`.

### VIS-5 PostgreSQL deconstructed, "properly ACID": (b)
- Canon: `OD-EI:13`, `:101`.
- Code: no listener and no SQL surface (H-08 not started). `docs/roadmap/rrflow-1.0/gate-h.md:155` still rejects SERIALIZABLE.
- Origin: `9fbec8fc9` (2026-10-19, no marker), written before the owner's words.

---

## 2. Architecture (ARC)

### ARC-1 Workspace layout, names and depth: (a)
- Canon: `TOML:7-11,33-40`; `OD-ES:25,35,37`.
- Enforced by `scripts/ci/check_architecture.py`.

### ARC-2 "No kernel": (b) in prose, (c) in canon
- Canon: `OD-ES:34` "there is no kernel only rrd-engine".
- Code: 27 comments and test names still say "kernel", for example `rrd/contract/src/reasoning_tree.rs:3`.
- Canon contradicts itself: `SPEC.md:1` is titled "RRFlow kernel invariants" and `SPEC.md:33` says "The kernel does not read a clock".

### ARC-3 The component crates and what each may use: (b)
- Canon: the owner's table `OD-ES:46-55` ([table](docs/roadmap/engine-structure-owner-direction-20261129.md#the-owners-words-2026-11-24-to-2026-11-29)). LSM, CLD and MX are leaves; TX uses LSM and MX; KV uses TX, LSM, CLD and MX; CX uses KV and TX; QL uses KV, TX and MX; DB uses all of them.
- Code:
  - `TOML:117`: QL uses `rrflow-db`.
  - `TOML:123`: CX uses `rrflow-db` and `rrflow-lsm`.
  - `TOML:111`: vector uses `rrflow-db`.
  - `rrflow-kv` does not exist. It is a module at `rrflow/db/src/rrflow_kv/` (`TOML:103-104`).
  - `rrflow-db` does not compose CLD, QL or CX.
- Origin: the manifest `e89e9700c` (Fable 5.2, #521) recorded these edges as `pending` instead of fixing them.
- (c) gaps the AI filled: `rrflow-core` and `rrflow-arrow` exist, though the table names no shared-types crate (`TOML:81,87`); `rrflow-vector` and `rrflow-cx` are outside the eight crates (`TOML:109-112,157-159`).

### ARC-4 Component logic lives in its component: (b)
- Canon: `OD-ES:27` "boundaries/domains to actually reflect rrflowDB rrflowKV rrflowTX rrflowCX rrflowQL rrflowMX".
- Code: transaction, query, vector, cold-storage and security logic sits in one flat folder, `rrd/engine/src/engine/`: about 70 files and 98,801 lines, 46,859 of them tests.
- Origin: `9a82524ac` (2026-08-24, no marker). The planned `kv/`, `tx/`, `ql/` and `cld/` folders were never made.

### ARC-5 rrflowTX is the time and transaction crate: (b)
- Canon: `OD-ES:51` "MVCC timestamps, ReadStamp, two-phase commit, conflict resolution"; `OD-ES:38` "default rulings we can over[ride]".
- Code: `rrflow/tx/src/lib.rs:1-13` holds a byte-transaction contract only. ReadStamp is in `rrflow/core/src/runtime/stamps.rs:13` and conflicts are in `rrflow/lsm/src/transaction.rs`.
- Origin: `a29387d2f` (#527, Opus 5.5). It cited the table and listed what it left out.

### ARC-6 rrflowMX: (b), answered by DEC-1
- Canon: `OD-ES:21` "a memory and knowledge layer for AI agents" (11-25) against `OD-ES:50` "In-memory working state, volatile buffers, vector/BM25 memory indexes" (11-26).
- Code: `rrflow/mx/src/lib.rs:1-9` is one versioned byte map with no vector or BM25 index. It is open conflict DEC-1.

### ARC-7 One binary; separate processes; pause services: (b)
- Canon: `OD-ES:19` "a binary in the end"; `OD-ES:23` "ability to pause services to patch or stop".
- Code: twelve product binaries, and no pause, resume or drain operation.
- Origin: the five-state lifecycle in the framework doc is AI elaboration (`fe5d0bcf4`, Opus 5.5, #526) and was never built.

### ARC-8 Internal build with `dev/` trace code: (b)
- Canon: `OD-ES:24`; `OD-EI:134`.
- Code: no crate has a `dev` feature or a `dev/` folder.

---

## 3. Engine (ENG)

### 3.1 Time

**ENG-1 Valid time on stored facts: (a)**
- Canon: `SPEC.md:25`.
- Code: `rrflow/core/src/claim.rs:62-66`.

**ENG-2 Transaction time is when RRFlow recorded it: (b)**
- Canon: `SPEC.md:26` ([Time](SPEC.md#time)); `OD-ES:18` "rrflowTX is TT transaction time".
- Code: `rrd/contract/src/transaction.rs:17` takes a public client `tx_time`, which `rrd/engine/src/engine/model/lower.rs:584` stores as given. Tracked as POAM-096 and still open.
- Origin: `b7c925c69` (2026-08-23, no marker).

**ENG-3 Claim resolution order: (b)**
- Canon: `SPEC.md:59-60`.
- Code: `rrflow/core/src/temporal.rs:85` now orders by the client's `tx_time`.
- Origin: `be4116bc8` (#525, Opus 5.5, 2026-11-29). It cited OD-BT and missed SPEC.

**ENG-4 One read stamp, snapshot visibility, closing and reopening deterministic: (a)**
- Canon: `SPEC.md:29-31,43`.
- Code: `rrflow/core/src/runtime/stamps.rs:13`; `rrflow/lsm/src/transaction.rs:1-9`.

### 3.2 Transactions and durability

**ENG-5 All or nothing; recovery fails loudly: (a)**
- Canon: `SPEC.md:69,75` ([Transactions](SPEC.md#transactions-and-durability)).
- Code: `rrflow/lsm/src/wal.rs:524`; `rrflow/lsm/src/tail_repair.rs:1-2`.

**ENG-6 Concurrent writes: (b)**
- Canon: `OD-EI:13` "This means concurrent writes"; `OD-SD:31` rejects one writer.
- Code:
  - `rrflow/lsm/src/database.rs:236` "Single-writer".
  - `rrflow/db/src/rrflow_kv/types.rs:77` puts the database behind `RwLock<Database>`.
  - Every commit swaps one cursor for the whole scope (`rrflow/core/src/runtime/model.rs:108-116`).
- Origin: `b37d48923` (2026-08-19, no marker) and `c914da26a` (#281, Opus 5.5). A partial relaxation, `66c4dfed4` (#497), cites POAM-071, not canon.

**ENG-7 Isolation level: (b), answered by DEC-9**
- Canon is silent. Nearest is `OD-EI:13` "maintaining its fully capabilities".
- Code: snapshot isolation only (`rrflow/lsm/src/transaction.rs:7-9`).

**ENG-8 Commit durability: (b), answered by DEC-9**
- Canon is silent on whether a returned commit is on disk.
- Code: `rrflow/tx/src/transaction.rs:15-20` allows `Durability::Buffered`.

**ENG-9 "Authenticated" integrity: (c)**
- Canon: `SPEC.md:74` uses the word but never defines it.
- Code: WAL frames use unkeyed CRC32C (`rrflow/lsm/src/wal.rs:524,712`).

### 3.3 Storage tiers

**ENG-10 rrflowLSM, a custom LSM-tree with segment v6 and compaction: (a)**
- Canon: `OD-ES:48`.
- Code: `rrflow/lsm/src/segment/format/layout.rs:5`.

**ENG-11 rrflowLSM captures and beats Fjall: (b)**
- Canon: `OD-SD:23`; `OD-SF:12` "aiming to beat fjall".
- Code: one tree, one log, no keyspaces (`rrflow/lsm/src/database.rs:239-260`).

**ENG-12 No Fjall in the product: (b)**
- Canon: `OD-SF:34` "Move it to the Lab" (12-06).
- Code: `rrflow/kv/Cargo.toml` keeps `fjall = "=3.1.8"` as an optional dependency behind `fjall-baseline`, with `rrflow/kv/src/fjall_baseline.rs` ([where it lives and how it is run](docs/reference/storage/rrflowkv-benchmark-harness.md#fjall-comparison-baseline)).
- Decision: [ADR-0013](.ai/decisions/0013-adapters-for-outside-systems.md) (2026-12-29) makes it a library adapter in the lab; not moved.
- Origin: `a2f954ceb` (#405, Sonnet 5.5).

**ENG-13 Parquet and Vortex interchangeable, winner made native: (b), answered by DEC-2**
- Canon: `OD-EB:16` "paraquet was only suppose to be used to test".
- Code: `rrflow/cld/Cargo.toml:10` makes `cld-parquet` the default, and the default install writes Parquet.
- Origin:
  - `75815cbe3` (#329, Opus 5.5) turned it on.
  - `81ba30b22` (#498, no marker) added a "scope update" that quotes no owner words.
  - `ac1d858dc` (#503, no marker) made it the crate default.

**ENG-14 CLD formats interchangeable and managed in the UI: (a) for the port, (b) for the UI**
- Canon: `OD-SF:12`; `OD-EI:120`.
- Code: `rrflow/cld/src/history.rs:27-33`. The encoding is fixed at install (`rrd/contract/src/deployment/cold_history.rs:18`).

**ENG-15 CLD is a cold tier of the one log: (b), answered by DEC-5**
- Code: a derived, write-only copy that no query reads. The AI decision is at `docs/roadmap/kernel-contract.md:267`.

**ENG-16 rrflowKV routes across MX, LSM and CLD: (b)**
- Canon: `OD-ES:52`.
- Code: `rrflow/db/Cargo.toml` has no `rrflow-cld`.

### 3.4 Query (rrflowQL)

**ENG-17 Every query names valid and known time: (a)**
- Canon: `README.md:5-6`.
- Code: `rrflow/ql/src/syntax/parser.rs:47-50`.

**ENG-18 rrflowQL is its own language; SQL is the PostgreSQL profile: (b), answered by DEC-10**
- Canon: owner, 2026-12-07 ([OD-AQ](docs/roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "rrflowQL is the unified, multi-modal query and execution language for the rrflow engine (rrflowDB, rrflowKV, rrflowLSM, rrflowCLS, and rrflowMX), designed to deliver every capability of SurrealQL while compiling directly into native Rust execution paths over Apache Arrow DataFusion" ("rrflowCLS" read as rrflowCLD). `README.md:41` called rrflowQL "SQL-like"; corrected on 2026-12-07 to the owner's definition.
- Code: a native grammar (`AT VALID … KNOWN`, `MATCH`, `NEAREST`).

**ENG-19 GraphQL inside rrflow-ql: (c)**
- Canon is silent.
- Code: `rrflow/ql/src/graphql.rs:1-7`.

**ENG-20 rrflowQL compiles to native Rust execution paths over Arrow DataFusion: (b)**
- Canon: `OD-ES:54` (rrflowQL holds the "DataFusion logical/physical planner"), and the owner's 2026-12-07 definition quoted in ENG-18 ("compiling directly into native Rust execution paths over Apache Arrow DataFusion").
- Code: rrflowQL plans with its own planner and hands DataFusion finished rows to evaluate (`rrflow/ql/src/lib.rs:1-6`; DataFusion only in `rrflow/ql/src/fusion.rs:9`). Departure.

**ENG-43 Fast-path / slow-path execution split: (b)**
- Canon: owner, 2026-12-07 ([OD-AQ](docs/roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "rrflowQL must implement a Fast-Path / Slow-Path Execution Split". `README.md:266` "rrflowQL fast and analytical paths over stamped Arrow/DataFusion work"; terms defined in `docs/architecture/system-overview.md:86-87` (AI-written).
- Code: no fast or slow path exists in `rrflow/ql` or `rrd/`; every query first copies its rows into `Vec<QueryRow>` snapshots. Gate F item F-01 (`docs/roadmap/rrflow-1.0/gate-f.md:13`), which replaces them with streamed Arrow batches, is open. Departure until the split exists.

**ENG-21 BM25, ANN and TurboQuant triggered dynamically: (b)**
- Canon: `OD-ES:19`.
- Code: the public default is `Exact` (`rrd/contract/src/vector_search.rs:111-113`), and `NEAREST` is exact only (`rrflow/ql/src/execute/nearest.rs`).
- Origin: `781f77bba` (#563, Opus 5.5).

**ENG-22 Hybrid search: (a), exact only**
- Canon: `OD-EI:28`.
- Code: `rrflow/ql/src/execute/hybrid.rs:1-8`.

### 3.5 Schema and constraints

**ENG-23 rrflowQL owns schema: (b), answered by DEC-8**
- Canon: the component table (`OD-ES:46-55`) gives no crate a schema role.
- Code: the types are in `rrflow/core/src/schema/registry.rs:6`, and the checks are in `rrflow/db/.../schema_check.rs` (`7e97ba973`, #563).
- `constraints.rs:1` still says "the kernel remains the verdict authority".

**ENG-24 How schema changes are logged: (c)**
- Code: whole-registry replacements with a free-text migration label (`rrflow/core/src/runtime/model.rs:77-82`).

**ENG-25 Constraints: (c)**
- Canon: the owner's "schemas" are minimum-requirement prompt schemas (`OD-EB:16`; `OD-SD:39`).
- Code: database constraints only (`rrflow/core/src/schema/types.rs:36-98`). No prompt schema exists anywhere.

**ENG-26 A constraints DB, global and per project: (b)**
- Canon: `OD-EI:292`.
- Code: one registry per commit scope.

### 3.6 Topology, projects and namespaces

**ENG-27 One engine serves many projects, each isolated: (b), answered by DEC-6**
- Canon: `README.md:24-25,256` says one RRD instance per project. The owner's answers of 12-03 and 12-04 (`OD-EI:170,188,317`, [answers](docs/roadmap/engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03)) say one engine and a namespace system.
- README was never updated.

**ENG-28 Serving several projects: (b)**
- Code: `rrd/server/src/http/server.rs:119` `bind_projects` (`a8ff4fccf`, #562) is called only by tests. The shipped daemon opens one project (`rrd/server/src/process.rs:17`).

**ENG-29 No compatibility fallback: (b)**
- Canon: `OD-ES:32`.
- Code: `rrd/server/src/http/projects.rs:5-7` lets a one-project server answer a request that names no project.

**ENG-30 Namespaces: (b)**
- Canon: `OD-EI:170`.
- Code: one `instance:<id>` scope. The capability list marks namespaces "rejected" (`docs/reference/components/capability-coverage.json:875-882`, `a9c64ca79`, #563).

### 3.7 Authentication

**ENG-31 RRFlow has its own logins, passwords and accounts: (b), answered by DEC-7**
- Canon: owner, 2026-12-07 ([OD-AQ](docs/roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "RRFLOW HAS FUCKING LOGIN AND PASSSOWRD/ACCOUNTS LIKE ANY OTHER AI ENGINE/PLATFORM WOULD I SPECIFICALLY SAID THIS AND GOT THE OPPOSITE DOCUMENTED", and the access model "record users, JWT access, and  system access, RBAC, bearer access,".
- Code, audited against that model (keep and complete, do not delete):
  - Accounts with passwords: missing. No password, hash or sign-in exists in `rrflow/security`, `rrd/engine` or `rrd/server`.
  - Record users: missing. Users are not records, and no table or field permission is checked against a signed-in record.
  - System access and RBAC: partial. `Principal` kinds User, Service and Node (`rrflow/security/src/model.rs:55,164`), roles with inheritance (`:131`), grants (`:65`).
  - JWT access: partial. RRD issues and checks HS256 JWTs (`rrflow/security/src/repository.rs:186,241`; `rrd/engine/src/engine/security.rs:22`); `repository.rs:259` rejects every other algorithm.
  - Bearer access: built. `Authorization: Bearer` with API keys or JWTs (`rrd/server/src/http/auth.rs:39,118`; `rrd/engine/src/engine/token_key.rs:94`).
- Origin: `3bc71f9e7`, `fa15f88f5`, `f2f699162` (Aug–Sep, no marker); split by `3637c31a6` (Opus 5.5, #384).

**ENG-32 Records that said RRFlow does no auth: corrected on 2026-12-07**
- `docs/reference/components/capability-coverage.json:865-872` marks "Users, sign-in and access methods" `rejected` with the note "Owner: RRFlow does no auth; an upstream identity provider does." (`a9c64ca79`, 2026-12-05, Claude Opus 5.5, #563).
- `docs/evidence/change-journals/gate-c/capability-coverage-list-20261205.md:33` "Rejected: users and access methods (RRFlow does no auth)" (`a9c64ca79`, same).
- `docs/roadmap/agent-branches-time-travel-filtered-vectors-engineering-plan.md:18` "the engine does no authentication" among the rules binding every increment (`ec9ce6481`, 2026-12-05, Claude Opus 5.5, #565).
- None quotes the owner. `README.md:103,118,265` and `SPEC.md:94`, which have RRFlow authenticate, agree with the owner and stay.

### 3.8 Cluster (rrflowDS, named rrflowCX until 2026-12-20)

**ENG-33 CX uses KV and TX: (b)**
- Code: `rrflow/ds/Cargo.toml:22-23` (optional `rrflow-lsm` and `rrflow-db`).

**ENG-34 Consensus through third-party `openraft`: (c)**
- Code: `rrflow/ds/Cargo.toml:27`.

**ENG-35 A Kubernetes operator filed under CX: (c)**
- Code: `rrflow/ds-operator/src/lib.rs:1-5`.

### 3.9 Services around the engine

**ENG-36 Knowledge grows automatically: (b)**
- Canon: `OD-ES:68`.
- Code: opt-in only (`rrd/contract/src/deployment/configuration.rs:19`, `52b899638`, #376).

**ENG-37 Agents research the web and the knowledge DB: (b)**
- Canon: `OD-EI:147`.
- Code: one MCP tool, `rrflow_context` (`rrflow/mcp/src/main.rs:112`).

**ENG-38 Third-party runtimes canon never names: (c)**
- `fastembed`/ONNX at `rrflow/inference/Cargo.toml:19`.
- `rquickjs` and `wasmi` at `rrd/engine/Cargo.toml:75-76`.
- An outbound HTTP exporter at `rrflow/observability/src/lib.rs:1`.
- An edge binary at `rrflow/edge/src/main.rs`.

**ENG-39 No PostgreSQL code or dependency enters: (c)**
- Code: `rrflow/cx/Cargo.toml:11,19-20` has an optional `postgres` client.

### 3.10 Connectome boundary

**ENG-40 The engine side of the boundary: (a)**
- Code: `.gitmodules:1-3`, pinned at `b194c5b06`.

**ENG-41 Connectome's SurrealDB code re-authored as RRFlow: (b)**
- Canon: `OD-EI:24,30`.
- Code: at the pin, 37 files import `src/vendor/rrflow-client.ts`, which re-exports the SurrealDB client, and there are 4 SurrealDB packages.

**ENG-42 SurrealDB and Qdrant out of the codebase: (a) in product crates, (b) in `lab/`**
- Canon: `OD-EI:24,28`.
- Code: since 2026-12-10 no source file in `lab/` names either product; the lab has no adapter named for a product (`lab/systems/src/adapters/declared.rs` runs any definition). The names remain in the definition files under `eval/lab/systems/` and in 9 test and fixture files in `lab/` that replay captured replies.
- Changed 2026-12-29: [ADR-0013](.ai/decisions/0013-adapters-for-outside-systems.md) owns the rule. The product still names neither; in `lab/` a system reached over a network joins by its definition, and a library by a thin adapter named for what it adapts.

---

## 4. Process (PRC)

Full table: `B-process-gates.md` (82 rules).

- **PRC-1 Pre-release, no compatibility: (a).** Canon `OD-ES:32`; `AGENTS.md:10-12`.
- **PRC-2 Your prompts are captured locally: (a).** Canon `OD-ES:42`; `scripts/dev/prompt_log.py`. `.ai/chats/` is ignored by Git.
- **PRC-3 One package, one branch, one PR, merge queue: (c).** No owner quote. The only source is a journal paraphrase at `docs/evidence/change-journals/repository/pr-flow-restoration-20261116.md:9`. AI-worded at `AGENTS.md:3-16` (`e1a6cec34`, Sonnet 5.5, #398).
- **PRC-4 PR limits (5 open, 3 per author, 3-day base): (c).** No owner quote. `scripts/ci/check_pr_governance.py:48-51`, `7691b1170` (Fable 5.1, #314).
- **PRC-5 Pasted text is context, not your words: (c).** An AI wrote the rule (`AGENTS.md:65`) and then decided when it applies (`OD-EI:196,296`).

## 5. Decisions (DEC): each answered from the owner's own words

One file per decision: [docs/reference/rules/decisions](docs/reference/rules/decisions/README.md).

Every item below is answered. Each cites the owner line it rests on. Words the owner said on 2026-12-07 are quoted in the [owner direction of 2026-12-07](docs/roadmap/access-and-query-owner-direction-20261207.md) (OD-AQ). Where the owner said different things on different dates, both lines are quoted, the newer one governs, and what the older one still requires is kept. No item is left for the owner to decide. Technical choices made inside an answer are marked as such and cite canon.

1. **DEC-1 What rrflowMX is (ARC-6).** ANSWERED: the in-memory engine, at full parity with SurrealMX. Owner, 2026-12-05: "we have rrflowMX in memory" ([OD-SF:12](docs/roadmap/storage-features-owner-direction-20261205.md)) and "rrflowMX is next and will ensure it has all of surrealMX" ([OD-SF:21](docs/roadmap/storage-features-owner-direction-20261205.md)). Older line, 11-25: "a memory and knowledge layer for AI agents" ([OD-ES:21](docs/roadmap/engine-structure-owner-direction-20261129.md)); the same 11-25 message named "rrflowDB Agent Memory" separately, so persistent agent memory is an rrflowDB capability that uses MX ([OD-ES:85](docs/roadmap/engine-structure-owner-direction-20261129.md#conflicts-only-the-owner-can-settle)). Follow-on: "all of surrealMX" includes its durability, so the MX durability rows in [capability-coverage.md:71](docs/reference/components/capability-coverage.md) get an owning gate instead of "unassigned", and the crate table's "volatile" wording is corrected.
2. **DEC-2 Parquet and Vortex in the product (ENG-13).** ANSWERED: both sit behind one rrflowCLD adapter, are managed from the UI, are benchmarked, and the winner is made native; the other stays a test reference. Owner, 2026-12-03: "We want paraquet to be managed by the UI where we have vortex and paraquet we can test with so they should be using the same adapter" ([OD-EI:120](docs/roadmap/engine-identity-owner-direction-20261130.md)). Owner, 2026-12-05: "rrflowCLD paraquet/vortex interchangeable so we can determine the best one to absorb and make native" ([OD-SF:12](docs/roadmap/storage-features-owner-direction-20261205.md)). Older lines: "paraquet was only suppose to be used to test and compare" (11-19, [OD-EB:16](docs/roadmap/engine-baselines-owner-direction-20261119.md)) and "paraquet, vorttex, fjall need to be plugnplay modules for testing" (11-20, [OD-RM:21](docs/roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md)); they still govern the losing format. This also closes [OD-SF:33](docs/roadmap/storage-features-owner-direction-20261205.md) item 2. Departure to fix: the product build writes Parquet by default ([POAM-090](docs/poam/rrflow-1.0-alpha/poam-090.md)).
3. **DEC-3 Second brain and DevUniverse names.** ANSWERED: both names are current. The owner used them as current on 11-17, 11-18 and 11-25 ([OD-ES:87](docs/roadmap/engine-structure-owner-direction-20261129.md#conflicts-only-the-owner-can-settle)). [ADR-0006](.ai/decisions/0006-scoped-policies-and-preferences.md), which calls them historical, is AI-written and is corrected ([POAM-095](docs/poam/rrflow-1.0-alpha/poam-095.md)).
4. **DEC-4 Linux-only pull-request lanes.** ANSWERED: lanes cover all four platforms. Owner, 11-18: "connectome and rrflow which need to support linux arm win macos" ([OD-ES:77](docs/roadmap/engine-structure-owner-direction-20261129.md)). The 11-14 approval of a light gate set its weight, not its platforms. Departure to fix: [CI operations](docs/operations/ci.md) runs Linux only; this lands in the approved CI-gates PR.
5. **DEC-5 rrflowCLD canonical or a copy (ENG-15).** ANSWERED: a cold tier of the one log, with data moving into it, not a second copy. Owner, 11-16: "guided with rrflowLSM for to rrflow cld that takes the cold seek times and we move memories to accomodate the reality of the human mind" ([OD-SD:39](docs/roadmap/storage-and-devassist-owner-direction-20261116.md)). Canon: "RRFlow has one authoritative runtime change log" ([SPEC.md:11](SPEC.md#canonical-authority)). The "columnar copy first" reading came from a session that read three proposals the owner echoed back on 11-14 as acceptance; the owner rejected one of those three on 11-25 ([OD-ES:87](docs/roadmap/engine-structure-owner-direction-20261129.md#conflicts-only-the-owner-can-settle) item 5). Departure to fix: the [kernel contract](docs/roadmap/kernel-contract.md) records CLD as a copy.
6. **DEC-6 One RRD per project, or one engine for many (ENG-27).** ANSWERED: one running engine per user serves many projects, each in its own namespace, with each project's data kept apart. Owner, 2026-12-03: "we should have a namespace system where we have different project able to work off the running engine" ([OD-EI:170](docs/roadmap/engine-identity-owner-direction-20261130.md)). Older lines: 2026-10-17, one project, one engram, one RRD; 2026-11-14, two projects means "two instances of rrflowDB running 2 pure instances of rrflowDB rrflowKV etc", with the noise of one silenced for the other ([OD-EI:182-188](docs/roadmap/engine-identity-owner-direction-20261130.md)). The owner's answers of 12-03 and 12-04 settle the form, and the owner said of them on 12-04 "it truly has been stated in various forms as detailed as this" ([OD-EI:292](docs/roadmap/engine-identity-owner-direction-20261130.md#the-owners-message-after-the-answers-2026-12-04-by-the-prompt-logs-clock)): "Global Catalog → Namespace → Project Keyspace" ([OD-EI:201](docs/roadmap/engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03)); "Serve multiple projects from the shared daemon, but give each Namespace::Project its own isolated storage directory and handle", with a dedicated process per project kept as a later option and cross-project access blocked by default ([OD-EI:317-321](docs/roadmap/engine-identity-owner-direction-20261130.md#the-owners-answers-to-the-three-open-questions-2026-12-04)). That keeps the isolation the 11-14 words ask for. The text of both answers was pasted, not typed, and is recorded as the owner's answer. Departures to fix: [README.md:24-25](README.md) and [README.md:258](README.md); [OD-EI:191](docs/roadmap/engine-identity-owner-direction-20261130.md) "asked, not decided" becomes answered; #563 marked namespaces rejected.
7. **DEC-7 Auth inside RRFlow, or upstream only (ENG-31, ENG-32).** ANSWERED: inside RRFlow. RRFlow has its own logins, passwords and accounts, with record users, JWT access, system access with RBAC, and bearer access. Owner, 2026-12-07 ([OD-AQ](docs/roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "record users, JWT access, and  system access, RBAC, bearer access," and "RRFLOW HAS FUCKING LOGIN AND PASSSOWRD/ACCOUNTS LIKE ANY OTHER AI ENGINE/PLATFORM WOULD I SPECIFICALLY SAID THIS AND GOT THE OPPOSITE DOCUMENTED". An earlier draft of this section said "upstream only"; the owner says that recorded the opposite of what they said, and it is withdrawn. The engine's existing JWT, API keys, roles and sessions are audited against the model, not deleted (ENG-31). Nomen as shippin.cloud's shared login (`README.md:191-199`) is a separate product identity and does not replace RRFlow's accounts.
8. **DEC-8 Who owns schema, and what "schema" means (ENG-23 to ENG-25).** ANSWERED: rrflowQL owns schema, and a schema is the user's minimum requirements and constraints, set globally and per project, with the project superseding. Owner, 2026-12-07, answering which crate owns schema: "rrflowQL" ([OD-AQ](docs/roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)). Owner, 11-16: "these schemas it's literally just global+project preferences when variant official overwrite we default to project supersede" ([OD-SD:39](docs/roadmap/storage-and-devassist-owner-direction-20261116.md)). Owner, 11-20: "our schemas are minimum parameteres, requirements the constraints that the user has defined the schemas are behavioral" ([OD-RM:21](docs/roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md)). Owner, 12-04: "test our dedicated contraints DB globally and then per project and how we will weave them together" ([OD-EI:300](docs/roadmap/engine-identity-owner-direction-20261130.md)). Database constraints are part of this: rrflowQL fills the role of "constraints/graphing" (DEC-10). Technical choice already made by the schema thread: schema travels as rrflowQL text in the log and on the wire, citing [SPEC.md:13](SPEC.md#canonical-authority).
9. **DEC-9 Isolation and durability defaults (ENG-7, ENG-8).** ANSWERED: properly ACID, concurrent writers, sequential as a configurable mode, and time-transaction conflicts resolved by a UI-configurable policy that defaults to latest-wins. Owner, 11-30: "This means concurrent writes, sequential configurable" ([OD-EI:13](docs/roadmap/engine-identity-owner-direction-20261130.md)). Owner, 12-02: "work as postgres optimized for AI and sql scripts while having it properly ACID" ([OD-EI:101](docs/roadmap/engine-identity-owner-direction-20261130.md)). The default for time-transaction conflicts, latest-wins with the policy configurable in the UI, comes from the owner's chat and is not yet quoted in a repository record; the next owner-direction record quotes it. Technical choice inside the answer: commits are durable before they are acknowledged, and the PostgreSQL profile offers every isolation level PostgreSQL does, SERIALIZABLE included. Departures to fix: one writer at a time ([OD-SD:59](docs/roadmap/storage-and-devassist-owner-direction-20261116.md)); [gate-h.md:155](docs/roadmap/rrflow-1.0/gate-h.md) H-08c rejects SERIALIZABLE, an AI-written limit ([OD-EI:108](docs/roadmap/engine-identity-owner-direction-20261130.md)).
10. **DEC-10 rrflowQL: SQL, its own language, or both (ENG-18).** ANSWERED: both, as two surfaces. rrflowQL is RRFlow's own language in SurrealQL's role; PostgreSQL SQL is the separate H-08 profile. Owner, 2026-12-07 ([OD-AQ](docs/roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "rrflowQL is the unified, multi-modal query and execution language for the rrflow engine (rrflowDB, rrflowKV, rrflowLSM, rrflowCLS, and rrflowMX), designed to deliver every capability of SurrealQL while compiling directly into native Rust execution paths over Apache Arrow DataFusion"; and "rrflowQL must implement a Fast-Path / Slow-Path Execution Split" (ENG-20, ENG-43). Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be" (quoted in [the nearest-neighbour journal](docs/evidence/change-journals/gate-f/nearest-in-rrflowql-20261205.md)). Owner, 12-02: "work as postgres optimized for AI and sql scripts" ([OD-EI:101](docs/roadmap/engine-identity-owner-direction-20261130.md)). [README.md:41](README.md) called rrflowQL "relational, SQL-like" and was corrected on 2026-12-07.

## 6. Todos

- **POA&M:** [ledger](docs/poam/rrflow-1.0-alpha.md). 100 entries: 64 Open, 22 Sequenced, 5 Verifying, 8 Closed (POAM-066 and POAM-097 closed on 12-07), 1 Withdrawn.
- **Roadmap:** [roadmap](docs/roadmap/rrflow-1.0.md). 56 of 79 gate items open.
- Each (b) above that has no POA&M entry is a missing todo.
