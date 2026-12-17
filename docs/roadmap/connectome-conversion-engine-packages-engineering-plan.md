# What the engine still owes Connectome's conversion: engineering plan

**Status:** active proposed engineering plan; changes no gate or POA&M status
**Coordinate:** `rrflow://rrflow-instance/data/work-package/connectome-conversion-engine-packages`
**Owner:** the [owner direction of 2026-11-30](engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-11-the-conversion-is-planned-by-taxonomy) and the [owner direction of 2026-12-07](access-and-query-owner-direction-20261207.md) for accounts, access and rrflowQL. The [development framework](../architecture/code-structure-and-conventions.md) owns where a file goes. The [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority
**Verified against:** engine `main` at `0e4a9b52a` and Connectome `main` at `d6a94d58`, 2026-12-11. Section 8 says what was read and what was not. Nothing was built or measured for this plan

## 1. What the owner asked for

On 2026-12-11 the owner was told that 85 of the 348 capabilities Connectome inherited cannot be made native because the engine has no operation or language support for them. The owner's words:

> that is a massive problem that needs to be taken serious that truly planned out that results in well organized code, files and folders properly and clearly self-describing names that properly nest properly under existing boundaries properly grouped by taxonomy

This record is that plan. It groups every blocked capability by the subject it belongs to, names the existing boundary each group is built in, names the files, and orders the packages.

## 2. The count

From Connectome's [conversion ledger](../../connectome/docs/inherited-capability-parity.md) on its `main` at `d6a94d58`:

| Status | Count |
|---|---|
| native | 182 |
| partial | 58 |
| engine has it, no native screen | 6 |
| engine cannot do it | 73 |
| missing on both sides | 6 |
| not applicable | 23 |

The count was 85 when the owner wrote. Connectome pull request 163 (the native Functions view over the engine's function operations of 2026-12-10) merged on 2026-12-11 and moved 12 rows. This plan covers the 73. The 58 partial rows are not grouped here; section 10 says why.

## 3. The eight groups

Every one of the 73 rows is in exactly one group. A group is one subject and has one owning boundary.

| # | Group | Rows | What a user cannot do today |
|---|---|---|---|
| 1 | Accounts and access | 22 | See or change who may sign in and what they may do; sign in with a name and password; set permissions on a table, a field or a function |
| 2 | rrflowQL language | 10 | Write `HAVING`, a subquery, a `LEFT JOIN`, a computed column, a function call or a comment in a query; keep a named parameter in the database |
| 3 | GraphQL | 10 | Run a GraphQL query against RRFlow |
| 4 | Schema | 9 | Give a field a date, duration, float, identifier or bytes type; a default, a computed value or a read-only flag; mark a table as refusing writes; hold a line or a polygon |
| 5 | Projects and scratch projects | 6 | Delete a project's data; open a throwaway project with nothing to set up, and reset it |
| 6 | Embedded runner | 6 | Put a small query runner on another website |
| 7 | Indexes and bulk data | 5 | Remove an index; empty a table; load a file of data or a sample dataset |
| 8 | Functions, remaining | 5 | Describe a function; bind a function to a write as a trigger |

Rows by ledger area, so the sum can be checked: accounts and access takes 16 of authentication, 2 of the designer, 1 of functions, 1 of the documentation, 1 of the connection layer and 1 of configuration. rrflowQL takes 1 of the query studio, 7 parameter rows, 1 function row (calling a function from a query) and 1 of the documentation. GraphQL takes 8 of its own, 1 of the connection layer and 1 of configuration. Schema takes 4 of the designer, 2 of the value model, 1 of import and 2 of configuration; one of those two is the ledger's row for the inherited schema type model, which closes when groups 1, 4 and 8 do. Projects takes 2 of the sandbox, 2 of the connection layer, 1 of configuration and 1 of the value model. The embedded runner takes 5 of the embed and 1 of the query studio. Indexes and bulk data takes 2 of the designer, 2 of import and 1 of the connection layer. Functions takes 1 of functions, 1 of the sidebar, 1 of the documentation, 1 of the designer (events) and 1 of the connection layer.

## 4. The shape of every package

The owner's rule of 2026-12-10 decides where a missing feature is written: in Connectome when it is interface only, in the engine first when it must drive RRFlow. Every row here is the second kind. Each package is therefore two pull requests, the engine's first.

**The engine pull request** adds one capability through every layer, each in the place the framework gives it:

| Layer | Place | Rule |
|---|---|---|
| State and rules | the component that owns the subject, `rrflow/<component>/src/<subject>.rs` | a new subject is a noun; it is a file, or a file and a folder of its parts |
| Public types | `rrd/contract/src/<subject>.rs` | one subject, one file; parts under `<subject>/` |
| Operation | `rrd/contract/src/catalogue/<area>.rs` | one row in the catalogue; routes, OpenAPI, the Rust client and the SDKs are generated from it |
| Composition | `rrd/engine/src/engine/<subject>.rs` | binds authorization, budget and receipt; holds no rules of its own |
| Reference | `docs/reference/components/<component>.md` | corrected in the same pull request |

Its test starts a real RRD, calls the operation over HTTP with a session, and reads the result back through a second operation. A test that calls the engine's Rust method directly does not prove the capability is public.

**The Connectome pull request** follows the engine pin: a command in `src-tauri/src/rrd/client/<subject>.rs`, a feature folder `src/features/<feature>/` with `components/`, `services/` and `index.ts`, one route file, a smoke test against a served engine, a capture, and the ledger rows changed to native in the same pull request.

Operation names follow the catalogue's existing pattern, subject then verb: `function-catalogue-read`, `query-index-ensure`. A change that an operator must approve is a preview and an apply, as `project-configuration-preview` and `project-configuration-apply` are.

## 5. Where each group is built

"Existing" files were found on `main`. "New" files are this plan's proposal and are confirmed in the package's change brief before they are created.

### 5.1 Accounts and access (22 rows)

The owner, 2026-12-07: "record users, JWT access, and system access, RBAC, bearer access" and "RRFLOW HAS … LOGIN AND PASSSOWRD/ACCOUNTS LIKE ANY OTHER AI ENGINE/PLATFORM".

| Layer | Existing | New |
|---|---|---|
| `rrflow/security/src` | `model.rs` (principal, role, grant, data policy, issuer, binding), `repository.rs`, `authorization.rs`, `validation.rs`, `audit.rs` | `account.rs` (an account and its password verifier), `sign_in.rs` (password and outside-token sign-in), `permission.rs` (what one session may do) |
| `rrd/contract/src` | `identity.rs`, `session.rs`, `audit.rs` | `access.rs` with `access/account.rs`, `access/role.rs`, `access/grant.rs`, `access/sign_in_method.rs`, `access/permission.rs` |
| `rrd/contract/src/catalogue` | none for this subject | `access.rs` |
| `rrd/engine/src/engine` | `security.rs` (`replace_security_authority` and `issue_principal_jwt`, neither public), `token_key.rs` | `security/account.rs`, `security/role.rs`, `security/sign_in.rs`, `security/permission.rs` |
| Connectome | none | `src/features/access/`, `src-tauri/src/rrd/client/access.rs` |

| Package | Operations | Rows |
|---|---|---|
| A1 Read access | `access-read`: principals without credential digests, roles, bindings, issuers, policy revision | 4 |
| A2 Change access | `access-preview`, `access-apply`: add, change, disable and remove a principal, a role, an issuer and a binding; refuses removing the caller or the last administrator; `account-credential-rotate`. Adds a description and a session lifetime to a principal | 7 |
| A3 Accounts with a password | `account-sign-in`: a name and a password return a session. The password never enters the webview or a configuration file | 3 |
| A4 Permissions on tables, fields and functions | the data policy of A2 edited per table, per field and per function, with a preview of what a named principal can read | 3 |
| A5 What this session may do | `session-permissions-read` | 1 |
| A6 Tokens from another issuer | asymmetric signatures and a key-set address on an issuer | 1 |
| A7 Record users | `account-register`: a person signs up as a record with table and field permissions | 3 |

Built roles of owner, editor and viewer at instance, namespace and project level are part of A2; the 2026-12-07 record lists them as missing.

### 5.2 rrflowQL language (10 rows)

The owner, 2026-12-07: rrflowQL is "designed to deliver every capability of SurrealQL". That answers the ledger's open question on parameters: a named parameter is kept by the engine, not in Connectome's configuration.

| Layer | Existing | New |
|---|---|---|
| `rrflow/ql/src/syntax` | `parser.rs`, `parse.rs`, `projection.rs`, `ast.rs`, `schema/` (schema statements) | `expression.rs` (arithmetic, function calls, computed columns) |
| `rrflow/ql/src/plan`, `execute` | `planner.rs`, `binding.rs`, `rows.rs`, `run.rs` | parts named for the clause they add |
| Connectome | `src/features/query/` | parameters shown under `src/features/schema/` |

| Package | Adds | Rows |
|---|---|---|
| Q1 Literals | a bare whole number matches an integer field, and may be negative ([POAM-102](../poam/rrflow-1.0-alpha/poam-102.md)). Done 2026-12-12 | part of 1 |
| Q2 Expressions | a computed column, a function call, a comment inside a query; calling a stored function. Done 2026-12-12 with Q3 ([journal](../evidence/change-journals/gate-f/rrflowql-expressions-and-clauses-20261212.md)) | part of 1, and 1 |
| Q3 Clauses | `HAVING`, `LEFT JOIN`, a subquery. Done 2026-12-12; what is left is [POAM-104](../poam/rrflow-1.0-alpha/poam-104.md) | closes the query-studio row |
| Q4 Stored parameters | a parameter defined by a schema statement, read through `FROM schema:parameter`, usable in any query; list, map and decimal parameter values. Engine done 2026-12-13 ([journal](../evidence/change-journals/gate-f/rrflowql-stored-parameters-20261213.md)) | 8 |

### 5.3 GraphQL (10 rows)

| Layer | Existing | New |
|---|---|---|
| `rrflow/ql/src/graphql` | `lowering.rs`, `schema.rs`, `variables.rs` | none expected |
| `rrd/contract/src` | none public | `graphql.rs` |
| Catalogue | the file that holds `query-execute` | `graphql-execute`, `graphql-schema-read` |
| Connectome | none | a GraphQL tab inside `src/features/query/` |

One package, G1. The inherited view was switched off by default in every build, so nothing a user had is lost while this waits.

### 5.4 Schema (9 rows)

The owner, 2026-12-07, on which crate owns schema: "rrflowQL". The persisted registry uses core types in `rrflow/core/src/schema/`. The public `DataSchema` in `rrd/contract/src/data.rs` carries revision, migration and rrflowQL text. RRD parses and renders that text through rrflowQL. The stored-data checks still run in `rrflow/kv/src/access/semantic_commit/schema_check.rs`. rrflowQL sits above rrflowKV, so the types cannot move up while that check stays below. Package S0 settles this before any type is added, because the framework forbids `rrflow-core` from growing.

| Package | Adds | Rows |
|---|---|---|
| S0 Schema has one owner | the schema model in `rrflow/ql/src/schema.rs` and `schema/`, beside the statements in `syntax/schema/`; the commit check moved to where it can use it; the public contract carries the canonical rrflowQL text | 0; unblocks the rest |
| S1 Value types | date and time, duration, float, identifier, bytes; an element type on a list; a link to a table | 4 |
| S2 Property rules | a default, a computed value, read-only. Checks (`ASSERT`) were built on 2026-12-08 and 2026-12-09 | 2 |
| S3 Table write policy | a table that refuses writes | 1 |
| S4 Geometry | line, polygon and their collections beside the point | 1 |

The ninth row is the ledger's row for the inherited schema type model.

### 5.5 Projects and scratch projects (6 rows)

This is the same boundary as one engine serving many projects ([POAM-098](../poam/rrflow-1.0-alpha/poam-098.md)) and the owner's direction control between projects (2026-12-08). Those are not ledger rows and are not counted here, but they are built in the same files.

| Layer | Existing | New |
|---|---|---|
| `rrd/engine/src` | `project_router.rs`, `engine/serving.rs`, `engine/installation/` | parts of `project_router/` named `catalogue.rs` and `scratch.rs` |
| Catalogue | `lifecycle.rs` | `project-list`, `project-create`, `project-delete` |
| Connectome | `src/features/control-plane/` | `src/features/projects/` |

| Package | Adds | Rows |
|---|---|---|
| P1 Project catalogue | list, create and delete a project; delete asks for the name typed in full | 1 |
| P2 Scratch project | a project created as temporary in a folder the engine owns, removed when it is closed; reset is close and create | 5, on the desktop build |

A scratch project in a browser tab needs group 6.

### 5.6 Embedded runner (6 rows)

A page on another website can reach RRFlow only through a hosted engine with a public, read-only query operation, or through an engine built to run in a browser. Neither exists. The hosted engine is kernel package K15 of the [kernel contract](kernel-contract.md). This group waits for K15 and has no package of its own until then.

### 5.7 Indexes and bulk data (5 rows)

| Package | Place | Adds | Rows |
|---|---|---|---|
| I1 Remove an index | `rrflow/ql/src/index/` | `query-index-drop` | 1 |
| I2 Empty a table | `rrd/contract/src/transaction.rs`, the commit path | a bounded mutation that ends every record of one kind, in pages; the result is an end of validity, not erasure | 1 |
| I3 Load a file | `rrd/engine/src/engine/query_export.rs` and a new `data_import.rs` | `data-import` reads the file `query-export` writes; Connectome ships a sample dataset in that format | 3 |

### 5.8 Functions, remaining (5 rows)

| Package | Place | Adds | Rows |
|---|---|---|---|
| F1 Description | `rrd/contract/src/function/definition.rs` | an optional description on a function | 1 |
| F2 Bindings as triggers | `rrd/contract/src/function/binding.rs` | a function bound to a kind of write, edited in the designer | 1 |

The sidebar, documentation and connection-layer rows close when F1, F2, Q2 and A4 have landed.

## 6. Connectome's features

The framework's list of Connectome features (section 1.5) does not name the folders that exist today (`control-plane`, `explorer`, `functions`, `documentation`, `runtime`) or the ones this plan needs. The framework is extended first, in its own pull request, package 0, to name: `access`, `schema`, `functions`, `query`, `projects`. Parameters, indexes, the designer and import nest under `schema`; GraphQL nests under `query`. No folder is created before that pull request merges.

## 7. Order

| # | Package | Rows it unblocks | Why here |
|---|---|---|---|
| 0 | Framework names Connectome's features | 0 | a folder needs a place first |
| 1 | A1, A2 | 11 | the largest group; the owner's loudest words of 2026-12-07 |
| 2 | A3 | 3 | a person can sign in |
| 3 | Q1, Q2, Q3 | 2 | the language users type every day |
| 4 | P1, P2 | 6 | shares files with the many-projects work already under way |
| 5 | F1, F2 | 5 | small; closes the function view. Three of the five also wait for Q2 and A4 |
| 6 | S0, then S1, S2, S3, S4 | 9 | S0 moves a commit-time check and is the riskiest package here |
| 7 | Q4 | 8 | uses the schema statements S0 settles |
| 8 | A4, A5 | 4 | needs A2 and S0 |
| 9 | I1, I2, I3 | 5 | |
| 10 | G1 | 10 | nothing is lost while it waits |
| 11 | A6, A7 | 4 | |
| 12 | Embedded runner | 6 | after K15 |

The total is 73. The order is by what the owner has asked for most plainly, then by rows unblocked, with a package placed after what it depends on.

## 8. What was read, and what was not

Read in full: the 85 blocked rows of the ledger as they stood at Connectome `c9bd1d7e`, and their names again at `d6a94d58`; sections 1 to 5 of the [development framework](../architecture/code-structure-and-conventions.md); the [workspace map](../architecture/workspace-map.md); the owner's words in the [2026-12-07 record](access-and-query-owner-direction-20261207.md); `rrflow/core/src/schema/types.rs` lines 1 to 80 and 160 to 200; `rrd/contract/src/catalogue/function.rs` lines 1 to 40.

Read as outlines only (file names, public type names and function signatures): `rrflow/security/src`, `rrd/engine/src/engine/security.rs`, `rrflow/ql/src/syntax`, `graphql`, `execute` and `plan`, `rrd/contract/src/function` and `catalogue`, and the list of every operation id in the catalogue.

Not read: the bodies of any of those files; `rrd/server`; `rrd/client`; the Connectome diff of pull request 163 beyond its removed lines, its colours and its ledger.

So these are not known and are settled in the named package's change brief:

- Whether the function catalogue's replace operation already carries bindings (F2).
- How the rule that `rrflow-core` cannot grow is measured, and so whether S1 could land before S0.
- Where `GROUP BY` is planned and executed, and so where `HAVING` goes (Q3).
- Whether an index can be dropped while a query reads it (I1).

## 9. Changes since the plan was written

**2026-12-11, package A1 done.** `access-read` is public (engine pull request 603) and Connectome's System > Access shows it (Connectome pull request 164). Four of the 22 accounts-and-access rows are native. Package 0 is done (engine pull request 602).

**2026-12-11, two groups added.** The owner: "whatever of that 71 you deleted without having represented inside RRFLOW/Connectome". Connectome pull request 161 removed 71 unused declarations; about 21 were leftovers of features not yet replaced. Traced feature by feature (Connectome pull request 165), one feature had no ledger row, the monitor view, and one had rows this plan did not cover, the models. Both are groups now:

| # | Group | Rows | Built in | Packages |
|---|---|---|---|---|
| 9 | Measurements and logs | 2 blocked, 1 partial | `rrflow/observability`; `rrd/contract/src/diagnostic/`; the catalogue file that holds `diagnostics-read`; Connectome `src/features/diagnostics/` | M1: a bounded read of the engine's own measurements over a time window (processor, memory, connections, requests). M2: a bounded, paged read of the engine's process log by severity and time |
| 10 | Models | 3 missing on both sides | `rrflow/inference` (`registry`, `model`); `rrd/contract/src/inference.rs`; Connectome under `functions` | N1: the embedding model catalogue read through a public operation, and a model's detail. Bringing a model of one's own is not planned until the owner asks for it |

The ledger then had 351 rows. Blocked on the engine: 71, of which this plan's first eight groups hold 69 and group 9 holds 2. Group 9 goes after package 9 in the order of section 7, and group 10 after it.

**2026-12-17, package P1, the engine's part.** A stopped project's data is deleted by a plan, its digest and its whole name ([journal](../evidence/change-journals/gate-h/project-deletion-20261217.md)). It is the operator's command `rrflow delete`, beside `rrflow namespace`, and not an operation over the network as section 5.5 proposed: the owner settled on 2026-12-10 that the operator's filesystem is the authority for adding and removing projects, and a project that is running cannot be deleted through its own session. Listing and creating were done on 2026-12-16. Connectome's part follows the engine pin.

**2026-12-17, packages P2, F1 and F2.** P2, scratch projects, needed nothing more of the engine than P1: Connectome owns the folder and the engine deletes the project. F1's engine part is done ([journal](../evidence/change-journals/gate-h/function-description-20261217.md)). F2's bindings are already carried by `function-catalogue-replace`, each with the kind it is narrowed to. What was missing is that a removed name could not be used again; `function-lineage-read` closes that ([journal](../evidence/change-journals/gate-h/function-lineage-20261217.md)).

## 10. What this plan does not cover

- **The 58 partial rows.** Each names a missing part. Some are interface only and some need the engine; they have not been sorted. That is the next pass over the ledger.
- **The 6 rows the engine can already do** with no native screen, and **the 6 missing on both sides**. The first are Connectome work now.
- **The ledger's own limit.** It says 85 inherited files were read by no area when it was made, so 348 is a floor.
- **No POA&M entry** was found for accounts by a search of the [POA&M index](../poam/rrflow-1.0-alpha.md) for "account" and "password". Package A1 adds it.
