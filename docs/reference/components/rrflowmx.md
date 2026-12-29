# rrflowMX

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowmx`
**Owner:** what rrflowMX is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

In-memory working state: one versioned map held in process memory. Nothing in it survives the process.

- **Crate:** `rrflow/mx`, package `rrflow-mx`.
- **The crate's own words:** "One versioned byte map held in process memory. A reader names the sequence it reads at and sees the newest value at or below it. A writer publishes a set of puts and deletes against the sequence it read at, and is refused when another writer changed one of its keys after that sequence." (`src/lib.rs`)
- **What it is meant to be is not settled.** The owner's statements differ, and the code follows the table until the owner rules:

| Date | The owner's words |
|---|---|
| 2026-11-25 | "MX was never folded into KV a memory and knowledge layer for AI agents that runs on the same underlying engine as the rrflowDB database platform" |
| 2026-11-26, the table | "In-memory working state, volatile buffers, vector/BM25 memory indexes." |
| 2026-11-30 | "having LSM and CLD and our vectorDB MX QL etc", which reads either as rrflowMX being the vector database or as a list |

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | in-memory working state | one mutex over a sequence and an ordered map of every version of every key |
| May use | none | nothing, not even `rrflow-core` |
| Used by | rrflowTX, rrflowKV, rrflowQL, rrflowDB | `rrflow-tx` and `rrflow-db` in the product; seven other crates in their tests only |

It is the crate the framework tells every new crate to copy for its layout.

## Public surface

Five names.

| Name | What it is |
|---|---|
| `RrflowMxStore` | the store: `new`, `sequence`, `get(key, snapshot)`, `scan(start, end, snapshot)`, `publish(snapshot, writes)` |
| `Write` | a key and a value, or a key and nothing for a delete |
| `Published` | the first and last sequence a publish was given |
| `Error` | `Conflict`, naming the reader's sequence and the newer one, or `SequenceOverflow` |
| `Result` | the crate's result type |

## How a write and a read pass through it

1. The state is one mutex over a global sequence and an ordered map from each key to its versions (`store.rs`).
2. A read takes the lock, finds the key's versions and returns a copy of the newest one at or below the reader's sequence. A delete reads as absent.
3. A scan walks the ordered map over a half-open range and applies the same rule to each key.
4. A publish takes the lock and looks at the newest sequence of each key it writes. If any is newer than the sequence the writer read at, the whole publish is refused.
5. Otherwise it gives each write one sequence, in order, appends a version to each key and advances the store's sequence.
6. Transactions are not here. `rrflow/tx` buffers a write set over this store and calls `publish` at commit.

Versions are never removed, and every reader and writer shares the one lock. The framework says of it: "Correct as the reference side of the conformance tests; not a hot-path design."

## Settings

None. There is no `config.rs`, no option and no constant.

## What it is compared with

Nothing outside. rrflowMX is itself the reference the other stores are compared with: the same transcript must read identically from rrflowMX, from rrflowKV and from the Fjall module ([the baseline's test](../storage/rrflowkv-benchmark-harness.md#fjall-comparison-baseline)).

## How it is proven

- **In the crate:** `src/store/tests.rs`, seven tests: an empty publish, sequence order, visibility at a snapshot, a delete, an ordered scan that excludes its end, a whole publish refused on conflict, and no conflict across different keys.
- **Through its users:** the transaction over it (`rrflow/tx/src/mx/tests.rs`, six tests) and the conformance tests in `rrflow/db/tests/` that run one corpus on rrflowMX and rrflowKV.
- **CI:** the engine lane on every candidate that touches the crate, and the storage suite of the full matrix.
- It has no `tests/` folder, no benchmark and no example.

## Not built

| Gap | Owner |
|---|---|
| What rrflowMX is: the three statements above | the owner; framework, section 5, decision 5 |
| "vector/BM25 memory indexes" from the owner's table: no search code is in the crate | not assigned until the decision above |
| Anything for a hot path: version removal, more than one lock, a memory bound | not assigned |
| rrflowMX is missing from the engine's list of platform terms ([POAM-095](../../poam/rrflow-1.0-alpha/poam-095.md)) | Gate H |

## Read for this page

Read: all four source files in full, the Cargo and architecture files, the head and tests of `rrflow/tx/src/mx.rs`, and the rrflowMX parts of `rrflow/db/src/engine.rs`.

Not read: the bodies of the POA&M records that name rrflowMX as one side of a conformance obligation.
