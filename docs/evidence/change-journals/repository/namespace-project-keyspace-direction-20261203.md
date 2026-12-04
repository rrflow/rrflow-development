# One engine for several projects: the owner's answers recorded

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/namespace-project-keyspace-direction-20261203`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03); [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md)

**Starting revision:** `main` at `9fecfafd0`.

## Why

The [previous package](owner-direction-namespaces-20261203.md) recorded three owner statements on projects and engines that disagreed, and asked. The owner answered the same day with two texts: one engine for several projects, as a global catalogue, namespaces and a store for each project; and what connectomeML is. Documentation comes before code, so this package records the answers and marks every record they replace. It changes no code.

## What was read

- `rrflow/db/src/keyspaces/runtime.rs`, lines 1 to 60: the order of a key's parts and the runtime log's key.
- `rrd/contract/src/identity.rs`, the `ResourceKind` list.
- `rrd/server/src/process.rs` and `rrd/server/src/http/server.rs`, by search for `RrdEngine`.
- `rrd/engine/src/engine/query.rs`, by search for `instance:`.
- `rrflow/lsm/src/database/drop.rs`, lines 1 to 60, and the [parity record](../../../reference/storage/rrflowlsm-fjall-parity.md)'s rows 1 to 5 and 40 to 44. A first search of `rrflow/lsm/src` for "range delete" found nothing and this package first said rrflowLSM had none; a delegated read of the crate found `drop_range`, and the three records were corrected before merge.
- Two delegated reads, each returning a file and line for every claim: the scope type and every place it is built, the key layout of every family, the runtime log and cursor, how the engine is opened and how a request is authenticated; and the whole of `rrflow/lsm/src` with its users.
- The [kernel contract](../../../roadmap/kernel-contract.md), S6; [instance topology](../../../architecture/instance-topology.md), lines 1 to 140; the [engram organisation contract](../../../reference/data/engram-organisation.md), lines 1 to 40; Gate H's rows.

Not read: `rrflow/inference`; what reads the commit's outbox; the Connectome submodule; the rest of instance topology; the body of the multi-project probe beyond the figures the kernel contract quotes. The direction record marks the affected rows "not checked".

## Changed paths

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: both answers whole; what the first settles; where it goes beyond `main`; eight details that disagree with the owner's own words or the records, none chosen; the second answer's requirements against `main`; two questions; the eleventh entry under the changed records.
- `docs/poam/rrflow-1.0-alpha/poam-098.md` and the ledger: new, open.
- `docs/architecture/instance-topology.md`, `docs/reference/data/engram-organisation.md`, `docs/roadmap/kernel-contract.md` (S6), `docs/reference/components/one-engine.md`: each says its one-project rule is replaced and not yet rebuilt. None is rewritten to describe an engine that does not exist.
- this record and its index.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

- Nothing was built, run or measured. The answer's "zero impact on neighboring projects" has no RRFlow measurement; the one figure on record, for another product, is against it.
- The answers read as another assistant's output that the owner gave as the answer. They are recorded as the answer given.
- Instance topology still describes one project for each engine below its notice.

## Roadmap and POA&M

POAM-098 opened. No roadmap status change.
