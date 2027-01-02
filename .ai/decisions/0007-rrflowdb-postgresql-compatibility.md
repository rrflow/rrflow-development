# ADR-0007: rrflowDB is PostgreSQL-compatible

**Status:** active accepted architecture decision; nothing of it is built. Tables, columns, rows and SQL are part of the baseline since 2027-01-01 and come first, as a library ([ADR-0016](0016-the-application-database-comes-first-as-a-library.md)); the connection of PostgreSQL clients follows them
**Coordinate:** `rrflow://rrflow-instance/data/decision/0007-rrflowdb-postgresql-compatibility`
**Owner:** that rrflowDB serves PostgreSQL clients, and how that surface relates to the one engine
**Decision date:** 2026-12-21

## Context

The owner, in order ([owner direction](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)):

- 2026-11-30: PostgreSQL is what RRFlow deconstructs, "while maintaining its fully capabilities".
- 2026-12-02: RRFlow should "work as postgres", optimized for AI and for SQL scripts, properly ACID.
- 2026-12-21: "we should have it clear that rrflowDB should have postgres compatibility", learning from Turso "to build the postgres compatible sqlite like".

The scope was already written as a contract, [the PostgreSQL core profile](../../docs/reference/protocol/postgresql.md), and ordered as [Gate H, H-08](../../docs/roadmap/rrflow-1.0/gate-h.md#h-08-postgresql-compatibility-packages). No decision record said it, so the requirement could only be found by reading a 900-line direction record.

## Decision

1. **rrflowDB serves PostgreSQL clients.** A program that speaks PostgreSQL's wire protocol connects to RRFlow and runs the SQL of the profile. The profile owns which protocol version, statements, types and clients; this record does not repeat them.
2. **It is one engine, not a second database.** SQL is a second language in front of the same planner, execution, transactions and stores that rrflowQL uses. There is no PostgreSQL server, code or dependency, and no translation to another product.
3. **What is not in the profile fails closed,** with PostgreSQL's own error for an unsupported feature. Nothing is accepted and ignored.
4. **It is embedded as well as served.** The same database opens in a process without a server, as a local file-backed store does. This is the "sqlite like" half of the owner's words.
5. **It is the surface for [serving a project](0008-project-context-store-and-application-database.md),** not the one AI clients use to build it.

## Consequences

- rrflowQL's planner and execution take a second front end; a statement of either language compiles to the same plan. That boundary does not exist yet.
- PostgreSQL's catalogue tables that clients read at connection are emulated from RRFlow's schema registry.
- Isolation is what rrflowTX gives. Where it differs from PostgreSQL's levels the profile says so.
- The proof is PostgreSQL's own behaviour on the listed features (framework section 4, package 11).

## What was learned from Turso

From [the research record](../docs/rrflowdb/research/turso-capability-inventory.md): Turso put a PostgreSQL front end, announced as "a foundation, not a finished product", over the compiler, virtual machine and storage of its SQLite-compatible engine, with the wire protocol, an emulated catalogue, and unsupported syntax refused. That is the shape of points 2 and 3. Its storage, file format and dependencies are not taken.

## Rejected alternatives

- **Embedding PostgreSQL or a SQLite-family engine.** The owner rules out other products' code and dependencies.
- **A translation layer that rewrites SQL into rrflowQL text.** Two parsers and one string interface lose types, parameters and errors; one plan under two front ends does not.
- **Full PostgreSQL compatibility as the first claim.** The profile is a listed subset with a test for each item.

## Links

- [The PostgreSQL core profile](../../docs/reference/protocol/postgresql.md); [Gate H, H-08](../../docs/roadmap/rrflow-1.0/gate-h.md#h-08-postgresql-compatibility-packages); [POAM-011](../../docs/poam/rrflow-1.0-alpha/poam-011.md)
- [rrflowDB](../../docs/reference/components/rrflowdb.md); [rrflowQL](../../docs/reference/components/rrflowql.md)
- [ADR-0001](0001-single-engine-authority.md); [ADR-0008](0008-project-context-store-and-application-database.md)
