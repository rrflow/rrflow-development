# The components running as one engine, and the master records made to agree

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/one-engine-records-20261203`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), third entry of 2026-12-03; [the components running as one engine](../../../reference/components/one-engine.md)

**Starting revision:** `main` at `7125b5da2`.

## Why

On 2026-12-03 the owner wrote:

> i need my documentation fixed and then we need to rewrite code.  We need to have this understood that each of these parts of the engine are properly clearly running as one.

The rest of the message is in the owner-direction record. Documentation comes first, so this package changes records only.

Two defects were found. No record followed one request through every component. And the three records a reader meets first, the root README, the system overview and the engine data flow, described the components differently from the framework's table: rrflowKV as owner of the write-ahead log, memtable and segments; rrflowCX as two crates that were renamed on 2026-11-27; rrflowTX as having no crate; and four of the eight components missing from the data flow's table.

## What was read

Two read-only passes over `main`, each returning a file and line for every claim:

- The request path: `POST /v1/query` and `POST /v1/transactions` from `rrd/server` through `rrd/engine`, `rrflow/ql`, `rrflow/db`, `rrflow/tx` and `rrflow/lsm`; cold history; vector search and the retrieval query; the cluster; how the storage profile is chosen; and what scopes a key.
- The owner's other subjects: knowledge paths, staged reasoning, what an agent can search, schemas applied to a prompt, a scratchpad, a `dev` feature, and every statement in the README, the system overview and the first 250 lines of the data flow that names a component differently from the framework's table.

Seven claims of the first pass were then checked by search and matched; the new page lists them. The system overview's first 250 lines, the data flow's first 250 lines, the framework's section 1.2 and the whole owner-direction record were read directly.

Not read: the data flow record after line 250, except by search for the component names.

## Changed paths

- `docs/reference/components/one-engine.md`: new. `docs/reference/components/README.md`: its row. `docs/reference/components/rrflowql.md`: one stale sentence.
- `docs/architecture/system-overview.md`: the platform map in the framework's order; the rrflowCX and rrflowTX rows name `rrflow/cx` and `rrflow/tx`; the memtable and durable bytes are rrflowLSM's; `rrflow-attunement` is no longer "planned".
- `docs/architecture/engine-data-flow.md`: the component table gains rrflowTX, rrflowLSM, rrflowCLD and rrflowCX, and a note says how to read rrflowKV in the sections below it.
- `README.md`: the eight component names; rrflowLSM as the durable state; `rrflow-cx`'s pending use of `rrflow-lsm`.
- `docs/poam/rrflow-1.0-alpha/poam-066.md` and the ledger: the title no longer says ORDER BY is missing.
- `docs/reference/protocol/postgresql.md` and `docs/roadmap/rrflow-1.0/gate-h.md`: the transaction contract's file is `rrflow/tx/src/transaction.rs`.
- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the owner's message and its table.
- this record and its index.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

- Nothing was built, run or measured. The new page's two costs (three physical commits and two audit entries for one public commit; one storage snapshot for each read of a query) are counted from the code.
- The data flow record still says rrflowKV about thirty times below its table. Some of those name the storage profile correctly and some mean rrflowLSM; each needs reading in place, and none is changed here.
- The README's status paragraphs were corrected only where they named a component wrongly.
- The Kubernetes operator reference still names a target package path from before the restructure. It is an accepted decision and is not changed here.
- 144 uses of `crates/` remain in 18 records outside evidence and history, 99 of them in the retired active-change file.

## Roadmap and POA&M

No status change. POAM-066 keeps its status; only its title is corrected.
