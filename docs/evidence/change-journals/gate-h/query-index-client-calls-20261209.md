# The RRD client ensures and lists query indexes

**Status:** active immutable change-journal evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/query-index-client-calls-20261209`
**Owner:** evidence for adding `ensure_query_index` and `list_query_indexes` to the Rust RRD client

This record reports one code package. The engine already served
`query-index-ensure` and `query-index-list`; the Rust client had no call for
either, so Connectome could show a project's indexes but could not create one.

## Evidence record

```text
gate/package and alpha outcome or prerequisite advanced: Gate H, H-04 (outward bindings): the Rust client reaches two catalogue operations it did not; no checkbox or gate exit changes
starting revision/tree and pull request: development/main fff4393b (Merge pull request #582); branch claude/project-thread-icfle4; pull request recorded below
change brief (current -> target behavior, owner, exact scope, unchanged behavior, stop conditions): RrdClient had no method for POST /v1/query/indexes/ensure or POST /v1/query/indexes/list -> RrdClient::ensure_query_index validates the request (a full-text configuration needs kind bm25), sends it as a keyed mutation and refuses an answer naming another index; RrdClient::list_query_indexes validates the scope, reads the catalogue and refuses an answer for another scope. Scope: rrd/client/src/operation/data.rs and one new test file. Unchanged: the contract, the server, the engine, the SDKs. Stop if either operation's path, mutation flag or action differs from the catalogue.
files and symbols read in full: rrd/client/src/operation/data.rs; rrd/client/tests/vector_indexes.rs (the real-server test it copies); sections read: rrd/contract/src/catalogue/data.rs (QueryIndexEnsure: POST, session bearer, mutation true, keyed; QueryIndexList: POST, mutation false), rrd/contract/src/query.rs (EnsureQueryIndex and its validate, ListQueryIndexes, QueryIndexSnapshot, QueryIndexCatalogueSnapshot, EnsureQueryIndexResult), rrd/client/src/operation.rs (session_call), rrd/engine/src/engine/query/index.rs (the QueryIndexEnsure and QueryIndexList actions), rrd/engine/src/engine/tests/index_foundation.rs (a bm25 definition in canonical form).
implementation/evidence paths created, changed, moved, or deleted: changed rrd/client/src/operation/data.rs; created rrd/client/tests/query_indexes.rs and this journal; regenerated navigation indexes.
research decision and primary-source/adaptation record: none needed; RRFlow's own catalogue and engine.
trace/resource/debug decision (add/preserve/not applicable, with reason): preserved; the calls use the existing session_call path and its request identity.
first-failure or characterization oracle and result: rrd/client/tests/query_indexes.rs against a real RrdHttpServer: three documents committed; a bm25 index on title ensured (3 artifact rows, not a replay); the same key replays the same generation; full_text with kind scalar is refused by the client before sending; a session without the ensure grant gets PermissionDenied; the list holds the index with the same definition; WHERE title MATCH "river" returns 2 rows, each with _score. First run failed at the list with 403 because the fixture principal lacked QueryIndexList; the grant was added.
acceptance commands and exact results: `cargo test -p rrd-client --test query_indexes` — 1 passed; `cargo clippy -p rrd-client --all-targets -- -D warnings` — no warnings; `cargo fmt -p rrd-client` — no change after formatting.
surfaced failures and corrections: the 403 above, a test fixture error.
checks not run and reason: the full workspace suite; candidate CI on the pull request runs it.
remaining known errors and owner: the TypeScript, Python, Go, Java and .NET SDKs were not checked for typed calls to these two operations.
full-file reread and diff review: complete.
change checklist: complete — the paths, mutation flags and actions match the catalogue and engine; identity checks on both answers; journal and indexes updated
roadmap/POA&M status change, or explicit none: none
pull request, CI run, and merge evidence: recorded on the pull request for branch claude/project-thread-icfle4
```

## Links

- [RRFlow 1.0 roadmap](../../../roadmap/rrflow-1.0.md)
- [Connectome client contract](../../../reference/client/connectome.md)
