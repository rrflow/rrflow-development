# Capability coverage

**Status:** active component reference; describes `main` at `29e41a6` on 2026-12-05 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/capability-coverage`
**Owner:** the format of [`capability-coverage.json`](capability-coverage.json), the list of what each component can do beside the product it competes with; the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

Owner, 2026-12-05: "we want this properly establishing requirements where we have our internal build where we can toggle UI for easily absorbing visually and identify and ensure rrflowQL is properly covering and fully established to compete and provide its fully capabilities, rrflowMX is next and will ensure it has all of surrealMX and rrflowTX is our time".

## What it is

One machine-readable file, one row per capability of the product a component competes with, each saying whether RRFlow has it, which test proves it and which increment closes it. The internal build's coverage panel ([`rrflow-lab-console`](../../operations/internal-build.md)) reads this file; the file, not the panel, is the record. `scripts/ci/check_capability_coverage.py` runs on every candidate and fails a row whose proving test no longer exists.

The competitor's names appear only in `reference` and `reference_term`, as the thing measured against. They never name an RRFlow type, statement or file (AGENTS.md; `check_architecture.py`).

## Sections

| Section | Component | Measured against | State |
|---|---|---|---|
| `rrflowql` | rrflowQL, `rrflow/ql` | SurrealQL 3.2.4 | 56 rows on 2026-12-05: 21 built, 16 partial, 18 missing, 1 rejected (users moved from rejected to missing on 2026-12-07; value checks moved from missing to partial on 2026-12-09; schema description moved from missing to partial on 2026-12-09; user-defined functions on 2026-12-10 and users on 2026-12-11 moved from missing to partial, now 20 partial, 14 missing) |
| `rrflowmx` | rrflowMX, `rrflow/mx`, with its transaction in `rrflow/tx` | SurrealMX 1.3.0 | 29 rows on 2026-12-05: 10 built, 3 partial, 16 missing, 0 rejected |
| `rrflowtx` | rrflowTX, `rrflow/tx` | not yet chosen | not yet measured |

A new section is added by adding its object to `sections`; the format does not change.

## Format, contract version 1

```text
{
  contract_version: 1,
  measured_at: { revision, date },          // the main revision the rows describe
  statuses: ["built", "partial", "missing", "rejected"],
  increments: [ { id, title, state } ],     // state: done | in_progress | planned
  sections: [ {
    id, component, crate,                   // crate is a directory in this repository
    reference: { product, surface, version, source } | null,
    capabilities: [ {
      id,                                   // RRFlow's own, lower case, dotted: "graph.shortest-path"
      group,                                // rrflowQL: read | write | schema | graph | search | live | security | scope | language
                                            // rrflowMX: kv | range | version | transaction | concurrency | durability | operations
      capability,                           // what it does, in plain words
      reference_term,                       // what the competitor calls it
      status,
      rrflow_form,                          // how RRFlow says it today; empty when missing
      proof: [ { file, test } ],            // a file in this repository that defines fn <test>
      closes_in,                            // an increment id or "unassigned"
      note                                  // optional; required for rejected
    } ]
  } ]
}
```

| Status | Means | Must have |
|---|---|---|
| `built` | RRFlow does it, and a test proves it | `proof`, `rrflow_form`; no `closes_in` |
| `partial` | the behaviour exists but not all of it, or not in the component's own surface | `proof`, `rrflow_form`, `closes_in` |
| `missing` | RRFlow does not do it | `closes_in`; no `proof` |
| `rejected` | RRFlow will not do it, by owner decision | `note` saying why; no `proof`, no `closes_in` |

A change that breaks this format raises `contract_version` in the same pull request as the reader that follows it.

## How it is kept true

- A pull request that adds, proves or removes a capability changes its row and `measured_at` in the same pull request.
- `check_capability_coverage.py` fails: an unknown status or key; a repeated identifier; `built` or `partial` without a proving test; `partial` or `missing` without `closes_in`; `closes_in` naming no declared increment; a proof file that does not exist or does not define `fn <test>`.
- The check proves a test exists, not that it passes or that it proves the row; the native lanes run the tests.

## What was read

- The rrflowQL rows: `rrflow/ql/src/syntax.rs`, `rrflow/ql/src/syntax/ast.rs`, the tests named in each row, [rrflowQL](rrflowql.md), and the research inventory [SurrealDB capability inventory](../../research/surrealdb-capability-inventory.md), checked against SurrealQL's statement list at https://surrealdb.com/docs/surrealql on 2026-12-05.
- The rrflowMX rows: `rrflow/mx/src/store.rs`, `rrflow/mx/src/store/tests.rs`, `rrflow/tx/src/mx.rs`, `rrflow/tx/src/mx/tests.rs`, `architecture.toml` and [the engine-structure owner direction](../../roadmap/engine-structure-owner-direction-20261129.md), measured against SurrealMX 1.3.0's README on docs.rs (https://docs.rs/crate/surrealmx/latest, read 2026-12-05) for its features, and its 0.19.0 `src/tx.rs` (https://docs.rs/crate/surrealmx/0.19.0/source/src/tx.rs) for the per-method transaction API (versioned reads, `getm`, `putc`, `delc`, cursors). The 1.3.0 README does not list the versioned and conditional methods; their rows assume they remain.
- The durability rows are `missing` with `closes_in: unassigned`, not `rejected`: the 2026-11-26 crate table calls rrflowMX volatile and gives durability to rrflowLSM, while the owner said on 2026-12-05 that rrflowMX "will ensure it has all of surrealMX". Both statements are recorded; the owner decides which crate owns an in-memory store's own log and snapshots.
- Vector and BM25 memory indexes, which the crate table also places in rrflowMX, are not SurrealMX capabilities and are not rows here.
