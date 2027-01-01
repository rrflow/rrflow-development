# rrflowLSM

**Status:** active boundary entry
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowlsm`
**Owner:** what rrflowLSM is, in brief, and where its code and records are

**Hot disk persistence: the log-structured store every durable byte passes through first.** It is RRFlow's own storage engine. The rest of the engine is to reach it through one narrow named interface (owner, 2026-12-21: "a narrow interface in front"), so that it can be reorganized, or another store put behind that interface, without touching the rest.

## Warp points

| | Where |
|---|---|
| Code | [`rrflow/lsm/`](../../../rrflow/lsm/Cargo.toml): [`database.rs`](../../../rrflow/lsm/src/database.rs), [`wal.rs`](../../../rrflow/lsm/src/wal.rs), [`segment.rs`](../../../rrflow/lsm/src/segment.rs), [`manifest.rs`](../../../rrflow/lsm/src/manifest.rs) |
| Uses | `rrflow-core` only, for digests. It links no C code |
| Used by | rrflowTX and rrflowKV; [rrflowdb](../rrflowdb/README.md) through them |

## In this folder

- [boundary.md](boundary.md): the plumbing.
- [status.md](status.md): what is built and what is not.
- [research/](research/README.md): what was learned from other systems and papers.

Records written before this folder existed, which move here in a later stage: [the component page](../../../docs/reference/components/rrflowlsm.md), [its lineage](../../../docs/architecture/rrflowlsm-lineage.md), [parity with the reference store](../../../docs/reference/storage/rrflowlsm-fjall-parity.md). The owner asked on 2026-12-21 for those notes to become one decision record; that is not done.
