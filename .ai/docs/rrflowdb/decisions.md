# rrflowDB: the decisions that bind it

**Status:** active link list
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb/decisions`
**Owner:** which decision records bind rrflowDB

| Decision | What it binds here |
|---|---|
| [ADR-0001](../../decisions/0001-single-engine-authority.md): one engine authority | rrflowDB is a part of the one engine, never a second database |
| [ADR-0007](../../decisions/0007-rrflowdb-postgresql-compatibility.md): rrflowDB is PostgreSQL-compatible | the surface of the application database; its network connection comes after its tables |
| [ADR-0008](../../decisions/0008-project-context-store-and-application-database.md): a context store and an application database | the system catalog, the two stores, the wall between them |
| [ADR-0016](../../decisions/0016-the-application-database-comes-first-as-a-library.md): the application database comes first as a library (proposed) | `rrflow/db` opens a database from a folder; the order of what follows |
| [ADR-0018](../../decisions/0018-upkeep-beside-the-writer.md): upkeep beside the writer (proposed) | what one commit writes for a record and a relation |
| [ADR-0009](../../decisions/0009-agent-branches-and-merge.md): agents write in branches | branches of the context store, and the merge |
