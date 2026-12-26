# rrflowDB

**Status:** active boundary entry; the owner confirmed on 2026-12-23 that rrflowDB is the database as a whole
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb`
**Owner:** what rrflowDB is, in brief, and where its code and records are

**The database as a whole, as a caller sees it.** It owns what needs more than one store to be right: which stores a project has, a commit across kinds of data, backup and restore, branches and their merge. It does not own bytes, keys, time or the query language; those are the boundaries beneath it.

## Warp points

| | Where |
|---|---|
| Code | [`rrflow/db/`](../../../rrflow/db/Cargo.toml): [`coordinator.rs`](../../../rrflow/db/src/coordinator.rs), [`fold.rs`](../../../rrflow/db/src/fold.rs) (branch merge), [`archive/`](../../../rrflow/db/src/archive.rs), [`backup/`](../../../rrflow/db/src/backup.rs) |
| Tests | [`rrflow/db/tests/`](../../../rrflow/db/tests/fold.rs) |
| Beneath it | [rrflowlsm](../rrflowlsm/README.md); rrflowKV, rrflowTX, rrflowMX, rrflowCLD and rrflowQL, not yet written here |
| Above it | the daemon, `rrd/engine` |

## In this folder

- [boundary.md](boundary.md): the plumbing.
- [status.md](status.md): what is built and what is not.
- [decisions.md](decisions.md): the decisions that bind it.
- [research/](research/README.md): what was learned from other systems.
- [plans/](plans/memories-tables-vectors-pure-rust.md): the plan for memories, tables and their vectors, in pure Rust (proposed, 2026-12-26).

The longer page written before this folder existed is [docs/reference/components/rrflowdb.md](../../../docs/reference/components/rrflowdb.md); it moves here in a later stage.
