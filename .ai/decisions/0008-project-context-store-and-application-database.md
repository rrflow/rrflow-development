# ADR-0008: A project has a context store and an application database

**Status:** active accepted architecture decision; accepted by the owner on 2026-12-21 after research; not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0008-project-context-store-and-application-database`
**Owner:** the three things RRFlow holds for a project, their names, what may reach each, and the wall between them
**Decision date:** 2026-12-21

## Context

The owner, 2026-12-21 ([owner direction](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)): "so we can have memories, notes, for that project and make it clear and obvious this is for building the project the postgres whatever is for serving the project". Asked whether that meant one store or two, the owner asked for research first and for their terms to be corrected. [The research](../docs/rrflowdb/research/project-data-separation-architecture-research.md) was written the same day, and the owner's answer to its recommendation was "Adopt all of it".

Today a project has one store that holds everything, and no PostgreSQL surface.

## Decision

A project of one engine has three things. The names are the ones a database engineer would expect; the earlier words are in the last column and are no longer used.

| Name | What it is | Who reaches it | Earlier word |
|---|---|---|---|
| **System catalog** | the engine's own record of the project: its identity, its formats, the stores it has | the engine; nobody writes it directly | not named |
| **Project context store** | what is used to build the project: parsed source, sessions of AI clients, memories, notes, decisions, plans, and the branches of agents | AI clients, agents, Connectome, the people building | building store |
| **Application database** | the project's own tables and rows | the project's software, as a PostgreSQL client ([ADR-0007](0007-rrflowdb-postgresql-compatibility.md)) | serving database |

1. **Two stores and a catalog,** not one store with two areas. The context store and the application database have separate storage, and the catalog sits behind a boundary no caller writes across.
2. **The application database runs without the context store.** It opens and serves when the context store is absent or damaged.
3. **The context store is not reachable as tables through the PostgreSQL surface.** It is reached by its own operations.
4. **Access, backup, restore and removal are each store's own.** A restore of one can tell that the other is at a different point.
5. **No transaction spans the two.** Where an agent changes the application database and the record of it must be trusted, the order is: the intent committed to the context store, the change applied, the receipt committed. An intent with no receipt is found and retried or reported.
6. **Branches are of the context store** ([ADR-0009](0009-agent-branches-and-merge.md)). Branching the application database is a later capability of its own.

## Consequences

- The store a project has today becomes its context store. The application database is added as a new store; nothing is split out of the existing one.
- A memory is one fact to a record, replaced by a new record that names the one it supersedes. When and how often a memory was used is kept in a log of its own, so that reading a memory is never a write that a merge could refuse.
- The cost is stated: no single transaction and no single restore point across the two.

## What rests on what

From [the research](../docs/rrflowdb/research/project-data-separation-architecture-research.md): "system catalog" and the separation itself are well supported by how PostgreSQL, SQL Server, CockroachDB and FoundationDB keep engine state, and by what Supabase, Neon and TiKV changed later at a cost. "Project context store" and "application database" are judgement: no product read uses either phrase. Points 5 and the memory consequences are judgement drawn from the merge rule. The research rests on one reading of each source.

## Rejected alternatives

- **One store with two areas:** one transaction and one restore point, and a wall only as strong as privileges; every dated change the research found hardened such a wall later.
- **"Building store" and "serving database":** no source uses them; "serving" reads as a read-optimised layer.
- **"Development store" and "memory store":** the first already means a non-production copy of application data; the second names one part of what the store holds.

## Links

- [ADR-0001](0001-single-engine-authority.md); [ADR-0007](0007-rrflowdb-postgresql-compatibility.md); [ADR-0009](0009-agent-branches-and-merge.md)
- [The research](../docs/rrflowdb/research/project-data-separation-architecture-research.md); [POAM-098](../../docs/poam/rrflow-1.0-alpha/poam-098.md)
