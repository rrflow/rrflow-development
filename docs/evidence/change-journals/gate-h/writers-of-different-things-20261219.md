# Writers of different things do not conflict

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/writers-of-different-things-20261219`

**Owner:** [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md), item 11; [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the [owner direction of 2026-12-19](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-19-running-rrflow-means-the-database-running)

**Starting revision:** `main` at `dd811a34d`.

## Change brief

- **Outcome and roadmap item:** the installed engine works as a database on this whole repository while it indexes it; POAM-105 item 11.
- **Current behavior:** a commit from an older read was admitted only when it held open-ended documents and nothing else. A relation, vector, claim, event, removal or schema needed the head, so a client was refused for as long as indexing kept publishing.
- **Target behavior:** first committer wins on each thing written; writers of different things do not disturb each other; integrity is judged at the head.
- **Scope:** `rrflow/kv/src/access/semantic_commit/conflicts.rs`, `plan.rs`; `rrflow/kv/src/keyspaces/runtime.rs`; `rrflow/kv/tests/snapshot/document_conflicts.rs`; `rrflow/cli/tests/support/storage_history.rs`.
- **Failure oracle:** a second writer of one identity that is admitted; a link admitted to something removed since its read; a writer of something else that is refused.
- **Research decision:** none. The rule is the one rrflowTX already states for keys, applied to semantic identities.
- **Trace and debugging decision:** none added.
- **Stop conditions:** a kind whose integrity could not be judged at the head stays refused. Objects did.

## Files read

`rrflow/kv/src/access/semantic_commit/conflicts.rs`, `plan.rs` (lines 80 to 125 and 385 to 433), `effects.rs` (the claim and record writes); `rrflow/kv/src/access/referential.rs` (lines 1 to 65); `rrflow/core/src/runtime/referential.rs` (lines 12 to 65); `rrflow/kv/src/repository/runtime/commits.rs`; `rrflow/kv/src/keyspaces/runtime.rs` (claim keys); `rrflow/kv/tests/snapshot.rs` and `snapshot/document_conflicts.rs`; `rrd/engine/src/engine/transaction.rs` (lines 700 to 760); `rrflow/cli/tests/support/storage_history.rs`. Not read: the vector, geo and series write paths in `effects.rs`, and the object store.

## What changed

1. `validate_document_writes` became `validate_writes_behind_head`. Each mutation names what it writes: a document, relation, vector, series sample, geo value or removal by its identity; a claim by subject and predicate; an event nothing. A newer version of any of them than the read refuses the commit.
2. A schema is admitted from an older read. The existing check already refuses it when the schema or catalogue changed since the read.
3. Relation integrity for a commit admitted from an older read is computed as if the commit followed the head. Before, it used the commit's own cursor as its horizon, so a link to something removed since the read would have been admitted. A document with an end to its validity was excluded from the older rule for the same reason and is now admitted.
4. An object still needs the head.

## Tests changed, and why

- `later_knowledge_conflicts_on_the_same_identity_across_valid_times_and_retirement` expected an event from an older read to be refused. An event overwrites nothing; it is now expected to be admitted, and the cursors after it moved by one.
- The storage history's stale writer `c` claimed subjects no other writer claims, so it is now admitted. It also claims what `b` claims, which is a conflict under the new rule; what the test proves (a refused commit leaves nothing, and its quota is reused) is unchanged.

## Evidence

| What | Result |
|---|---|
| `cargo test -p rrflow-kv --test snapshot` | 14 passed. `writers_of_different_things_do_not_conflict_whatever_they_write` and `the_second_writer_of_one_thing_conflicts_whatever_it_writes` are new |
| The first version of the change, same tests | failed: a link valid after its endpoint's removal was admitted from an older read and refused at the head. Item 3 is the repair |
| `cargo test -p rrflow-cli --test installed_lifecycle plans::` | 5 passed |
| Merged build on a clone of this repository, while indexing | a schema commit refused 8 times in a row over 154 s; a claim refused 7 times |
| This build, the same clone, while indexing (319 to 806 files parsed) | schema, documents, relation, 1,997 vectors and their index, TurboQuant build: no commit refused |
| The whole suites | see the pull request |

## Not done

- A commit during indexing takes 9 to 13 seconds (POAM-105 item 17).
- What a transaction read is not checked, as before: write skew is not prevented.
- `transaction-preview` on a project this size (item 12), and items 13 to 16 and 18.
- Windows only. Two client writers at once were tried in the store's tests, not against the served engine.
