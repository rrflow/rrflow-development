# ADR-0008: A project has a store for building it and a database for serving it

**Status:** active accepted architecture decision; the separation is the owner's requirement, its mechanism is proposed here and not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0008-building-store-and-serving-database`
**Owner:** the two purposes RRFlow holds data for in one project, their names, and what may reach each
**Decision date:** 2026-12-21

## Context

The owner, 2026-12-21 ([owner direction](../roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)): "so we can have memories, notes, for that project and make it clear and obvious this is for building the project the postgres whatever is for serving the project".

Today a project has one store. It holds what indexing learns of the source, the sessions of AI clients, notes and claims, and anything a client writes through the API. Nothing says which of it exists to build the project and which is the project's own data, and a PostgreSQL client, once there is one, would see all of it.

## Decision

A project has two things, with two names:

| | The building store | The serving database |
|---|---|---|
| What it is for | building the project | being the project's database |
| What it holds | parsed source, sessions of AI clients, memories, notes, decisions, plans, what workers wrote | the tables and rows the project's own software reads and writes |
| Who reaches it | AI clients, workers, Connectome, the people building | the project's software, as a PostgreSQL client ([ADR-0007](0007-rrflowdb-postgresql-compatibility.md)) |
| Its languages | rrflowQL and the engine's operations | SQL of the PostgreSQL profile; rrflowQL for the people building |
| How it changes | many writers at once, each in a store of its own, folded ([ADR-0009](0009-workers-with-stores-of-their-own.md)) | transactions of the application, as a database gives them |

1. **Both belong to one project of one engine**, `namespace::project`. They are not two products or two installations.
2. **Access is granted to each separately.** A credential of the project's software reaches the serving database and nothing of the building store. A worker's credential reaches the building store.
3. **Each is backed up, restored and removed on its own.** Restoring the project's data does not rewind what was learned about its code, and the reverse.
4. **The building store may read the serving database** to reason about it, through an explicit grant. The serving database never depends on the building store.

## Proposed mechanism

Two stores under the project, each with its own storage root, opened by the one engine and addressed as parts of `namespace::project`. Two stores and not two scopes of one store, because points 2 and 3 are properties a store already has (its lock, its backup, its removal, its grants), and a fold of workers then applies to the building store alone.

This part is a proposal. What would change it: a need for one transaction that writes both.

## Consequences

- The store a project has today is its building store. A serving database is added; nothing is moved out of the existing store.
- Memories and notes are record kinds of the building store, with the retrieval facts the owner describes as refreshing "old neurons": when each was last used, and how often.
- Connectome shows the two apart.

## What was learned from Turso

From [the research record](../research/turso-capability-inventory.md): its guide for an agent's memory keeps `memories` and `tasks` tables in a local file of the agent's own, each memory carrying a retrieval count and a last-retrieved time, with unused ones pruned by age. Turso draws no line between that and an application's database; this record does.

## Rejected alternatives

- **One store for everything**, as today: no boundary for access, backup or removal.
- **The serving database as another product beside RRFlow:** a second authority, against [ADR-0001](0001-single-engine-authority.md).

## Links

- [ADR-0001](0001-single-engine-authority.md); [ADR-0007](0007-rrflowdb-postgresql-compatibility.md); [ADR-0009](0009-workers-with-stores-of-their-own.md)
- [POAM-098](../poam/rrflow-1.0-alpha/poam-098.md): projects, namespaces and stores
