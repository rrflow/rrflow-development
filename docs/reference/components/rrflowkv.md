# rrflowKV

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/rrflowkv`
**Owner:** what rrflowKV is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

The key-value store: ordered byte keys with versions, under transactions.

- **Crate:** `rrflow/kv`, package `rrflow-kv` (moved from `rrflow/db` on 2026-12-08). The LSM-backed store is `rrflow/kv/src/hot/`, with its key grammar beside it. The crate still holds the semantic commit, the repositories and snapshots, which belong to rrflowDB once it returns as the coordinator.
- **The module's own words:** "Persistent rrflowKV implementation of the physical `StorageEngine` port. Semantic repositories encode logical keyspaces as stable byte prefixes and publish through this store's snapshot transaction." (`rrflow/kv/src/hot.rs`)
- **The owner, 2026-11-25:** "rrflowKV is suppose to be properly pulled into this repo and truly be its own A low-level, versioned, embedded, ACID-compliant, key-value database for Rust."
- **The owner's table, 2026-11-26:** "Unified key-value abstraction routing reads/writes across memory, hot LSM, and cold columnar tiers", depending on rrflowTX, rrflowLSM, rrflowCLD and rrflowMX.

## What it owns and may use

| | Framework, 1.2 | In the code |
|---|---|---|
| Owns | key-value routing across memory, hot and cold | the durable store over rrflowLSM, and the key grammar. It routes nothing: it is the hot tier only |
| May use | rrflowTX, rrflowLSM, rrflowCLD, rrflowMX | `rrflow-lsm` and `rrflow-tx`. It does not use rrflowCLD. rrflowMX is a separate store chosen in its place, not a tier beneath it |
| Used by | rrflowDS, rrflowQL, rrflowDB | rrflowQL, rrflowDS, vector search, the engram and security crates, and `rrd-engine` |

It is its own crate, but the store still shares the crate with `access`, `control` and the repositories, which depend on it and it on them.

## Public surface

All of it is exported from `rrflow-kv`.

| Purpose | Names |
|---|---|
| The store | `RrflowKvStore`: `create_new`, `open_existing`, `open`, and each with options |
| Maintenance | `flush`, `try_maintenance_step`, `compact`, `garbage_collect` |
| One store seen from one project | `StoreAddress` (a namespace and a project; written as two names and checked when read back), `AddressedEngine` (`rrflow/kv/src/address.rs`) |
| Evidence of what opening cost | `RrflowKvOpenEvidence`, `RrflowKvReconciliationEvidence` |
| Inspection and repair, offline | `RrflowKvInspector`, `RrflowKvTailRepair`, `StorageInspectionCursor` |
| For the cluster adapter, on the raw database | `create_rrflow_kv_database`, `prepare_rrflow_kv_commit`, `rrflow_kv_commit_outcome` |
| Snapshot artifacts | `rrflow_kv_snapshot_artifact_view`, `rrflow_kv_snapshot_object_references` |

**There is no public way to build a key.** The key grammar is private to the crate; its own words are "neither `rrflow-core` nor a client may construct rrflowKV keys".

## How a write and a read pass through it

1. Opening creates or opens an rrflowLSM database stamped with the format `RRKV0002` and refuses any other. A store of the format before it is refused as made by an earlier build; it has to be made again. It then matches live snapshot leases to physical checkpoints.
2. Beginning a transaction takes the store's shared lock and opens an rrflowLSM transaction at the current sequence.
3. A read takes the shared lock and reads through that transaction, which includes the transaction's own writes.
4. A key arrives already encoded: a format tag, `RRKV0002`, two address slots (a tenant and a scope), a family byte, a subspace byte, then the fields in an encoding that sorts the same as the values. Version fields are inverted, so the newest version sorts first. Seventeen families and forty-eight spaces are defined (`key_codec.rs`, `keyspaces/space.rs`).
5. A commit takes the store's **exclusive** lock, so one commit at a time. It makes a checkpoint for each snapshot the commit stages, commits through rrflowLSM at the durability asked for, and returns the sequences it was given.
6. Maintenance is offered, never queued: it tries the lock and gives up if a reader or writer holds it.

**A writer that read an older state** (2026-12-19, [journal](../../evidence/change-journals/gate-h/writers-of-different-things-20261219.md)). A commit names the cursor it read at. When other commits were published since, it is still admitted if nothing it writes, and nothing a value in it was computed from, was written after its read:

- a document, relation, vector, series sample, geo value or removal is checked by its own identity, across all its valid times;
- a vector with a provenance was computed from what its subject held, so its subject is checked too (2027-01-01): when that record changed since, the vector is refused and has to be computed again. A vector supplied without a provenance depends on nothing its subject says;
- a claim is checked by its subject and predicate;
- an event overwrites nothing and is always admitted;
- a schema is admitted unless another writer replaced the schema first; a writer that read before a schema or catalogue change is refused;
- an object is refused: it needs the head;
- a commit with function receipts, or one without its read stamp, is refused.

References, relation endpoints over time, unique values and relation limits are then judged against the head inside the same physical transaction, so a link to something removed since the read is refused. Nothing else a writer read is checked: two writers that each read what the other writes both commit.

**The doors a restore uses** (2026-12-20). An ordinary writer's transaction is checked against the store. A restore replays what an archive already proved, so it skips that check: `RrflowKvStore::restore_target()` gives a `RestoreTarget` with `replay_runtime_commit`, `replay_control_transition` and the replay's progress record. They are reachable only by asking for that type by name; rrflowDB's archive and backup are its users. `SnapshotStore::capture` gives a read-only view at one moment, for a backup or a statement that reads one state while writes continue.

**A table as it stands now** (2027-01-01). Beside every version, the store keeps the newest version of each record and relation: its current copy. Each commit also keeps the number of copies of every table it changes, their bytes, and the valid times from which they decide what is visible ([the format](../storage/rrflowkv-current-format.md#typed-application-keys-rrkv0002) names the fields).

| Call on `runtime()` | What it gives |
|---|---|
| `read_current` | one pass over a table or a range of its identifiers, page by page in their order, one key a row, within one transaction and one key budget |
| `read_versioned` with the source `Current` | one identity's newest version with its proof: one version however long the history is |
| `read_versioned_with_table`, `tables` | what commits kept about one table, or about all of a project |
| `recount_table` | the same counted again from every version, and each copy that differs |

They answer for the newest state only. A stamp behind it is refused as a conflict, and a valid time before the newest retirement is refused because the copies do not decide it. A copy that starts later than the asked time is answered from its history. A pass over a whole table also compares the copies it met with the kept numbers, so one that is missing, left over or of another length is an error. One altered to the same length is found when its row is proven, or by counting again.

**Several projects in one store.** The two address slots are empty in every key the repositories build. `AddressedEngine` is the same storage port seen from one `StoreAddress`: where a transaction meets the store it writes the namespace into the tenant slot and the project into the scope slot of every key, and takes them out of every key it returns. So:

- one project's keys are one contiguous range of the store, and a scan from a project cannot leave it;
- every repository works over it unchanged, and because the runtime log, its cursor, the digest chain, the audit chain and the claim sequence are keys, each project has its own;
- a key with no address belongs to the store itself, the range kept for what every project shares;
- a key that is not in the key format, or that already carries an address, is refused.

On 2026-12-04 the owner gave each project a storage directory of its own ([record](../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-answers-to-the-three-open-questions-2026-12-04)). The address then no longer separates projects on disk: it names the namespace and project inside every key and refuses a key that names another. Whether it stays is the owner's to say.

Nothing above `rrflow-db` uses it yet: the daemon still opens one project for each process ([POAM-098](../../poam/rrflow-1.0-alpha/poam-098.md)). All projects of a store share its one write lock, one write-ahead log and one compaction.

The physical sequence is separate from the logical cursor and the claim sequence the layers above keep.

## Settings

It has none of its own. It passes rrflowLSM's `DatabaseOptions` through, and the engine supplies them (`rrd/engine/src/engine/instance.rs`); see [rrflowLSM](rrflowlsm.md#settings). Durability is chosen for each commit.

## What it is compared with

Fjall, through the same storage port ([rrflowLSM](rrflowlsm.md#what-it-is-compared-with) has the numbers), and PostgreSQL as the transaction bar ([rrflowTX](rrflowtx.md#what-it-is-compared-with)).

## How it is proven

- **Its own tests:** opening fails closed on an empty or partial directory; maintenance stays within bounds; a soak of puts, updates and deletes against an exact model; typed keys persist; the read-only inspector; a child process killed with SIGKILL and reopened.
- **Unit tests:** fifteen for the store, eight for the key grammar, ten for the keyspaces, with three frozen fixtures of keys and layout.
- **Addresses:** five unit tests (`address/tests.rs`: a name that is not plain cannot be built; no address begins with another; a stored key decodes with its namespace and project; a project reads, scans and deletes only its own keys; a key outside the format is refused) and `tests/project_address.rs`, where two projects commit through the real runtime repository into one store, in memory and on disk across a reopen, each from cursor zero, with the store's own range untouched.
- **Shared tests:** the conformance tests listed under [rrflowDB](rrflowdb.md#how-it-is-proven) each assert that rrflowKV's state survives a reopen.
- **CI:** as for rrflowDB. The benchmarks and the Fjall comparison run only on dispatch.

## Not built

| Gap | Owner |
|---|---|
| The crate `rrflow/kv`, separate from `rrflow-db` and able to be embedded alone | framework, section 4, package 5 |
| Routing across memory, hot and cold, which is what the owner's table says it is | not started; the cold half is today in `rrd-engine` |
| A project's address on the paths that do not go through a transaction: snapshot bundles, checkpoints, backup, archive, offline inspection, cold history, vector index files. Each still sees the whole store ([POAM-098](../../poam/rrflow-1.0-alpha/poam-098.md)) | Gates C and H |
| Creating, listing and dropping a namespace or a project; the daemon serving more than one | [POAM-098](../../poam/rrflow-1.0-alpha/poam-098.md) |
| More than one commit at a time | [owner direction, 2026-11-30](../../roadmap/engine-identity-owner-direction-20261130.md) |
| Maintenance holds the exclusive lock across a flush and stalls every search ([POAM-087](../../poam/rrflow-1.0-alpha/poam-087.md)) | Gate E |
| Direct versioned reads closed ([POAM-028](../../poam/rrflow-1.0-alpha/poam-028.md)) | Gate C, C-04 |
| Recovery, backpressure, a full disk and durability proven on an installed store ([POAM-035](../../poam/rrflow-1.0-alpha/poam-035.md)) | Gate C, C-07 |

One open question blocks the separation: whether the planning of a semantic commit can sit below rrflowKV without taking the key grammar with it.

## Read for this page

Read: `rrflow_kv.rs` and its `store`, `transaction`, `engine`, `commit` and `types` modules; `key_codec.rs`; `keyspaces.rs` and `keyspaces/space.rs`; the restructure plan in full; Gate C.

Not read: the bodies of the snapshot, inspection and codec modules, test bodies, and the storage reference pages. Nothing was built or run.

For the address section, added 2026-12-04: `address.rs` and its tests were written for it, `key_codec.rs` lines 195 to 260 and `keyspaces/space.rs` lines 205 to 253 were read, and the whole `rrflow-db` suite was run.
