# rrflowLSM: the plumbing

**Status:** active boundary contract
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowlsm/boundary`
**Owner:** what rrflowLSM owns, what it may use, and what crosses its edge

Code: [`rrflow/lsm/`](../../../rrflow/lsm/Cargo.toml). Brief: [README.md](README.md).

## Owns

The write-ahead log, the memtable, immutable segments, manifests, compaction, recovery.

## Does not own

Keys' meaning, transactions' time, anything about records, relations or vectors. It stores bytes under keys and gives them back.

## May use

Nothing but `rrflow-core`, for SHA-256 digests ([the framework](../../../docs/architecture/code-structure-and-conventions.md), section 1.2: "none").

## What comes in and goes out

| In | Out |
|---|---|
| One atomic batch of puts and deletes | one checksummed frame in the log; durable when the call returns, at the durability asked for |
| A read of a key, several keys, or a range, at a snapshot | the bytes as of that snapshot |
| A request to flush, compact or reclaim | segments and manifests rewritten; statistics |
| A store opened after a crash | the contiguous valid prefix of the log; an incomplete tail reported for explicit repair |

## Limits

- One physical write batch is at most 16 MiB ([POAM-065](../../../docs/poam/rrflow-1.0-alpha/poam-065.md)). One value is at most 8 MiB.
- Flush and compaction hold the write lock today ([POAM-087](../../../docs/poam/rrflow-1.0-alpha/poam-087.md)).
- One writer at a time.
