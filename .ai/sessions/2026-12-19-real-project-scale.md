# 2026-12-19: the engine on this whole repository

## Asked

- "you need to resolve these issues as the entire purpose of an engine like this is to suppose massive projects of this calibur"
- "a true checklist that demonstrates this moving towards being a deconstructed postgres database optimized for AI"
- Vectors are "supplied outside the engine for now": no model is chosen or downloaded by the engine.

## Changed

| Pull request | State | What | Files that matter |
|---|---|---|---|
| engine 624 | merged | A served project is learned while it is edited | `rrd/engine/src/engine/attunement/follow.rs` |
| engine 625 | merged | A writer that read before others published is admitted when nothing it writes was written since | `rrflow/kv/src/access/semantic_commit/conflicts.rs`, `plan.rs` |
| engine 626 | merged | A commit's digest is computed once, not once for each indexed row | `rrflow/kv/src/access/index/effects.rs`, `vector.rs` |
| engine 627 | merged | The owner's checklist of 2026-12-19, each row against the source | `docs/roadmap/engine-identity-owner-direction-20261130.md` |
| Connectome 193 | merged | A project's code is read when it is added, and kept up with | |
| Connectome 194 | merged | A job is run again once when GitHub gave it no machine | `scripts/ci/merge_alarm.py` |

## Proven

- On a clone of this repository (1,595 files): a client's commit during indexing took 0.9 to 2.4 s (9 to 13 s before); 2,000 vectors written in 21 s (97 s before); the whole index in 202 s; the engine's library tests in 54 to 63 s (326 s before).
- A capability run through the public API: documents, a relation and a join, time travel, abort, BM25, client vectors with exact and HNSW search, TurboQuant, a claim.

## Open

Recorded as [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md) items 11 to 18: vector search reads every vector; the context planner cannot use client vectors; `transaction-preview` fails on a large project; writes take 1 to 2 s during indexing.
