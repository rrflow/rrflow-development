# RRFlow components

**Status:** active component-reference index
**Coordinate:** `rrflow://rrflow-instance/data/reference-index/components`
**Owner:** one page for each component of the deconstructed database; linked from `docs/reference/README.md`

Owner, 2026-12-03: "we better have clear documentation for each major module that makes up the deconstructed database."

Each page answers the same questions in the same order: what the component is, as the owner direction records state it and as the crate does; what it owns and may use, beside what the code does; its public surface; how a write and a read pass through it; its settings; what it is compared with and who is ahead; how it is proven; what is not built; and what was read to write the page. The [framework](../../architecture/code-structure-and-conventions.md), 1.2, owns the list of components, and the generated [workspace map](../../architecture/workspace-map.md) lists every crate.

A page describes `main` at the revision in its status line. It is corrected in the pull request that changes what it describes.

| Subject | Durable warp | Checkout record | State |
|---|---|---|---|
| The components running as one engine | [`rrflow://rrflow-instance/data/reference/components/one-engine`](rrflow://rrflow-instance/data/reference/components/one-engine) | [`one-engine.md`](one-engine.md) | one query and one write through every component; rrflowCLD, rrflowCX and rrflowMX are on neither path |
| rrflowLSM, hot disk persistence | [`rrflow://rrflow-instance/data/reference/components/rrflowlsm`](rrflow://rrflow-instance/data/reference/components/rrflowlsm) | [`rrflowlsm.md`](rrflowlsm.md) | built; one writer; 43 of Fjall's 84 capabilities; behind Fjall at one million claims |
| rrflowCLD, cold columnar storage | [`rrflow://rrflow-instance/data/reference/components/rrflowcld`](rrflow://rrflow-instance/data/reference/components/rrflowcld) | [`rrflowcld.md`](rrflowcld.md) | a format of its own beside Parquet and Vortex; the install still writes Parquet; read by no query |
| rrflowMX, in-memory working state | [`rrflow://rrflow-instance/data/reference/components/rrflowmx`](rrflow://rrflow-instance/data/reference/components/rrflowmx) | [`rrflowmx.md`](rrflowmx.md) | a reference store for tests; what it is meant to be is undecided |
| rrflowTX, the transaction contract | [`rrflow://rrflow-instance/data/reference/components/rrflowtx`](rrflow://rrflow-instance/data/reference/components/rrflowtx) | [`rrflowtx.md`](rrflowtx.md) | snapshot isolation, one commit at a time; assigns no transaction time |
| rrflowKV, the key-value store | [`rrflow://rrflow-instance/data/reference/components/rrflowkv`](rrflow://rrflow-instance/data/reference/components/rrflowkv) | [`rrflowkv.md`](rrflowkv.md) | not a crate: a module of rrflowDB over the hot tier only |
| rrflowDS, the cluster | [`rrflow://rrflow-instance/data/reference/components/rrflowds`](rrflow://rrflow-instance/data/reference/components/rrflowds) | [`rrflowds.md`](rrflowds.md) | contracts and a simulator; no clustered server |
| rrflowCX, the knowledge paths | [`rrflow://rrflow-instance/data/reference/components/rrflowcx`](rrflow://rrflow-instance/data/reference/components/rrflowcx) | [`rrflowcx.md`](rrflowcx.md) | one optional adapter to one kind of store; nothing a query chooses |
| rrflowQL, the query language | [`rrflow://rrflow-instance/data/reference/components/rrflowql`](rrflow://rrflow-instance/data/reference/components/rrflowql) | [`rrflowql.md`](rrflowql.md) | built, with ordering and counting since 2026-12-02; no grouping or sums |
| Capability coverage beside each competitor | [`rrflow://rrflow-instance/data/reference/components/capability-coverage`](rrflow://rrflow-instance/data/reference/components/capability-coverage) | [`capability-coverage.md`](capability-coverage.md) | rrflowQL measured against SurrealQL: 16 built, 15 partial, 23 missing, 2 rejected; rrflowMX and rrflowTX not yet measured |
| rrflowDB, the database | [`rrflow://rrflow-instance/data/reference/components/rrflowdb`](rrflow://rrflow-instance/data/reference/components/rrflowdb) | [`rrflowdb.md`](rrflowdb.md) | built as the semantic store; not yet the coordinator on top; no PostgreSQL protocol or SQL |
| Vector search and TurboQuant | [`rrflow://rrflow-instance/data/reference/components/vector-search`](rrflow://rrflow-instance/data/reference/components/vector-search) | [`vector-search.md`](vector-search.md) | built; exact by default; behind Qdrant by twelve times or more |
