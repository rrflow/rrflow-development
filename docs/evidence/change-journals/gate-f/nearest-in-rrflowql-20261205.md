# rrflowQL ranks the nearest vectors exactly, through the public query

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/nearest-in-rrflowql-20261205`

**Owner:** F-03 mixed analytical operators in [Gate F](../../../roadmap/rrflow-1.0/gate-f.md); increment I7 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `51c9fa8`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now"; the coverage list is to show rrflowQL "fully established to compete".
- The coverage list marked `search.nearest` missing: vector search existed only as its own operation in `rrflow/vector`, and rrflowQL had no vector source and no ranking by distance.

## Files read

- **Syntax:** `rrflow/ql/src/syntax/{ast,parser,projection}.rs`.
- **Planning:** `rrflow/ql/src/plan/{binding,fields,planner,types}.rs`, `rrflow/ql/src/catalog.rs` (source watermarks and versioned sources).
- **Execution:** `rrflow/ql/src/execute/{run,read_path,rows,shape,geo}.rs` (geo rows are the pattern for vector rows: active versions per identity at the stamp), `rrflow/ql/src/fusion.rs` (`ranked` already skipped limit, offset and projection for `MATCH`).
- **Storage values:** `rrflow-core` runtime vector mutation, retirement and `VectorValue` (dense, sparse, multi-dense); `rrflow-db` `RuntimeVersionedSource::Vectors`.
- **Engine:** `rrd/engine/src/engine/query.rs` (grant and data-policy checks), `rrd/engine/src/runtime/query/attributes.rs`, `rrd/contract/src/query.rs` (`ExecuteQuery::validate`), `rrd/engine/src/engine/model/lower.rs`.
- **Not read:** the HNSW read path in `rrflow/vector` beyond its crate boundary; rrflowQL cannot depend on it (below).

## Change brief

| | |
|---|---|
| Current behaviour | no `vector:` source; no nearest-neighbour clause; the public query refuses any list parameter |
| Target behaviour | `FROM vector:<kind> … [WHERE …] NEAREST TO $q\|<kind>:<id> [METRIC COSINE\|DOT\|EUCLIDEAN\|MANHATTAN] [PROJECT …] LIMIT k [OFFSET n]`, exact, with `_distance` and `_rank`, at the read stamp, on every storage engine and through the public query |
| Failure oracle | on rrflowMX and rrflowKV, for every metric, with and without WHERE and OFFSET, ranked identities, distances and ranks equal a plain Rust restatement over the same committed vectors; a replaced vector ranks at its new value, a retired one and a future version never rank; every refusal names what it cannot measure; through the engine, the vector-search grant and the field policy each refuse on their own |
| Stop conditions | no `rrflow-vector` dependency from rrflowQL; no change to rows of a query without `NEAREST`; no new result family in `rrflow-core` (at its line cap); no SurrealDB names |

## Implementation

- **Source.** `Source::Vector { kind }`, written `vector:<kind>`. The kind must be a table declared with the vector model. Rows carry the vector's coordinates and declared properties, not its values. Watermarks and versioned reads follow vector mutations and retirements like geo values.
- **Grammar** (`rrflow/ql/src/syntax/nearest.rs`). `NEAREST TO` a `$parameter` or a reference of the source's kind, then an optional `METRIC` (default `COSINE`, written out in canonical text). Validation requires a vector source and a `LIMIT`, and refuses `ORDER BY`, totals, `GROUP BY`, `MATCH`, `JOIN` and a second `NEAREST`.
- **Binding.** A parameter must be a list of integer, unsigned or decimal numbers, finite in 32-bit floating point, at most 1,048,576 long; it is bound as 32-bit float bit patterns so plan equality and digests stay exact. `_distance` and `_rank` may be projected only with `NEAREST`.
- **Plan.** A `Nearest` logical operator before the sort; `deterministic_order` is `nearest_distance_ascending_identity_ascending`.
- **Execution** (`rrflow/ql/src/execute/nearest.rs`). Distances are computed for the active vector versions at the stamp, in 64-bit floating point from the stored 32-bit values; a sparse vector counts as its dense form; a multi-dense vector, a wrong length, a zero vector under `COSINE` and a reference with no current vector are refused. Fusion applies WHERE as for a `MATCH` ranking (no limit, offset or projection), then rows sort by distance with `total_cmp`, then identity; `OFFSET` skips and `LIMIT` keeps `k`. `_distance` is a decimal string with 17 digits after the point; `_rank` counts from 1 including skipped rows.
- **Identity.** `vector:` followed by the escaped reference, built in rrflowQL with the existing escaping helper. It is not added to `rrflow-core`'s result families, which is at its line limit; moving it there is part of the schema move (I3).
- **Engine.** A query with `NEAREST` also needs the vector-search grant, as the vector-search operation does. A data policy with allowed fields must name `_distance`: the ranking reads every admitted vector even when no distance is projected. Live queries refuse `NEAREST`.
- **Contract.** `ExecuteQuery` now admits a flat, non-empty list of integer, unsigned or decimal numbers as a parameter, still within 64 KiB of parameters. Nested lists, maps, strings in lists and scalar decimals stay refused. The engine test found this: without it no query vector could reach rrflowQL through the public operation.

## Why exact and not the HNSW index

rrflowQL depends on `rrflow-db`; the HNSW index lives in `rrflow-vector`, which depends on the storage side too. Using it from rrflowQL needs an index trait owned below both, implemented by `rrflow-vector`, the same inversion the framework already plans for the `rrflow-db` dependency. Until then the ranking is exact and costs one distance per admitted vector, within `max_input_rows`. SurrealQL's brute-force form of its KNN operator is the same; its indexed form is what I11 must match.

## Changed paths

- `rrflow/ql/src/syntax.rs`, `rrflow/ql/src/syntax/{ast,parser,nearest}.rs`
- `rrflow/ql/src/plan/{binding,fields,planner,types}.rs`, `rrflow/ql/src/catalog.rs`
- `rrflow/ql/src/execute.rs`, `rrflow/ql/src/execute/{nearest,read_path,rows,run,shape}.rs`, `rrflow/ql/src/graphql/lowering.rs`, `rrflow/ql/src/live.rs`, `rrflow/ql/src/lib.rs`
- `rrd/contract/src/query.rs`, `rrd/contract/tests/public_contract/engram_and_query.rs`
- `rrd/engine/src/engine/query.rs`, `rrd/engine/src/runtime/query/attributes.rs`, `rrd/engine/src/engine/tests/vector_index.rs`, `rrd/engine/src/engine/tests/vector_index/nearest_query.rs`
- `rrflow/ql/tests/query.rs`, `rrflow/ql/tests/query/nearest.rs`, `rrflow/ql/tests/syntax_parser.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.{json,md}`

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --test query nearest` | 4 passed: `nearest_ranks_exact_distances_on_every_engine`, `nearest_measures_from_a_stored_vector_and_projects_its_outputs`, `nearest_measures_a_sparse_vector_as_its_dense_form`, `nearest_refuses_what_it_cannot_measure_exactly` |
| `cargo test -p rrflow-ql --test syntax_parser nearest` | `nearest_is_a_canonical_ranking_over_a_vector_source` passed |
| `cargo test -p rrd-engine --lib nearest_` | `nearest_ranks_through_the_engine_query_path` and `nearest_needs_vector_search_and_a_policy_that_names_the_distance` passed |
| Same engine test with the `_distance` policy rule disabled | failed on `hides-distance` ranking with `PROJECT id`, then passed with the rule restored. The first version of the test passed either way, because it projected `_distance` and the projection check refused it first; the test now also ranks without naming the distance |
| `cargo test -p rrd-contract --test public_contract query` | 8 passed, including the widened parameter rule |
| `cargo test -p rrflow-ql -p rrd-contract` | every target passes |
| `cargo test -p rrd-engine --lib` | 533 passed, 10 ignored |
| `cargo clippy -p rrflow-ql -p rrd-contract -p rrd-engine --all-targets -- -D warnings` | no warnings, after one fix in the new test (`is_multiple_of`) |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py`, `cargo fmt --check` | all OK; `workspace_map.py` and `render_navigation.py` regenerated their outputs |

## Coverage after this step

rrflowQL against SurrealQL: 21 of 56 built, 15 partial, 18 missing, 2 rejected. `search.nearest` is partial (exact only). `search.hybrid` and `search.vector-functions` stay missing and move to the new increment I11, with the indexed ranking.

## Not covered

- The HNSW index from a query; hybrid ranking of `MATCH` with `NEAREST`; distance or similarity functions in a projection or WHERE; a distance threshold; joins after a ranking; `NEAREST` in a live query; the late-interaction score of a multi-vector.
- The ranking reads every admitted vector at the stamp; there is no early stop.
