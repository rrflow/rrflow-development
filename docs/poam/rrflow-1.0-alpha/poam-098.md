# POAM-098 — one engine serves one project; no namespace or project store exists

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-098`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Read on 2026-12-03 at `main` `9fecfafd0`. The owner's direction of that day is one running engine that serves several projects, as a global catalogue, namespaces that group projects, and a store for each project ([owner direction record](../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03)). On `main`:

- **One daemon, one project.** The daemon opens one installed project when it starts (`rrd/server/src/process.rs`, `RrdEngine::open_installed`) and holds one `RrdEngine` (`rrd/server/src/http/server.rs`). A second project needs a second daemon.
- **The scope is not at the front of a key.** A key is its family, then the scope as text, then the kind and the id (`rrflow/db/src/keyspaces/runtime.rs`, `runtime_identity_key`). One project's keys are therefore not one range of the store. The key codec already has two slots in front of the family, a tenant and a scope (`KeyAddress` in `rrflow/db/src/key_codec.rs`); product code always leaves them empty, and decoding refuses a key that fills one (`rrflow/db/src/keyspaces/space.rs`).
- **The runtime log has no scope.** Its key is the family and a cursor (`runtime_change_key`), so a store has one log and one cursor.
- **The scope is one value.** The engine writes and expects `instance:<id>` (`rrd/engine/src/engine/query.rs`).
- **rrflowLSM cannot hold or drop a project apart from its neighbours.** It is one tree with one sequence, one write-ahead log and one memtable: no keyspace and no column family ([parity record](../../reference/storage/rrflowlsm-fjall-parity.md), rows 1, 3, 4 and 5). `Database::drop_range` removes the segments that lie wholly inside a key range and leaves the memtable alone, so keys of the range can remain (`rrflow/lsm/src/database/drop.rs`); nothing deletes by prefix.
- **No operation creates, lists or drops a namespace or a project,** and no session names the one it works in. `Namespace` and `Database` are resource kinds that no storage key holds (`rrd/contract/src/identity.rs`).
- **No global catalogue.** Nothing is shared by every project and read-only to them.

## Impact

- Two projects cost two processes, two caches and two ports, and nothing can be asked across them except through a project link (H-10, not built).
- Nothing the owner can open shows projects side by side in one engine.
- Until RRFlow's own figure is measured, the only evidence on a shared process is against it: the [multi-project probe of 2026-11-13](../../evidence/surreal-projects-20261113/README.md), on another product, measured one project's p95 rising from 1.7 ms to 6.8 ms under another project's writes.

## Remediation

Rewritten on 2026-12-04 for the owner's answers of that day ([record](../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-answers-to-the-three-open-questions-2026-12-04)). In dependency order, each its own package, the engine before any client:

1. **A decision engine for grants and blocks** in `rrflow/security`: blocked unless granted; six scopes (deny, allow once, per project with a direction, one command, a command pattern in one project, global); every grant and block reversible; a refused call returned as a typed interrupt that names who asked, what for and what would allow it.
2. **A typed scope of namespace and project** replaces the text `instance:<id>`.
3. **A storage directory and handle for each project** under one daemon, and **one router** that every read, write and graph hop passes through: in-process now, a process of its own later behind the same trait.
4. **Operations** to create, list and drop a namespace and a project, to grant, block and revoke, and to answer an interrupt; every session names the project it works in.
5. **The global catalogue** (the constraints database), read by every project and written only by an operator; tested alone, for one project, and joined.
6. **Links between two projects**, each hop decided by step 1.
7. **A measurement** of one project's latency while another writes, in one process against a process each.

The install, the instance registry, backup and restore, cold history and the vector indexes each bind to one project today and each is carried with the package that reaches it. Physical keyspaces in rrflowLSM are no longer needed for this: a project is a directory.

## Owning gates

C-02 and C-03 own the snapshot and the commit; D-01 owns installation identity; H-04 owns the public operations; H-11 owns organisation inside a project.

Roadmap owners: [Gate C](../../roadmap/rrflow-1.0/gate-c.md), [Gate D](../../roadmap/rrflow-1.0/gate-d.md) and [Gate H](../../roadmap/rrflow-1.0/gate-h.md).

## Closure evidence

**Progress, 2026-12-04, built for the remedy as it stood before the owner's answers of that day** ([journal](../../evidence/change-journals/gate-c/project-address-in-store-20261204.md)): `AddressedEngine` (`rrflow/db/src/address.rs`) is the storage port seen from one namespace and project. It fills the codec's two front slots on every key that passes through a transaction, so two projects in one store each have their own log, cursor, digest chain and claim sequence, proven through the runtime repository in memory and on disk across a reopen. Nothing above `rrflow-db` uses it. Under the rewritten remedy a project is a directory, so the address names a key's project and no longer separates projects on disk.

**Progress, 2026-12-04, step 1** ([journal](../../evidence/change-journals/gate-h/boundary-decisions-20261204.md)): the decision engine for grants and blocks is `rrflow/security/src/boundary.rs`: blocked unless granted, five reaches plus block, reversible, with the typed interrupt. It is pure and nothing calls it; storing a profile and the operations belong to step 4.

**Progress, 2026-12-04, step 3 in part** ([journal](../../evidence/change-journals/gate-h/project-router-20261204.md)): one router (`rrd/engine/src/project_router.rs`) holds every served project with a storage directory of its own, refuses two that would share one, keeps a process of its own as a backend it holds and does not yet reach, and asks the wall before a crossing. The server serves several projects on one listener and picks the project a request names in the `x-rrd-project` header, proven with two engines in two directories. Still open in step 3: the `rrd-server` executable starts with one project; the typed scope (step 2) is not started.

**Progress, 2026-12-04, step 3 completed for the daemon** ([journal](../../evidence/change-journals/gate-h/daemon-serves-projects-20261204.md)): `rrd-server` takes `--project NAMESPACE::PROJECT=PATH` more than once, opens each from its own directory, publishes a serving record for each and ends on a stop request to any. A process test starts the real executable with two installed projects on one port and reads each one's capabilities under its name. Still open: `rrflow serve` for several projects, adding a project to a running process, and the typed scope (step 2).

**Progress, 2026-12-10, step 3 for the command Connectome starts** ([journal](../../evidence/change-journals/gate-h/serve-many-projects-20261210.md)): `rrflow serve` takes several named projects in one process, the Rust client names the project its requests are for (`RrdClient::for_project`, `ServedProjectName` and the header's name in `rrd-contract`), and `rrflow ready --served-as` proves one. A lifecycle test runs two installed projects in one real `rrflow serve`. Connectome does not use it yet. The same day ([journal](../../evidence/change-journals/gate-h/serving-record-served-as-20261210.md)) each serving record gained the name its project is served under, which `rrflow ready` and `rrflow instances` read. A serving process then gained attachment ([journal](../../evidence/change-journals/gate-h/attach-project-20261210.md)): a proposal anyone may write, an approval by digest that is the operator's, and the process serving the approved project beside the ones it had.

**Progress, 2026-12-15, step 3 from start to stop** ([journal](../../evidence/change-journals/gate-h/stop-one-project-20261215.md)): a stop request stops the one project it names and the process goes on with the others, so a project can join and leave a running engine. Connectome's use of it, one engine for the projects grouped by namespace, is a change in its own repository and lands after this. Still open: steps 2, 4, 5, 6 and 7. A namespace is still only the first part of a served name: no operation creates, lists or drops one.

**Progress, 2026-12-16, step 4 in part** ([journal](../../evidence/change-journals/gate-h/namespace-record-20261216.md)): a namespace is a record the engine keeps for the local operator. `rrflow namespace` creates, lists and drops one and places a project in it or releases it; a project is served under a name only in a namespace that exists. Still open in step 4: granting to a namespace, blocking and revoking, answering an interrupt, and dropping a project's data (done on 2026-12-17). Steps 2, 5, 6 and 7 are open.

**Progress, 2026-12-17, step 4, deleting a project** ([journal](../../evidence/change-journals/gate-h/project-deletion-20261217.md)): `rrflow delete` ends a stopped project's data for good, while its neighbours in the same engine are served, and takes it out of its namespace and the registry. A project that was stopped alone is now let go wholly: the process kept its folders open until it ended. A deleted project's backups are kept as files, but no command restores one into a new installation: it is filed under the old identity, and publication requires the active project's installed record. Still open in step 4: restoring a kept backup, granting to a namespace, blocking and revoking, and answering an interrupt.

Not closed. Closure needs: two projects in one running engine, each read and written through its own session; a test that one project's session cannot read, write or list the other's data on any read surface; a project dropped without a rewrite of its neighbour's files; the same results on rrflowMX and on disk after close and reopen; and item 6's measurement.
