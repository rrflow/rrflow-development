# A commit's digest is computed once

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-d/commit-digest-once-20261219`

**Owner:** [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md), item 17; [Gate D](../../../roadmap/rrflow-1.0/gate-d.md); the [owner direction of 2026-12-19](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-19-running-rrflow-means-the-database-running)

**Starting revision:** `main` at `b01f4c120`.

## Change brief

- **Outcome and roadmap item:** indexing this repository does not make a client wait; POAM-105 item 17.
- **Current behavior:** an indexing step held the engine's writer slot for about 5.5 seconds for some 20 files. A client's commit waited 9 to 13 seconds.
- **Target behavior:** a batch of indexed records costs what its records cost.
- **Scope:** `rrflow/kv/src/access/index/effects.rs` (`encode_record_index_effects`), `rrflow/kv/src/access/vector.rs` (`encode_vector_source_effects`, `vector_transitions`, `put_delta`), `rrflow/kv/src/access/semantic_commit/plan.rs`.
- **Failure oracle:** the same indexing on the same clone, timed.
- **Research decision:** none.
- **Trace and debugging decision:** timing lines were added to a build, read, and removed; none is committed. The engine has no standing measurement of a commit's parts, which the owner's development view needs (POAM-105).
- **Stop conditions:** none met.

## Files read

`rrflow/kv/src/access/semantic_commit/plan.rs` (lines 60 to 300), `rrflow/kv/src/access/index/effects.rs` (lines 128 to 440), `rrflow/kv/src/access/lexical_index.rs` (lines 206 to 290), `rrflow/kv/src/access/vector.rs` (lines 198 to 345), `rrflow/core/src/runtime/model.rs` (`RuntimeCommit::digest`), `rrd/engine/src/engine/attunement/parse/step.rs` and `publish.rs`, `rrd/engine/src/engine/transaction_admission.rs`, `rrd/engine/src/engine/attunement/control.rs` (lines 30 to 60).

## What was measured

On a clone of this repository, release build, one indexing step of about 1,600 mutations:

| Part | Before |
|---|---|
| The step: setup, parsing, sizing the batch, publishing | 0.2 s, 1.6 s, 1.7 s, 1.8 s |
| Inside one commit: validation, change log, proof chain, record effects | about 30 ms together |
| Inside one commit: index upkeep | about 1,750 ms |
| Inside index upkeep: the loop that writes entries and source deltas, five indexes | 0.55 ms a row, about 1,700 ms |
| Inside index upkeep: tokenising and writing BM25 postings (about 11,000) | about 35 ms |
| A commit of 2,202 records with no index | 70 ms |

`RuntimeCommit::digest` hashes every mutation of the commit. `encode_record_index_effects` called it once for each indexed row, and the vector path twice for each vector.

## What changed

`prepare_semantic_commit` already computes the digest once. It now hands it to `encode_record_index_effects` and `encode_vector_source_effects`.

## Evidence

| What | Before | After |
|---|---|---|
| A client's commit while this repository is indexed | 9 to 13 s | 0.9 to 2.4 s |
| 2,000 client vectors written while indexing | 97 s | 21 s |
| The whole repository indexed, 1,595 files, with those writes going on | about 7 minutes by the step times | 202 s |
| `cargo test -p rrflow-kv` | | passed |
| The other suites | | see the pull request |

No test was added: the store has no test that bounds the cost of a commit, and a time limit in a test fails on a slow machine. That is a gap, not a decision that none is needed.

## Not done

- An indexing step still holds the writer slot while it parses, about 1.6 seconds a step.
- A step still sizes its batch with a trial write of the whole batch.
- POAM-105 items 12 to 16 and 18.
