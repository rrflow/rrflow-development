# Vector search and TurboQuant

**Status:** active component reference; describes `main` at `5f6188257` on 2026-12-03 and claims no release evidence
**Coordinate:** `rrflow://rrflow-instance/data/reference/components/vector-search`
**Owner:** what vector search is, what it owns, what is built and how it is proven; the [framework](../../architecture/code-structure-and-conventions.md) owns its place and the [roadmap](../../roadmap/rrflow-1.0.md) and [POA&M](../../poam/rrflow-1.0-alpha.md) own status

## What it is

Nearest-neighbour search over stored vectors, with an exact search as the truth every faster index is measured against.

- **Crate:** `rrflow/vector`, package `rrflow-vector`. It is not one of the eight components in the framework's table.
- **The crate's own words:** "Exact semantic oracle and projection contracts for RRD vector search. The exact path is truth. Approximate indexes may propose candidates later, but must publish coverage/freshness evidence and are measured against this crate before a planner may select them." (`src/lib.rs`)
- **The owner, 2026-11-25:** "dynamically triggers bm25, ANN, turboquant".
- **The owner, 2026-11-10:** "I wont ever beat qdrant at first […] but i should be competitive and producing insane accuracy and rich planning".
- **The owner, 2026-11-30:** "We should be able to trigger QWdrant like capabilities HNSW, BM25, they get authored inspired by Qdrant which is much better then surrealDB and having LSM and CLD and our vectorDB MX QL etc", and "qdrant is not in my code either again just referring to its capabilities".

## Where it sits

| | In the records | In the code |
|---|---|---|
| Place | the restructure plan keeps it "its own crate between kv and db; its in-memory indexes go to mx" | its own crate, using `rrflow-core` and `rrflow-db` |
| Whose it is | "our vectorDB MX" may mean rrflowMX is the vector database; not decided | nothing of it is in `rrflow/mx` |
| Pending | the dependency on `rrflow-db` is to be removed | `architecture.toml` records it |

## Public surface

| Purpose | Names |
|---|---|
| A request | `SearchRequest`, `SearchMode` (exact, allow approximate, require approximate), `VectorQuery` (dense, sparse, multi-vector), `ScoreMetric` (cosine, dot, Euclidean, Manhattan) |
| The exact search | `search_exact`, `score_query`, `materialize_visible` |
| Choosing a path | `VectorPlanner`, `SearchPlan`, `AccessPathKind`, `VectorCostModel` |
| Running | `VectorRuntime`, `PreparedVectorSearch`, `VectorArtifact` |
| Indexes | `HnswIndex`, `ImmutableVectorSegment`, `CompactDenseSegment`, `QuantizedSegment` |
| TurboQuant | `TurboQuantSegment`, `TurboQuantBits`, `TurboQuantEstimator`, `QjlProjection` |
| Filters | `FilterExpression`, `FilterCondition`, `FilterOperator` |
| Collections | `VectorCollectionRepository`, `NamedVectorConfig`, `PayloadIndexKind` |

## How a search passes through it

1. **A search is exact unless the caller asks otherwise.** The request's mode defaults to exact, and in that mode the planner drops every approximate path.
2. The exact search scores every visible version at the request's valid time and read stamp, for dense, sparse and multi-vector queries, on four metrics (`src/exact.rs`).
3. When approximate search is allowed, each catalogued index is priced, and the cheapest one that is fresh, ready, of the right field, dimensions, metric and model, and that covers the filter, is chosen. Ties go to the lower id (`src/plan.rs`, `src/runtime/`).
4. An approximate index proposes candidates; the exact vectors rerank them. Versions newer than the index are added from the canonical store.
5. The plan is checked again by digest when it runs.

**The indexes:**

| Index | What it is |
|---|---|
| Exact segment | every vector, as JSON |
| Compact dense segment | memory-mapped 32-bit floats |
| HNSW | a graph, format version 2, with AVX2 and NEON kernels |
| Scalar, product and binary quantized segments | candidate generators |
| TurboQuant segment | codes at 4, 2, 1.5 or 1 bit a dimension, after a seeded rotation; a mean-squared-error estimator by default, or an inner-product estimator with a residual sign sketch. Searched by a scan of the codes, then an exact rerank |

**Filters.** Equals, not-equals, in, range and exists, nested. In HNSW the filter decides which nodes join the results while the bottom layer is searched; nodes it rejects are still walked. Payload indexes exist as definitions only, and search does not use them.

