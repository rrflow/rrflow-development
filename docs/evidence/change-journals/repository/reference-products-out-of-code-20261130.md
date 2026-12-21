# SurrealDB and Qdrant are out of the engine's code and instruction records, and a check keeps them out

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/reference-products-out-of-code-20261130`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md).

## Change brief

Baseline: `main` at `dabe4e114`. The owner said on 2026-11-30: "surrealDB was never a model in my framework it was just a reference for how envisioned my code working qdrant is not in my code either again just referring to its capabilities please do not let them be in my codebase". Earlier the same day the owner gave a direction for Connectome's React structure. Target: both prompts recorded word for word; no name of either product in the engine's product code; the instruction and framework records that named them as models or code sources corrected; a hard check; everything that still names them measured and listed with what happens to it.

Failure oracle: `check_architecture.py` passes while a product file names either product, or a row of the record states a count that was not measured. Stop conditions: removing the Lab's comparison adapters, the evidence, or Connectome's inherited client would decide between owner statements (no visual regressions, and measuring against outside systems), so none of them is changed here; each is listed for a ruling.

Research decision: none. Trace and debugging decision: none.

## Verified for the record

- `git grep -i -E "surreal|qdrant"` before the change: 216 engine files, of which 3 lines in 2 product files (`rrflow/ql/src/bm25.rs`, `rrflow/db/src/lexical.rs`); no `Cargo.toml` names either product; no copyright or license header from either was found under `rrflow/`, `rrd/` or `lab/`.
- Connectome at `c39d8888`: `src/vendor/rrflow-client.ts` re-exports the `surrealdb` package with `Surreal` renamed `RRFlow`; `src/connection/rrflow.tsx` starts `@surrealdb/wasm` workers; `src/shared/util/rrflowql/v2.tsx` and `v3.tsx` import `@surrealdb/ql-wasm`; 55 files under `src/` import one of these or list one. The inherited screens are captured at `tests/visual/baseline/inherited/38142b7/`.
- The Connectome structure figures in the record (folders, `index.tsx` files, depth, doc comments, the route and menu mechanism) were measured with `find` and by reading `src/app/router/menu.ts`, `scripts/check-architecture.mjs`, `scripts/check-menu.mjs`, `src/features/GOVERNANCE.md` and one area and tab route.

## What changed

- `rrflow/ql/src/bm25.rs`, `rrflow/db/src/lexical.rs`: the BM25 comments describe the equation without naming a product; the test `qdrant_reference_equation_is_applied` is now `bm25_equation_is_applied`. No CI selection named it.
- `architecture.toml`: `rules.reference_products`. `scripts/ci/check_architecture.py`: `check_reference_products` fails any file in a product group or the root `Cargo.toml` that names one; `scripts/ci/test_architecture.py` covers it.
- `AGENTS.md`, `docs/reference/agent-bootstrap.md`: products RRFlow is compared with are capability references only.
- Framework: section 2 keeps Temporal only; the open decision on using Qdrant code is removed and the decisions renumbered; the vector review is kept as capabilities and gaps.
- Roadmap and `.ai/plans/engine-restructure.md`: no longer "modelled on" or measured against SurrealDB.
- Owner direction record: both prompts, the correction, the measured table of where the products still appear, and the Connectome direction against Connectome `main`.
- Not changed: the Lab and `eval/`, `docs/evidence/`, the other 60 records, and Connectome. Each is listed in the record.

## Verification (Windows, local)

- `cargo test -p rrflow-ql --lib bm25`: 7 passed. `cargo test -p rrflow-db --lib lexical`: 3 passed.
- `python -m unittest test_architecture` (in `scripts/ci`): 20 passed, after the test's rule fixture was given the new key. `check_architecture.py`: OK.
- `render_navigation.py`, `check_documentation.py`, `check_code_shape.py`: OK. `build_execution_inventory.py --check`: reported drift while the new journal was untracked; after the builder ran, no tracked file had changed, and the check passed with the journal staged. `cargo test -p rrd-engine --test workspace_architecture`: 36 passed.
- Not run: the full workspace test suite; the candidate gate runs it.

No roadmap status changed.
