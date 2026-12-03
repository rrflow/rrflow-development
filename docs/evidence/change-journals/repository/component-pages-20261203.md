# One page for each component of the deconstructed database

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/component-pages-20261203`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), second entry of 2026-12-03; the [component pages](../../../reference/components/README.md)

**Starting revision:** `main` at `5f6188257`.

## Why

On 2026-12-03, after a session asked which of three builds offers Parquet and Vortex to the UI, the owner wrote:

> what the fuck are you talking about this better be one build we have the customer version and the internal version for optimizing and growing and scaling the product.  paraquet/vortex work are going to be tested for our rrflowCLD what the fuck are you even coding I made this clear and we better have clear documentation for each major module that makes up the deconstructed database.

Three things follow. The question was wrong: the owner's words of 2026-11-16 name two builds, and the record that said three is corrected. Parquet and Vortex are what rrflowCLD is tested against, and rrflowCLD has no format of its own to test. No component had a page of its own; nine are added.

## What was read

Four read-only passes over `main`, each returning a file and line for every claim:

- rrflowLSM and rrflowMX: `rrflow/lsm` (the crate root, the database, its options, flush, open, and the relevant parts of transactions and reads; every default and constant; test names) and all of `rrflow/mx`.
- rrflowCLD and rrflowTX: all of `rrflow/cld` and `rrflow/tx`; the daemon's cold-history modules; the contract's cold-history settings.
- rrflowDB and rrflowKV: `rrflow/db`'s root, the storage port, the runtime repository's commit path, the key grammar and keyspaces, the rrflowKV module; the restructure plan in full.
- rrflowQL, vector search and rrflowCX: the syntax, planner and execution entry of `rrflow/ql`; the contract, planner, cost model and TurboQuant settings of `rrflow/vector`; the root and contracts of `rrflow/cx`.

Each also read the manifests, `architecture.toml`, the workflow that runs the tests, the owner-direction records, and the POA&M records that name its components.

Ten claims were then read directly in the source and matched: the rrflowLSM database is documented as single-writer; `rrflow/lsm/tests` holds 35 files; `rrflow/mx` exports five names and has seven tests; the rrflowTX crate's own description; the vector search mode defaults to exact; the rrflowQL parser handles `ORDER BY` and a test refuses `GROUP BY`; no wire-protocol library is in the lock file; the default feature of `rrflow/cld`; and the cluster contract's status.

Each page lists what its pass did not read. In sum: most module bodies below the entry points, and all test bodies.

## What the pages found that the records did not say

- **rrflowCLD has no format of its own.** Its two formats are Parquet and Vortex, and Parquet is on by default.
- **rrflowKV is not a crate and routes nothing.** It is a module of rrflowDB over the hot tier only.
- **rrflowDB sits under the crates it is meant to sit above.** Five of them depend on it.
- **rrflowTX assigns no transaction time, holds no read stamp and has no settings.**
- **rrflowQL has had `ORDER BY`, `OFFSET`, `COUNT` and `OR` since 2026-12-02**, and two records still say it does not.
- **Two records name a file that is gone**: `rrflow-db/src/transaction.rs`, in the PostgreSQL profile and Gate H.
- **The fuzz targets of rrflowLSM run in no workflow.**
- **The daemon and rrflowQL each hold a default for a query's output size, and they differ**: 512 KiB and 8 MiB.

These are stated on the pages. None is fixed here.

## Changed paths

- `docs/reference/components/`: `README.md` and nine pages.
- `docs/reference/README.md`: the index row.
- `docs/architecture/code-structure-and-conventions.md`, 1.2: where a component's page lives, and that a change corrects it.
- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the owner's second message of 2026-12-03 and its table; the question about builds removed.
- `docs/roadmap/bitemporal-reasoning-owner-direction-20261116.md` and `docs/roadmap/README.md`: two builds, not three.
- this record and its index.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

- Nothing was built or run. Every number on a page is quoted from a record the page links, with its date.
- The pages were written from the four passes' reports. Beyond the ten claims above, a claim was not read a second time.
- The stale records the pages name are not corrected here.

## Roadmap and POA&M

No status change.
