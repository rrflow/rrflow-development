# The owner's direction of 2026-11-30 is recorded, and the client-chosen transaction time is a POA&M item

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/owner-direction-20261130`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md).

## Change brief

Baseline: `main` at `a47fd00a3`. The owner said on 2026-11-30 that SurrealDB is a competitor to ignore as a model, that PostgreSQL is deconstructed with its full capabilities, and that RRFlow is a true bi-temporal memory engine; the owner asked for senior advice in audit mode. Target: the words recorded; every record that used SurrealDB as a model or as the proof's bar corrected; each part of the direction mapped to what `main` holds; one verified deficiency entered.

Failure oracle: `check_documentation.py` fails, or a row claims a state that was not read. Stop condition: a correction would decide between two owner statements. None does: the owner corrected the earlier SurrealDB statements explicitly ("i should of ignored that").

Research decision: none. Trace and debugging decision: none.

## Verified for the record

- `rrd/contract/src/transaction.rs`: `TransactionMutation::AssertClaim` carries `tx_time`; validation requires only that it is greater than zero.
- `rrd/engine/src/engine/model/lower.rs`, `public_claim`: the caller's `tx_time` is stored unchanged. Entered as POAM-096.
- `rrflow/db/src/rrflow_kv/transaction.rs`: the persistent store holds its write lock for the whole commit. `rrflow/mx/src/store.rs`: one mutex. `rrflow/tx`: snapshot isolation and first-committer-wins, fixed.

Rows marked "not checked" in the record were not read.

## What changed

- New: `docs/roadmap/engine-identity-owner-direction-20261130.md`, indexed in `docs/roadmap/README.md`.
- New: POAM-096 and its ledger row.
- Framework: SurrealDB removed as a layout source, PostgreSQL named the capability reference, package 11 reworded, a decision added for the PostgreSQL capability list.
- Roadmap: the proof after the restructure is ACID and PostgreSQL's capabilities.
- Not changed: the Lab's comparison set, which still measures SurrealDB as a competitor.

## Verification (Windows, local)

- `render_navigation.py`, `check_documentation.py` (failed once: a POA&M detail needs an owning-gates section; added), `check_architecture.py`, `check_code_shape.py`, `build_execution_inventory.py --check`: OK. `cargo test -p rrd-engine --test workspace_architecture`: 36 passed.
- Not run: any other `cargo` command; no code changed.

No roadmap status changed.
