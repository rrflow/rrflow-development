# rrflowLSM: research

**Status:** active index
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowlsm/research`
**Owner:** the research records about rrflowLSM

Names follow [the repository's rule for research](../../../../docs/research/README.md): `<subject>-capability-inventory.md`, `<subject>-architecture-research.md`, `<subject>-comparison.md`.

| Record | What it answers |
|---|---|
| [commit-path-architecture-research.md](commit-path-architecture-research.md) | how many agents write at once without waiting for each other's work. Ranked first: one log and one order; prepare outside, take the turn only to check and append, share a flush |
| [storage-engine-at-machine-level-architecture-research.md](storage-engine-at-machine-level-architecture-research.md) | what the store still needs in input and output, memory layout, filters, compaction and concurrency. Ranked first: finish the recorded list on one shared tree and one log |
| [source-structure-architecture-research.md](source-structure-architecture-research.md) | which folders the source of rrflowLSM and rrflowDB gets, and where the narrow interface sits. Ranked first: move the files once with no change in behaviour; cut the interface with the commit path |

The earlier study of the whole store is [with the platform's research](../../../../docs/research/rrflowkv-rust-storage-engine-architecture-research.md).
