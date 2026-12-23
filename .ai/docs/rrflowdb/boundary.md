# rrflowDB: the plumbing

**Status:** active boundary contract; the ownership line is the owner's answer of 2026-12-23, the code does not match it yet
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb/boundary`
**Owner:** what rrflowDB owns, what it may use, and what crosses its edge

Code: [`rrflow/db/`](../../../rrflow/db/Cargo.toml). Brief: [README.md](README.md).

## Owns

The owner, 2026-12-23: rrflowDB is "the database as a whole".

| It owns | In plain words |
|---|---|
| The system catalog | which stores a project has: its project context store, its application database ([ADR-0008](../../decisions/0008-project-context-store-and-application-database.md)) |
| The commit across kinds of data | a record, its relations, its vectors and the objects it names become visible together or not at all |
| Backup, restore and archive | a project's state written out, checked, and brought back |
| Branches and their merge | an agent's branch, and bringing what it wrote back ([ADR-0009](../../decisions/0009-agent-branches-and-merge.md)) |
| The PostgreSQL surface, later | what the project's own software connects to ([ADR-0007](../../decisions/0007-rrflowdb-postgresql-compatibility.md)) |

## Does not own

| Not its | Whose |
|---|---|
| Bytes on disk | [rrflowLSM](../rrflowlsm/README.md) |
| Keys and the spaces they live in | rrflowKV |
| Time, read stamps, conflicts | rrflowTX |
| Working memory | rrflowMX |
| Cold history | rrflowCLD |
| The query language, planning, execution | rrflowQL |

## May use

Every boundary in the table above ([the framework](../../../docs/architecture/code-structure-and-conventions.md), section 1.2).

## What comes in and goes out

| In | Out |
|---|---|
| A commit of mutations, from the daemon | one atomic set of keys in a store, with its receipt |
| A request to back up or archive a store | files with their digests, and a catalogue entry |
| A backup to restore | a new store root, with its indexes filled |
| A branch to merge | the branch's commits admitted after the project's own, or a refusal that names the conflicting commit |

## Limits

- A merge is refused whole when the branch and the project wrote the same record, relation or claim since the branch started. Nothing is merged silently.
- A restore fills each index a page of records to a transaction, so a project of any size fits.
- No transaction spans a project's two stores.
