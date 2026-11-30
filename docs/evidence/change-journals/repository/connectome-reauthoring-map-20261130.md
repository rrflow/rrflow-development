# The records state one relationship to SurrealDB, Qdrant and PostgreSQL, and map Connectome's re-authoring

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-reauthoring-map-20261130`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md).

## Change brief

Baseline: `main` at `7c29d3048`, Connectome at `c39d8888`. Later on 2026-11-30 the owner asked for the documentation and notes to be clear: SurrealDB and Qdrant are not inside the codebase; RRFlow has SurrealDB's capabilities and competes with it, faster, with the same deep reasoning; Qdrant-like capabilities (HNSW, BM25) are authored, inspired by Qdrant, on rrflowLSM, rrflowCLD, rrflowMX and rrflowQL. The owner then ruled that Connectome's SurrealDB code is re-authored as RRFlow with no regression, on RRFlow code that supports each capability, in the UI Connectome has already established; and said not to worry about the license. Target: the four messages recorded; one table of what each product is to RRFlow, stated in the same words wherever the records state it; the choice the record had asked about settled; a measured view-by-view map for the re-authoring.

Failure oracle: a record still says a compared product is a model or a code source; the map names an endpoint, file or count that was not measured. Stop conditions: Connectome code is not changed here (the map comes first, by the owner's rule of 2026-11-12 and 2026-11-13); the order between the engine packages and the Connectome re-authoring is asked, not chosen; what rrflowMX is stays an open owner decision.

Research decision: none. Trace and debugging decision: none.

## Verified for the record

- PR #529 merged as `7c29d3048`; nightly run 46348107082 on `dabe4e114` succeeded, its three macOS jobs included.
- Other records: `git grep -n -i -E "surreal|qdrant"` outside `lab/`, `eval/`, `scripts/evaluation/`, `docs/evidence/` and `connectome/`, filtered for model, copy, port, adopt, borrow, layout, scaffold, fork, vendor, dependency, inspire, mirror and follow wording: 95 lines, read in full. They are rules against copying, the owner's quoted words, comparisons and links, and descriptions of Connectome's inherited client.
- Connectome at `c39d8888`: the nine views mounted by `src/routes/c/$connection/-database-views.tsx`; the 49 states in `tests/visual/baseline/inherited/38142b7/manifest.json`; the 39 route files under `src/routes/runtime/$id/`; the folders and imported symbols of the files that import the SurrealDB client or a SurrealDB package (`git grep`); the client methods in `src/rrflow/client` and `session.ts`; four SurrealDB dependencies in `package.json`.
- Engine: the endpoint paths in `rrd/contract/src` (no GraphQL, function, parameter, user, domain or file-import endpoint found); `rrflow/ql/src` searched for a schema-definition statement (none found) and a geometry kind (`plan/fields.rs:234`); `rrflow/mx/src/lib.rs`.
- Not checked: whether `src/rrflow/client` is generated from the engine; whether `previewChange` and `commitChange` cover a record write; what System › Policies shows.

## What changed

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the four messages (the second shortened where marked); "What it changes" as one table of the three products; the Lab, evidence and 60 other records kept, with the reason; the Connectome choice settled by the owner's ruling; the Connectome re-authoring map; the order question recorded with both statements.
- `AGENTS.md`, `docs/reference/agent-bootstrap.md`, `docs/architecture/code-structure-and-conventions.md` section 2: the same relationship in the same words. The earlier wording said no name of a compared product "enters this repository", which the records, the Lab and the evidence contradict; it now says RRFlow's code and Connectome's.
- Framework section 1: "our vectorDB MX" recorded as a possible third statement on what rrflowMX is.
- `docs/reference/client/connectome-implementation-guide.md` C4: links the map.

## Verification (Windows, local)

- `render_navigation.py`: OK, one index updated. `check_documentation.py`: OK. `check_architecture.py`: OK.
- `build_execution_inventory.py --check`: reported drift on its first run; the builder then wrote no tracked change, and the check passed.
- No code changed, so no Cargo or Connectome test was run.

No roadmap status changed.
