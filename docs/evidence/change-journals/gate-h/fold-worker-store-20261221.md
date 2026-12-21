# A worker's store folds into the store it forked from

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/fold-worker-store-20261221`

**Owner:** [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the [owner direction of 2026-12-21](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward); [rrflowDB](../../../reference/components/rrflowdb.md)

**Starting revision:** `main` at the merge of pull request 637.

## Change brief

- **Outcome:** the owner, 2026-12-20 and 2026-12-21: workers "have their own local rrflow so they can write and then properly collapse together"; "our agents have their own a-sync store/worker while we work out the concurrent writes".
- **Current behavior:** one store, one writer at a time. A copy of a store could be made (archive, restore into a new root) and never brought back: an archived commit replays only onto the exact history it was written on.
- **Target behavior:** a copy records where it forked; what it wrote since is admitted into the first store after everything that store wrote meanwhile, when the two did not write the same thing; otherwise nothing is written and the refusal names the worker's commit.
- **Scope:** rrflowKV `access/semantic_commit/{conflicts,plan}.rs`, `repository/runtime/fold.rs` (new); rrflowDB `fold.rs` (new), `archive/export.rs` (`runtime_commits`). No engine, contract, command or Connectome change.
- **Failure oracle:** a fold that overwrites what the first store wrote since the fork; a refused fold that wrote something; a fold that breaks the first store's chain, reopening or export.
- **Research decision:** none. The rule is the one of [writers of different things](writers-of-different-things-20261219.md), applied to a second store.
- **Trace and debugging decision:** none added; the refusal carries the worker's cursor, scope, actor and the store's error.
- **Stop conditions:** a second conflict rule; a fold path that bypasses commit planning. Neither was needed.

## The rule

A commit read before other writers published is already admitted when nothing it writes was written after its read. For a fold the read is the fork, and two things are known that one late writer does not have (`FoldRead`):

1. **Its own earlier commits are not another writer's.** The worker may write a record twice; the second is not in conflict with the first once the first is here.
2. **The schema revision it left.** A worker's own schema commit is carried; a schema change in the first store since the fork refuses the fold.

Everything else is ordinary commit planning at the head: schema and value checks, relation integrity against what is known now, index and audit effects, the digest chain. The catalogue revision is not compared, as for an archive: effects are planned against the first store's catalogue.

## What it does

| Layer | What |
|---|---|
| rrflowKV | `RuntimeRepository::fold(fork)` refuses a stamp that is not this store's history. `Fold::check` stages every commit in one transaction and rolls it back. `Fold::apply` admits one commit with control records in the same transaction |
| rrflowDB | `record_fork` writes where a copy forked (`server/state/fold/fork`). `check_fold` and `fold` read the worker's commits through the authenticated archive pager, check all before writing any, and keep progress per worker in the first store (`server/state/fold/worker/<name>`) with each commit, so an interrupted fold is finished by calling it again and a worker that goes on writing folds only what is new |

## Evidence

| What | Result |
|---|---|
| `rrflow/kv/tests/snapshot/fold.rs`, six tests on rrflowMX | the same event written twice by a worker arrives twice; a record, the same record again, a relation and an event fold in order after the first store's writes, and the new head authenticates; a record written in both stores refuses at that commit; a relation to a record removed since refuses; a stamp of another history refuses; the fold's own schema change is carried and another's refuses |
| `rrflow/db/tests/fold.rs`, three tests on two and three on-disk rrflowKV stores | two workers and the first store write different notes; both fold; folding again writes nothing; a worker that goes on folds one more; the first store reopens with all six notes and exports; a note rewritten in both stores refuses the whole fold with nothing written; a store with no fork is refused |
| Found by the tests | an empty control batch was refused inside `Fold::apply`; fixed |
| Suites, lint, checks | see the pull request |

## Not done

- **Nothing uses it.** No engine operation, command or Connectome view creates a worker's store, serves one, or folds one. Until then no agent writes in a store of its own.
- **The caller keeps other writers of the first store away** between the check and the last commit. The engine has one writer slot for that; the fold does not take it itself.
- **Not carried:** objects (refused by the commit rule), claims appended outside a commit (refused, counted), control state.
- **A worker does not catch up.** After the first store moves on, the worker still reads its own copy; it must be forked again to see what others wrote.
- **A conflict is all or nothing** and is not resolved: nothing merges two versions of one record.
- **Memory:** every commit to fold is held and staged at once for the check.
- Not run on a real project, with real processes, or on Linux and macOS.
