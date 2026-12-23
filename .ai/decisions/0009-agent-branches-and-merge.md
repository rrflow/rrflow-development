# ADR-0009: Agents write in branches, and a branch is merged

**Status:** active accepted architecture decision; built for a stopped project from the command line under its earlier words, the rest open
**Coordinate:** `rrflow://rrflow-instance/data/decision/0009-agent-branches-and-merge`
**Owner:** how several writers work on one project without waiting for each other, and how their work becomes one history
**Decision date:** 2026-12-21

## Context

The owner ([owner direction](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)):

- 2026-12-20: "workers have their own local rrflow so they can write and then properly collapse together".
- 2026-12-21: "the goal right is never restricting AI and the parallel sessions"; "our agents have their own a-sync store/worker while we work out the concurrent writes"; parallel agents, each a specialist of its taxonomy, that "properly collapse to a clean series of changes".

One store admits one writer at a time. Several AI sessions on one project queue behind each other.

## Names

The owner adopted the research's terms on 2026-12-21 ("Adopt all of it"): a **branch** is what was called a worker's store, a **merge** (a branch merge) is what was called a fold, and an **agent** is what was called a worker. The command (`rrflow worker`), the code (`fold`, `worker_store`) and the records written before that day still use the earlier words until a package renames them; this record keeps them below where it names what is built.

A merge here is a **data merge**: it brings the branch's commits, not only its schema. A conflicting merge is **refused whole** and names the conflicting commit.

## Decision

1. **A worker has a store of its own:** a whole copy of the project's building store ([ADR-0008](0008-project-context-store-and-application-database.md)) that records the commit it started from. It is served by a process of its own, so a worker waits for nobody.
2. **A fold brings a worker's commits into the project,** after everything the project wrote meanwhile, in the order the worker wrote them.
3. **The rule is the one a single late writer already meets:** a commit is admitted when nothing it writes was written since its read. For a fold the read is the commit the worker started from. Two workers that wrote different things both fold; two that wrote the same record, relation or claim do not.
4. **A conflict is refused whole and named,** with the worker's commit that met it. Nothing is merged silently, and no writer's work is overwritten by the last to arrive.
5. **A fold is planned, then applied by its digest,** like every change to an installed project, and can be finished after an interruption without taking a commit twice.
6. **A worker's store does not learn the project's files** or keep backups; the project's own store does.

## Built and not built

Built on 2026-12-21 ([fold](../../docs/evidence/change-journals/gate-h/fold-worker-store-20261221.md), [worker stores](../../docs/evidence/change-journals/gate-h/worker-stores-20261221.md)): points 1 to 6 for a stopped project, as `rrflow worker create | serve | stop | list | fold | remove`; run on a clone of this repository with the project and two workers written at once.

Not built: folding into a running project; a worker catching up with the project; resolving a conflict instead of refusing it; assigning a worker a subject; a fold as a reviewed series of changes; any of it in Connectome or as an engine operation.

## Consequences

- A worker's store is as large as the project's until stores share what they have in common.
- The single writer slot remains inside each store. Point 3 is also the rule that would let several writers into one store: checked at commit, the loser told and free to retry.

## What was learned from Turso

From [the research record](../docs/rrflowdb/research/turso-capability-inventory.md):

- **Taken as a direction:** a store that costs only storage when idle, and a copy that shares what it has in common with its origin until they diverge; optimistic writers in one store, checked by row at commit.
- **Not taken:** "last push wins" as the default when two writers meet. Point 4 is the opposite.
- **Where RRFlow already does more:** Turso's branches cannot be merged back, and its agent filesystem shows a difference to apply by hand.

## Rejected alternatives

- **Every writer in the one store, queued:** what the owner calls restricting parallel sessions.
- **Last writer wins:** loses work without saying so.

## Links

- [rrflowDB](../../docs/reference/components/rrflowdb.md); [the installed lifecycle](../../docs/reference/deployment/installed-lifecycle.md#workers-with-stores-of-their-own)
- [ADR-0001](0001-single-engine-authority.md); [ADR-0008](0008-project-context-store-and-application-database.md)
