# rrflowDB: the decisions that bind it

**Status:** active link list
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb/decisions`
**Owner:** which decision records bind rrflowDB

| Decision | What it binds here |
|---|---|
| [ADR-0001](../../decisions/0001-single-engine-authority.md): one engine authority | rrflowDB is a part of the one engine, never a second database |
| [ADR-0007](../../decisions/0007-rrflowdb-postgresql-compatibility.md): rrflowDB is PostgreSQL-compatible | the surface of the application database; not work of the alpha |
| [ADR-0008](../../decisions/0008-project-context-store-and-application-database.md): a context store and an application database | the system catalog, the two stores, the wall between them |
| [ADR-0009](../../decisions/0009-agent-branches-and-merge.md): agents write in branches | branches of the context store, and the merge |
