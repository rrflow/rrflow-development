# rrflowDS

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowds`
**Owner:** what rrflowDS is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

Renamed on 2026-12-20: the owner named the cluster and clustered storage rrflowDS and gave the name rrflowCX to the knowledge paths ([owner direction](../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built)). Statements quoted below from before that date say CX and mean this component.

The cluster: how more than one node holds the same data and agrees on it.

- **Crate:** `rrflow/ds`, package `rrflow-ds`.
- **The crate's own words:** "Protocol-first cluster contracts for RRD. It freezes the placement, consistency, snapshot-vector, routing, transfer, and transaction-scope contracts and supplies a deterministic failure simulator. […] production Multi-AZ capability remains denied until independent-host hardware fault and automatic workload-identity evidence pass the invariants." (`src/lib.rs`)
- **The owner, 2026-11-25:** "CX is connections distrubuted services so we can scale have it on our cloud hosted solution that we offer free and paid tiers for eventually".
- **The owner's table, 2026-11-26:** "Distributed cluster transport, consensus, node routing, shard replication, and wire serialization", depending on rrflowKV and rrflowTX.

**A clustered server is not available.** The [cluster contract](../distributed/cluster-contract.md) says so in its status: "`clustered_server` is unavailable and the current implementation does not conform".

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | cluster transport, consensus, replication | the contracts, a failure simulator, and, behind features, a consensus adapter, a transport and a node runner |
| May use | rrflowKV, rrflowTX | `rrflow-core`, and optionally `rrflow-db` and `rrflow-lsm`. Both are recorded as pending removal. It uses neither rrflowTX nor a rrflowKV crate |
| Used by | rrflowQL, rrflowDB | `rrd-engine`, for placement and routing types and for artifact transfer |

## Public surface

| Purpose | Names | Feature |
|---|---|---|
| Contracts | `ClusterId`, `NodeId`, `ShardId`, `PlacementPolicy`, `ShardPlacement`, `ReadConsistency`, `WriteConsistency`, `SnapshotVector`, `TransactionScope`, `RouteEvidence`, `ReshardPlan` | always |
| Simulation | `SimCluster`, `SimFault`, `SimEvidence` | always |
| Who holds what | `DistributedAuthorityCatalogue`, `plan_distributed_authority` | always |
| Moving artifacts between nodes | `prepare_artifact_transfer`, `transfer_artifacts`, `ArtifactTransferReceiver` | `object-transfer` |
| Consensus | `RrdRaftStore`, `RrdRaftLogStore`, `RrdRaftStateMachine`, `RrdRaftCommand` | `openraft-adapter` |
| Transport and a node | `RrdTransportGate`, `build_rrd_tls_configs`, `RrdTlsReloader`, `RrdNodeConfig` | `openraft-transport` |

## What is built

| Part | State |
|---|---|
| Contracts: placement by epoch across zones, snapshot vectors, routes, reshard cutover. A write across shards is denied | built |
| Simulator: one term, quorum for each shard; faults are partition, delay, duplicate, reorder, crash, clock skew and disk loss. Its own words: "Election and reconfiguration are intentionally out of scope" | built |
| Authority: deterministic hash sharding and placement, kept as one record | built |
| Consensus adapter: the OpenRaft library, with Raft history kept apart and canonical state applied as one log frame in rrflowLSM | built, behind a feature |
| Transport: mutual TLS 1.3, one request a connection, identity bound to the certificate | built, behind a feature |
| Node runner: one process for each node, driven by lines of JSON; its own words are "current cluster characterization, not a canonical lifecycle" | built, behind a feature |
| A clustered server a user can run | not built |

## Settings

| Setting | Default |
|---|---|
| Heartbeat; election timeout | 250 ms; 1,000 to 2,000 ms |
| Transport frame; requests in flight; timeouts | 16 MiB; 256; 30 s, 30 s and 5 s |
| Admission | 256 at once, 64 for one identity, 4,096 a second |
| Artifact transfer | 64 sessions, 64 GiB reserved, 1 MiB chunks |
| Three-zone policy | 3 voters, one a zone |

There is no crate-level `config.rs`; the transport's values are in `transport/config.rs`.

## What it is compared with

Nothing measured. The owner's words of 2026-11-25 compare it by name only ("think of this as surrealDS"), and the kernel contract's cloud tier is described as comparable to other hosted databases.

## How it is proven

- **Always:** eleven contract tests; four simulation tests; a model check of quorum across single disk losses and partitions; three authority tests.
- **`object-transfer`:** nine artifact-transfer tests.
- **`openraft-adapter`:** the library's own storage conformance suite, election and failover, snapshots, membership.
- **`openraft-transport`:** mutual TLS and identity confusion; a cluster of separate processes.
- **CI:** a candidate that touches the crate runs the default-feature tests only. The consensus, transport and process tests run only in the full matrix, on dispatch.

## Not built

| Gap | Owner |
|---|---|
| A clustered server; distributed authority ([POAM-023](../../poam/rrflow-1.0-alpha/poam-023.md)); "a distributed availability gate is not yet scheduled" | not scheduled |
| The failover test sometimes elects no leader in time ([POAM-086](../../poam/rrflow-1.0-alpha/poam-086.md)) | Gate C |
| Election and reconfiguration in the simulator | not assigned |
| The dependencies on `rrflow-db` and `rrflow-lsm` removed, and rrflowKV and rrflowTX used in their place | framework, section 4, package 6 |
| A hosted offering with free and paid tiers | kernel contract, K15 |

## Read for this page

Read: `lib.rs`, the manifest, the identity and timing contract, part of the simulator, the head of every source file, the constants, test names, and lines 308 to 377 of the cluster contract.

Not read: every module body except the two named, and all test bodies. Nothing was built or run.