**Sparse and multi-vector queries** run on the exact path only; every index refuses them.

**Hybrid search** is not here: fusing a text ranking with a vector ranking is done in the daemon (`rrd/engine/src/engine/retrieval_query/`).

**The accelerator** module holds interfaces and a registry. Its only implementations are test doubles.

## Settings

| Setting | Default |
|---|---|
| Search mode | exact |
| TurboQuant estimator | mean squared error |
| HNSW `m`, `ef_construction`, `max_level`, seed | none; the caller must give them |
| Cost of each codec for each dimension | a table measured on 2026-11-11 (`src/cost.rs`), replaceable at run time |
| Memory for resident indexes, in the daemon | 1 GiB pinned, 64 MiB cached |

Bounds: `top_k` up to 100,000, `ef_search` up to 1,000,000, 4,096 collections, 64 named vectors and 256 payload indexes a collection.

## What it is compared with

Qdrant, as the reference for what search should be able to do, and SurrealDB as the competitor.

**Latest dated run, 2026-11-11** (20,000 synthetic points of 384 dimensions, recall at least 0.95, one run, a shared Windows host; [journal](../../evidence/change-journals/gate-j/comparison-lab-runner-20261111.md)):

| System | Median, one client | Searches a second, eight clients |
|---|---|---|
| Qdrant 1.20.0 | 0.89 ms | 3,872 |
| RRFlow HNSW | 5.92 ms | 310 |
| SurrealDB 4.0.0 | 21.2 ms | 293 |
| RRFlow TurboQuant | 59.5 ms | 97 |

Qdrant reported no points indexed in that run, so it was searching exhaustively.

**On real embeddings, 2026-11-04** (113,287 points of 512 dimensions): RRFlow HNSW 118 searches a second with one client and 284 with eight; Qdrant 776 and 9,420; SurrealDB 73 and 497.

**Who is ahead:** Qdrant, by about twelve times on the synthetic set and about thirty-three times on real embeddings at eight clients. Against SurrealDB, RRFlow HNSW is level on the synthetic set and ahead with one client on real embeddings, behind with eight. At 200,000 points every RRFlow arm was refused by its own limits. No run is newer than 2026-11-11.

## How it is proven

- **Recall:** `recall_gate` requires mean recall of at least 0.95, filtered and unfiltered, against the exact search.
- **Exactness:** `exact_model`; `engine_differential` on rrflowMX and rrflowKV.
- **HNSW:** 27 unit tests, and `online_hnsw` for newer versions and filters during the walk.
- **TurboQuant and quantization:** 11 segment tests, 7 codec tests, 5 sketch tests, `quantization_matrix`.
- **Formats and life cycle:** `compact_dense`, `golden`, `collection_catalogue`, `lifecycle_soak`.
- **CI:** the engine lane on every candidate that touches the crate; the query suite of the full matrix, on dispatch, which is also the only place the accelerator tests run.
- No benchmark exists; two examples produce the cost table and the evidence file.

## Not built

| Gap | Owner |
|---|---|
| TurboQuant used without being asked for, with a cost model the daemon loads ([POAM-080](../../poam/rrflow-1.0-alpha/poam-080.md)) | Gate E |
| A client can build an HNSW or payload index ([POAM-053](../../poam/rrflow-1.0-alpha/poam-053.md)) | Gates E and H |
| A default install accepts a corpus its search then refuses ([POAM-054](../../poam/rrflow-1.0-alpha/poam-054.md)); a refused search first reads every vector ([POAM-055](../../poam/rrflow-1.0-alpha/poam-055.md)) | Gate E |
| HNSW reads the whole version source before walking the graph ([POAM-056](../../poam/rrflow-1.0-alpha/poam-056.md)) | Gate E |
| Storage maintenance stalls every search ([POAM-087](../../poam/rrflow-1.0-alpha/poam-087.md)) | Gate E |
| Payload indexes that search uses; a sparse index; multi-vector on an index | framework, section 6 |
| Parallel or compact HNSW, deletes, trained quantizers, segment merge, a real accelerator | framework, section 6 |
| A nearest-neighbour operator in rrflowQL | not assigned |

## Read for this page

Read: the request contract, the planner, the cost model, the TurboQuant codec and segment settings, the HNSW settings and lines 290 to 508 of its index, the runtime, the head of every source file, test names, and the lab journals named above.

Not read: the bodies of the exact search, the segments, the quantizers, the catalogue and the accelerator, and test bodies. Nothing was built or run.
