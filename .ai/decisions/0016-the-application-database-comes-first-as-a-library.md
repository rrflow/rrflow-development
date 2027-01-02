# ADR-0016: The application database is part of the baseline, and it is a library before it is a server

**Status:** proposed architecture decision. That tables and columns belong to the baseline is the owner's direction of 2027-01-01; the order and the design are the session's, and work goes on with them until the owner changes them. Not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0016-the-application-database-comes-first-as-a-library`
**Owner:** what of rrflowDB's own tables is built first, and in which order the ways to reach them follow
**Decision date:** 2027-01-01

## Context

[ADR-0008](0008-project-context-store-and-application-database.md) gives a project an application database: its own tables and rows, in a store of their own. [ADR-0007](0007-rrflowdb-postgresql-compatibility.md) gives that database a PostgreSQL surface, and on 2026-12-21 both were set behind the alpha. The direction of 2027-01-01 moves the tables forward: a project's rrflowDB, with tables and columns, native in Rust and usable the way SQLite is, belongs to the baseline and shows in Connectome.

What exists (read in the code that day): declared record types with typed fields, required and unique marks; rows written whole through transactions; no float, bytes, date or time value; no declared key, no default; no SQL text read anywhere; one store for each engine; and `rrflow/db` offers nothing to open.

## Decision

1. **The order is turned around.** First the database as a Rust library, in `rrflow/db`: a program opens a folder, creates tables, writes and reads rows, and closes it, with no server and no other part of the engine. Then the engine's own operations and Connectome on the same session object. The PostgreSQL protocol comes last, as a listener in front of that session. ADR-0007 stands as the later step. This is the first place in [the research](../docs/rrflowdb/research/postgresql-surface-architecture-research.md), carried out.
2. **A table is what a database engineer expects:** named columns with types, `NOT NULL`, defaults, a primary key, unique columns, references to other tables; a column can be added, renamed and dropped without reading or writing its rows. A table and its key become visible in one commit.
3. **A row stays one of the engine's records** with a fixed identity of its own. Its declared key, and every unique column, is an entry in a unique index under the key's values alone, so two writers that add the same key collide and one of them is refused ([the research](../docs/rrflowdb/research/relational-store-architecture-research.md), first place). The mark `unique` that a property can carry today is not used for it, because it reads the whole table at each commit. A reference is checked inside the commit too, through the indexes of both sides; checked beside it, a child could be added while another program deletes its parent.
4. **SQL is the language of this database,** answered by the same execution, indexes and stores as rrflowQL. Its text is read by the SQL parser library that the lock file already names and no build compiles yet, behind one module (`rrflow/ql/src/sql/`), so that it can be replaced. Statements that define tables and write rows are ours. For `SELECT`, the package first measures the SQL planner that comes with the execution library in use against the recorded statements, because rrflowQL's own query tree holds one join only. A statement that is not supported is refused by its name; nothing is accepted and ignored.
5. **The first types** are whole numbers of 32 and 64 bits, floating point, exact decimals, text, bytes, true/false, date, time and timestamp, UUID and JSON.
6. **It is a store of its own** in the project's RRFlow folder, listed in the system catalog, and it opens without the context store (ADR-0008, points 1 and 2). A project may have several; each is an application database in the sense of ADR-0008.
7. **Who guards it depends on who opens it, and the documentation says so.** Served by the engine it needs a session, every change is in the audit chain, and [ADR-0001](0001-single-engine-authority.md) holds as for everything the engine serves; when the engine cannot read its grants it refuses. Opened as a folder by a program of the owner's, it is guarded by the rights on the files and by nothing else. ADR-0001 is about the store that the engine serves, the project's context; a database that a program opens by itself is that program's. Only one of the two has it open at a time, and the other is told so by name.
8. **Connectome shows it beside the tables found in the project** ([ADR-0017](0017-a-projects-existing-tables-are-found.md)): databases, tables, columns, rows, and a place to run a statement.

## Consequences

- The value types of `rrflow/core` grow by six (floating point, bytes, date, time, timestamp, UUID), and every place that matches on them with it: the contract, the SDKs and Connectome. That crate may only shrink, so as many lines leave it first; its limit is not raised.
- One engine holds more than one store for a project. Backup, restore, upgrade and removal name which one they act on.
- "Usable like SQLite" is about how it is opened and used. RRFlow's files are not SQLite files. Reading a SQLite file is ADR-0017; compatibility with SQLite's own programming interface is H-12 and not part of this.

**What proves it.** A program outside this repository's workspace opens a database, runs the statements of a list, is killed in the middle of a write, opens it again and finds every committed row and no other. The answers are compared with those PostgreSQL 18.6 gave to the same statements, which this repository already holds as files (`eval/compatibility/postgresql-core-1`), so no PostgreSQL is needed to run the check. The number of recorded cases answered is published; it is 0 today.

## Rejected alternatives

- **The network protocol first.** It shows a connection before there is a table worth connecting to.
- **The session inside `rrd/engine`,** as the research placed it. A program that wants a database in a file would then carry the whole engine.
- **Tables inside the context store.** ADR-0008 refused one store with two areas, for reasons that still hold.
- **A SQL parser written here first.** It is long work that shows nobody a table. The library is pure Rust, and replacing it later changes one module.

## Links

- [The baseline plan](../plans/project-baseline.md), package 4; [the plan for memories, tables and vectors](../docs/rrflowdb/plans/memories-tables-vectors-pure-rust.md), part 4
- [Gate H](../../docs/roadmap/rrflow-1.0/gate-h.md), H-08 and H-12
