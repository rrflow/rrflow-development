# ADR-0017: A project's existing tables are found in its files and shown with what declares them

**Status:** proposed architecture decision. The outcome is the owner's direction of 2027-01-01; the design is the session's, and work goes on with it until the owner changes it. Not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0017-a-projects-existing-tables-are-found`
**Owner:** how the tables and columns a project already has are found, what is stored about them, and what RRFlow does not do with them
**Decision date:** 2027-01-01

## Context

The direction: the tables and columns that already exist for a project are visible in Connectome once it is loaded. Today nothing finds them. No SQL file, migration or SQLite file is read, and no file that describes tables for an object mapper.

## Decision

1. **Loading looks for declarations of tables** in the files it reads anyway: SQL text; migration folders, in the order their names give, without the files that undo one; SQLite database files, known by their header; and the schema files of object mappers. Every reader is native Rust, and each kind is one module. Files that Git ignores are not looked at, and the screen says so where nothing was found.
2. **What is stored** is a record for each table and each column, a relation from the file to the table it declares, and a relation from a table to the one it refers to. Each names its path, its line and its SQL dialect.
3. **Migrations are added up.** What is shown is the state after all of them, and each table and column names the migration that made it and the one that last changed it. SQL is read statement by statement: one that cannot be read does not take its file with it. It is shown with its path and line, and the table it would have created, changed or dropped is marked as uncertain.
4. **Nothing of the project is changed, and nothing is connected to.** A running database server is reached only through an adapter that the owner turns on (D-06, [ADR-0013](0013-adapters-for-outside-systems.md)).
5. **Rows of a SQLite file are read from the file when somebody asks,** a page at a time. They are not copied into RRFlow. They are the project's source, often with people's data in it, so reading them needs the right to read that source file and not only the right to see tables.
6. **They are shown beside the project's application database** ([ADR-0016](0016-the-application-database-comes-first-as-a-library.md)), each marked with where it comes from: declared in the project's files, held in a database file, or held in rrflowDB.
7. **Files first, mappers after.** The first readers are SQL, migrations, SQLite files and the Prisma schema, which is a small language of its own. Mappers that declare tables in code follow, one module each.

## Consequences

- Tables become part of the project's links: a file that declares a table, and the tables it refers to, are neighbours, so they also get a place on the vector map.
- A project whose tables exist only in a running server shows none until an adapter is turned on, and the screen says why.
- Creating the same tables in rrflowDB from a declaration is a later act of its own, started by a person.

**What proves it.** [Lemmy](https://github.com/LemmyNet/lemmy) at `367901fb` is loaded: 1,496 files and 352 SQL migrations. Its file `crates/db_schema_file/src/schema.rs` is printed from the real database by the project's own tool after all of them and lists 56 tables. The tables and columns found in the migrations must be those, but for the one table that the project's setting leaves out of the file. That needs no database server. A SQLite file written by another program is opened, and its tables, columns and first rows are compared with that program's own answer.

## Rejected alternatives

- **Connecting to the project's database at load.** It needs credentials, reaches outside the project, and fails when the server is not running.
- **Reading each migration as a table of its own.** A table changed by forty migrations would be shown forty times.

## Links

- [The baseline plan](../plans/project-baseline.md), package 4; [ADR-0014](0014-a-project-of-any-size-loads.md)
- [Gate D](../../docs/roadmap/rrflow-1.0/gate-d.md), D-05 and D-06
