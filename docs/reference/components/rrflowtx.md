# rrflowTX

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowtx`
**Owner:** what rrflowTX is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

The transaction contract: what it means to read one snapshot, stage writes, and publish them all or not at all.

- **Crate:** `rrflow/tx`, package `rrflow-tx`.
- **The crate's own words:** "rrflowTX: transaction time. A transaction reads one captured snapshot, stages puts and deletes locally, and publishes them as one step or not at all. Isolation is snapshot isolation, and a commit is refused when another transaction changed one of its keys after the snapshot: the first committer wins. Both rules are fixed today; the owner's "default rulings we can override" (2026-11-28) are not built." (`src/lib.rs`)
- **The owner, 2026-11-25:** "rrflowTX is TT transaction time".
- **The owner, 2026-11-28:** "TX should be our time transaction so in as fast as fast as fast as possible stressing fast we are doing hudnreds thousands of questios right, while then having it default rulings we can over".
- **The owner's table, 2026-11-26:** "Distributed/local MVCC timestamps, ReadStamp, two-phase commit, conflict resolution", depending on rrflowLSM and rrflowMX.
- **The owner, 2026-11-30:** "We are taking postgres, and deconstructing it while maintaining its fully capabilities. This means concurrent writes, sequential configurable".

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | timestamps, read stamps, commit, conflicts | the contract a store's transaction meets, a staged write set, and the transaction over rrflowMX |
| May use | rrflowLSM, rrflowMX | `rrflow-lsm` and `rrflow-mx` |
| Used by | rrflowKV, rrflowCX, rrflowQL, rrflowDB | `rrflow-db` and `rrflow-ql` |

Three things the table gives rrflowTX are elsewhere or absent:

- **Read stamps** are a type in `rrflow-core` and are issued by `rrflow-db`.
- **Transaction time** is not assigned here. The client supplies a claim's transaction time ([POAM-096](../../poam/rrflow-1.0-alpha/poam-096.md)).
- **Two-phase commit and distributed timestamps** do not exist.

## Public surface

| Purpose | Names |
|---|---|
| The contract | `StorageTransaction`: `snapshot_sequence`, `get`, `scan`, `scan_reverse`, `contains_key`, `size_of`, `put`, `delete`, `take`, `commit`, `rollback`, `measure_only` |
| How durable a commit is | `Durability`: `Authoritative` or `Buffered` |
| What a commit or rollback returns | `TransactionCommit`, `TransactionRollback` |
| Staging writes | `TransactionWriteSet` |
| Over rrflowMX | `MxTransaction` |
| Errors | `Error`: `Conflict`, `SequenceOverflow`, `EmptyRange`, `ZeroLimit`, `MeasuringCommit`, `MeasuringAfterWrite`, `Format` |

The contract is implemented four times outside the crate: over rrflowKV, over the Fjall reference module, over a backup's captured snapshot, and by one test double.

## How a write and a read pass through it

1. A transaction begins by capturing the store's current sequence as its snapshot.
2. A read looks at the transaction's own staged writes first, then at the store as of the snapshot. A scan merges the two.
3. A write is staged in an ordered map, the last write to a key winning, and its size is measured as it is staged so that a batch over the physical limit is refused before commit.
4. A commit with no writes returns a read-only receipt. Otherwise the write set becomes one batch and the store publishes it.
5. The store refuses the publish if any key the transaction writes was changed after its snapshot. Only written keys are checked.
6. Each write receives its own sequence.

**Isolation:** snapshot isolation. A range read inside a transaction sees no new rows. **Write skew is not prevented:** the shared conformance corpus commits both of two transactions that each read what the other writes.

**One commit at a time.** The crate holds no lock; each store does. rrflowMX holds one mutex across the check and the publish. rrflowKV takes its exclusive lock for the whole commit. The engine also admits one writer at a time.

## Settings

None. There is no `config.rs`, though the framework says the crate's `config.rs` holds the defaults the owner wants to override. The isolation level and the conflict rule are fixed in code. Key, value and batch limits come from rrflowLSM: 1 MiB, 8 MiB and 16 MiB.

## What it is compared with

PostgreSQL, as the bar: "concurrent writes, configurable isolation" in the owner's words of 2026-11-30.

| PostgreSQL offers | rrflowTX today |
|---|---|
| Many writers committing at once | one commit at a time in each store |
| READ COMMITTED and REPEATABLE READ to choose from | one fixed level, snapshot isolation |
| SERIALIZABLE, which prevents write skew | not offered; write skew is allowed. The [PostgreSQL profile](../protocol/postgresql.md) and Gate H, H-08c, plan to reject SERIALIZABLE requests |
| Savepoints, a failed-transaction state, lock waits | none |

No measurement against PostgreSQL exists.

## How it is proven

- **`src/mx/tests.rs`**, six tests: a transaction reads its own writes; a reader keeps its snapshot while another commits; the second writer of a key is refused and publishes nothing; one sequence a write; rollback discards; a measuring transaction cannot commit.
- **`src/write_set/tests.rs`**, five tests: last write wins; replacing a value resizes the batch; an empty range and a zero limit are refused.
- **Across stores:** `rrflow/db/tests/storage_profile_conformance.rs` runs one corpus on rrflowMX and rrflowKV and requires the same answers, including the same refusal when two writers take one key.
- **CI:** the engine lane on every candidate that touches the crate, and the storage suite of the full matrix.
- It has no `tests/` folder.

## Not built

| Gap | Owner |
|---|---|
| The transaction time assigned at commit, by rrflowTX | [POAM-096](../../poam/rrflow-1.0-alpha/poam-096.md); Gate C |
| A `config.rs` with the owner's overridable defaults | framework, section 4 |
| More than one commit at a time; group commit | [owner direction, 2026-11-30](../../roadmap/engine-identity-owner-direction-20261130.md) |
| An isolation level to choose; write skew prevented | Gate H, H-08c; whether SERIALIZABLE is implemented or rejected is asked of the owner |
| Read stamps inside rrflowTX | framework, section 4 |
| Savepoints, two-phase commit | Gate H, H-08c; not assigned |
| A refused commit leaves its transaction open ([POAM-073](../../poam/rrflow-1.0-alpha/poam-073.md)) | Gate H |

## Read for this page

Read: every file of `rrflow/tx`; `rrflow/mx/src/store.rs`; the first 150 lines of the conformance test; the commit path of `rrflow/db/src/rrflow_kv/transaction.rs`; the PostgreSQL profile's transaction rows and Gate H, H-08c.

Not read: the engine's transaction admission beyond its head. Nothing was built or run.
