# POAM-098 — one engine serves one project; no namespace or project store exists

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-098`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Read on 2026-12-03 at `main` `9fecfafd0`. The owner's direction of that day is one running engine that serves several projects, as a global catalogue, namespaces that group projects, and a store for each project ([owner direction record](../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03)). On `main`:

- **One daemon, one project.** The daemon opens one installed project when it starts (`rrd/server/src/process.rs`, `RrdEngine::open_installed`) and holds one `RrdEngine` (`rrd/server/src/http/server.rs`). A second project needs a second daemon.
- **The scope is not at the front of a key.** A key is its family, then the scope as text, then the kind and the id (`rrflow/db/src/keyspaces/runtime.rs`, `runtime_identity_key`). One project's keys are therefore not one range of the store.
- **The runtime log has no scope.** Its key is the family and a cursor (`runtime_change_key`), so a store has one log and one cursor.
- **The scope is one value.** The engine writes and expects `instance:<id>` (`rrd/engine/src/engine/query.rs`).
- **rrflowLSM cannot hold or drop a project apart from its neighbours.** It has no keyspace, no column family and no range delete (searched `rrflow/lsm/src`).
- **No operation creates, lists or drops a namespace or a project,** and no session names the one it works in. `Namespace` and `Database` are resource kinds that no storage key holds (`rrd/contract/src/identity.rs`).
- **No global catalogue.** Nothing is shared by every project and read-only to them.

## Impact

- Two projects cost two processes, two caches and two ports, and nothing can be asked across them except through a project link (H-10, not built).
- Nothing the owner can open shows projects side by side in one engine.
- Until RRFlow's own figure is measured, the only evidence on a shared process is against it: the [multi-project probe of 2026-11-13](../../evidence/surreal-projects-20261113/README.md), on another product, measured one project's p95 rising from 1.7 ms to 6.8 ms under another project's writes.

## Remediation

In dependency order, each its own package, the engine before any client:

1. rrflowLSM holds named keyspaces that compact apart and can be dropped whole.
2. A typed scope of namespace and project replaces the text `instance:<id>`, with a reserved value for the global catalogue, and leads every key of rrflowDB; each project has its own log and cursor.
3. The daemon opens a store that holds several projects; an operation creates, lists and drops a namespace and a project; every session names the one it works in.
4. The global catalogue, read by every project and written only by an operator.
5. Links between two projects, kept at the namespace level, behind a stated capability.
6. A measurement of one project's latency while another writes, in one process, against a process each.

The install, the instance registry, backup and restore, cold history and the vector indexes each bind to one project today and each is carried with the package that reaches it.

## Owning gates

C-02 and C-03 own the snapshot and the commit; D-01 owns installation identity; H-04 owns the public operations; H-11 owns organisation inside a project.

Roadmap owners: [Gate C](../../roadmap/rrflow-1.0/gate-c.md), [Gate D](../../roadmap/rrflow-1.0/gate-d.md) and [Gate H](../../roadmap/rrflow-1.0/gate-h.md).

## Closure evidence

None yet. Closure needs: two projects in one running engine, each read and written through its own session; a test that one project's session cannot read, write or list the other's data on any read surface; a project dropped without a rewrite of its neighbour's files; the same results on rrflowMX and on disk after close and reopen; and item 6's measurement.
