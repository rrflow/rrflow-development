# rrflowLSM: what is built

**Status:** active status; each line names how it was shown
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowlsm/status`
**Owner:** what of rrflowLSM is built, what is not, and the evidence for each

Code: [`rrflow/lsm/`](../../../rrflow/lsm/Cargo.toml). Brief: [README.md](README.md). The plumbing: [boundary.md](boundary.md).

## Built

| What | Shown by |
|---|---|
| The log, the memtable, segments, manifests, compaction, recovery, snapshots, checkpoints | the crate's own tests and `rrflow/kv/tests/durability.rs`, `rrflow_kv_open.rs` |
| It is the store under everything that runs | a clone of this repository, 1,595 files and about 129,000 commits in a 357 MB store, indexed, written by three processes, backed up and restored on 2026-12-21 |
| It links no C code | `cargo tree -p rrflow-lsm`, 2026-12-21 |

## Not built

| What | Why it matters |
|---|---|
| **The narrow interface in front of it** | the owner's "adapter" of 2026-12-21; today rrflowKV and rrflowTX use its types directly, and rrflowDS reaches it through a feature that is pending removal |
| The folder shape the framework asks for | 28 entries at the top of `src/`; settings in `database/options.rs`, not `config.rs`; five modules use `#[path]` |
| One decision record from its scattered notes | the owner asked on 2026-12-21 |
| Flush and compaction off the write lock; several writers | [POAM-087](../../../docs/poam/rrflow-1.0-alpha/poam-087.md) |
| Settings that can be changed after install | [POAM-077](../../../docs/poam/rrflow-1.0-alpha/poam-077.md) |
