# rrflowQL hybrid search fuses NEAREST and MATCH by reciprocal rank

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/hybrid-search-in-rrflowql-20261205`

**Owner:** F-03 (`math::rrf()` as a plan operator) in [Gate F](../../../roadmap/rrflow-1.0/gate-f.md) and K4 of the [kernel contract](../../../roadmap/kernel-contract.md) ("fusion as a plan operator"); increment I11 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `5a87adf`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now"; the coverage list is to show rrflowQL "fully established to compete".
- Owner, 2026-11-30: Qdrant is the reference for search, "HNSW, BM25, filtered and hybrid search", which RRFlow authors itself.
- Coverage row `search.hybrid` (SurrealQL `search::rrf`) was missing. The engine already fused BM25 and vector lists three times (`search_hybrid`, the retrieval query tree, context assembly), each with its own copy of the formula, and none of them reachable from rrflowQL.

## Files read

- **Syntax:** `rrflow/ql/src/syntax/{ast,parser,nearest}.rs`.
- **Planning:** `rrflow/ql/src/plan/{binding,fields,planner,sources,types}.rs`.
- **Execution:** `rrflow/ql/src/execute/{bm25,nearest,read_path,run,shape}.rs`, `rrflow/ql/src/fusion.rs` (DataFusion, not rank fusion).
- **Engine:** `rrd/engine/src/engine/query.rs` (data policy on a query), `rrd/engine/src/engine/retrieval.rs` and `retrieval_query/fusion.rs` (the two millionths-weighted RRF sums), `rrd/engine/src/engine/context/{text,types}.rs` (context RRF), `rrd/contract/src/retrieval.rs` (`HybridFusion`, `RetrievalFusion` bounds).
- **Records:** `architecture.toml` (rrflow-ql may not depend on rrflow-vector), `docs/roadmap/one-engine-joins-engineering-plan.md` (historical J5, J6), `docs/roadmap/kernel-contract.md` K4, Gate E E-04 and Gate F F-03.

## Change brief

| | |
|---|---|
| Current behaviour | `NEAREST` with a `MATCH` is refused ("not combined yet"); no rrflowQL statement ranks by vectors and words together |
| Target behaviour | `NEAREST TO … FUSE <field> MATCH [ALL] <words> [RRF k]` ranks the admitted vectors by distance and by BM25, and orders them by `Σ 1/(k + rank)`; a vector either list holds can be returned; `k` from 1 to 10,000, 60 by default and written out in canonical text |
| Failure oracle | the hybrid page equals the plain `NEAREST` ranking and the plain `WHERE … MATCH` ranking of the same query, fused by hand, on rrflowMX and rrflowKV, for a whole list, a filtered page after `OFFSET`, `MATCH ALL` and three constants; a data policy that hides the fused field refuses the query |
| Stop conditions | no change to a plain `NEAREST` plan or its digest (`fuse` is skipped when absent); one formula in the workspace; a `MATCH` in WHERE keeps meaning a filter |
| Research | Cormack, Clarke and Buettcher (2009) for RRF and k = 60, as `docs/roadmap/tunable-reasoning-and-lab-engineering-plan.md` already cites; Qdrant's hybrid query fuses the lists of one point, which is the shape built here |
| Trace and debug | none added; each row carries its two ranks and the fused score, which is the explanation the tunable-reasoning plan asks for |

## Design decisions

- **The text MATCH is in the ranking clause, not in WHERE.** A `MATCH` in WHERE admits only matching rows. Fusion needs the union, so the words go under `FUSE` where they rank and admit nothing. A WHERE `MATCH` beside `NEAREST` is still refused, with a message that points to `FUSE`.
- **One vector kind and the words its vectors hold.** This is Qdrant's shape (dense and lexical scores of one point). Fusing a record's words with the vectors whose subject it is needs a subject join and is not built.
- **Equal weights.** The engine's retrieval paths take weights; rrflowQL does not yet. Recorded as not built.
- **One formula.** `rrflow_ql::reciprocal_rank(k, weight, rank)` in `rrflow/ql/src/rank.rs`. The three engine sites now call it; the arithmetic order is unchanged, so their scores are bit-identical.
- **HNSW stays out.** rrflowQL plans demand one exact path, and `architecture.toml` keeps `rrflow-vector` out of `rrflow-ql`. The owner's 2026-11-29 structure puts vector indexes in rrflowMX, which is next in the owner's order, so the indexed path is planned there rather than forced in here.

## Implementation

- **Syntax** (`syntax/nearest.rs`): `Fuse { text: Filter, rank_constant }` on `Nearest`, parsed after `METRIC`; `DEFAULT_RANK_CONSTANT` 60, `MAX_RANK_CONSTANT` 10,000, the contract's bound. `comparison` and `value_expr` in the parser became `pub(super)` so FUSE parses its words as WHERE does.
- **Binding** (`plan/{types,binding}.rs`): `BoundNearest.fuse: Option<BoundFuse>`, bound with `bind_filter` against the source's fields; the hybrid output fields (`HYBRID_FIELDS`) may be projected only when FUSE is present.
- **Execution:** `execute/bm25.rs` gained `text_ranking` (the one MATCH a query ranks by, from WHERE or FUSE) and `annotate_text`; `execute/hybrid.rs` ranks both lists over the admitted rows, ties by identity, fuses, pages and annotates; `execute/run.rs` routes a fused NEAREST there.
- **Engine policy** (`rrd/engine/src/engine/query.rs`): the fused field counts as a named field, so an allowed-fields policy must name it, as for a WHERE predicate.

## Changed paths

- `rrflow/ql/src/{lib,rank}.rs`, `rrflow/ql/src/syntax/{nearest,parser}.rs`, `rrflow/ql/src/plan/{binding,types}.rs`, `rrflow/ql/src/execute.rs`, `rrflow/ql/src/execute/{bm25,hybrid,run}.rs`
- `rrflow/ql/tests/query.rs`, `rrflow/ql/tests/query/hybrid.rs`, `rrflow/ql/tests/syntax_parser.rs`
- `rrd/engine/src/engine/query.rs`, `rrd/engine/src/engine/retrieval.rs`, `rrd/engine/src/engine/retrieval_query/fusion.rs`, `rrd/engine/src/engine/context/text.rs`, `rrd/engine/src/engine/tests/vector_index/nearest_query.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.{json,md}`

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --test query hybrid` | 2 passed: `hybrid_nearest_fuses_the_distance_and_text_rankings_on_every_engine`, `hybrid_outputs_project_and_a_mismatched_fuse_is_refused` |
| Same, with the text list's contribution dropped | failed |
| Same, with `_rank` not counting `OFFSET` rows | failed |
| `cargo test -p rrflow-ql --test syntax_parser` | 22 passed, including `fuse_makes_nearest_a_hybrid_ranking_and_refuses_every_other_text_rule` (canonical round trip and nine refusals) |
| `cargo test -p rrd-engine --lib nearest_` | 2 passed; the policy test now refuses `FUSE subject_kind` for a caller whose policy hides `subject_kind` and runs it for one that names it |
| Same, with the fused field left out of the policy check | failed |
| `cargo test -p rrflow-ql` | every target passes: 124 tests |
| `cargo test -p rrd-engine --lib` | Pass: 535 passed, 0 failed, 10 ignored (366 s); the existing nearest_query test was extended, so the count is unchanged |
| `cargo clippy -p rrflow-ql -p rrd-engine --all-targets -- -D warnings` | Pass: no warnings |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py`, `test_capability_coverage.py` | Pass after regenerating `docs/architecture/workspace-map.md` with `workspace_map.py` (architecture first failed on the stale map); code shape grew no listed file |

## Coverage after this step

21 of 56 built, 16 partial, 17 missing, 2 rejected. `search.hybrid` moves from missing to partial: exact fusion of one vector kind's two rankings with equal weights. `search.nearest` stays partial (no index path) and `search.vector-functions` stays missing.

## Not covered

- Weighted fusion and other fusion methods (DBSF, a convex weight) in rrflowQL.
- Fusing a record's words with the vectors whose subject it is, or fusing arbitrary result lists as `search::rrf` does over subqueries.
- The HNSW candidate path from a query, planned with rrflowMX.
- Moving `search_hybrid` and the retrieval query tree behind the rrflowQL plan (F-03, K4); only their formula is shared so far.
