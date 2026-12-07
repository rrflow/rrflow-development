# Answered decisions

**Status:** active rules index
**Coordinate:** `rrflow://rrflow-instance/data/reference-index/rules-decisions`
**Owner:** lists every decision answered from the owner's own words; each entry owns its own text; linked from the [rules index](../README.md)

Each decision was first put to the owner as a question on 2026-12-07. The owner answered: "what decisions could I possibly need to make" ([owner direction of 2026-12-07](../../../roadmap/access-and-query-owner-direction-20261207.md)). Each entry below therefore answers from the owner's recorded words and quotes the line it rests on. None is left open.

| Entry | Subject | Answer | Provenance |
|---|---|---|---|
| [DEC-1](dec-01.md) | What rrflowMX is | rrflowMX is the in-memory engine, at full parity with SurrealMX, durability included. | owner-quoted |
| [DEC-2](dec-02.md) | Parquet and Vortex in the product | Parquet and Vortex sit behind one rrflowCLD adapter, are managed from the UI and benchmarked; the winner is made native and the other stays a test reference. | owner-quoted |
| [DEC-3](dec-03.md) | Second brain and DevUniverse names | Second brain and DevUniverse are both current names. | owner-quoted |
| [DEC-4](dec-04.md) | Linux-only pull-request lanes | Pull-request lanes cover Linux, ARM, Windows and macOS. | owner-quoted |
| [DEC-5](dec-05.md) | rrflowCLD canonical or a copy | rrflowCLD is a cold tier of the one log, with data moving into it, not a second copy. | owner-quoted |
| [DEC-6](dec-06.md) | One RRD per project, or one engine for many | One running RRD serves many projects: Global Catalog, then Namespace, then Project Keyspace, each project with its own isolated storage and handle, and access across projects blocked by default. | owner-quoted |
| [DEC-7](dec-07.md) | Auth inside RRFlow, or upstream only | RRFlow has its own logins, passwords and accounts, with record users, JWT access, system access with RBAC, and bearer access. | owner-quoted |
| [DEC-8](dec-08.md) | Who owns schema, and what "schema" means | rrflowQL owns schema. A schema is the user's minimum requirements and constraints, set globally and per project, with the project superseding. | owner-quoted |
| [DEC-9](dec-09.md) | Isolation and durability defaults | Properly ACID: concurrent writers, sequential as a configurable mode, time-transaction conflicts settled by a UI-configurable policy that defaults to latest-wins, and every PostgreSQL isolation level in the PostgreSQL profile. | owner-quoted |
| [DEC-10](dec-10.md) | rrflowQL: SQL, its own language, or both | rrflowQL is RRFlow's own multi-model language in SurrealQL's role, compiled to native Rust over Arrow DataFusion with a fast path and a slow path; PostgreSQL SQL is the separate H-08 profile. | owner-quoted |
