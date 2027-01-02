# rrflowDB: what is built

**Status:** active status; each line names how it was shown
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowdb/status`
**Owner:** what of rrflowDB is built, what is not, and the evidence for each

Code: [`rrflow/db/`](../../../rrflow/db/Cargo.toml). Brief: [README.md](README.md). The plumbing: [boundary.md](boundary.md).

## Built

| What | Shown by |
|---|---|
| The storage coordinator: a record and the objects it names in one commit | `rrflow/db/tests/unified_data.rs` |
| Logical archive: export, inspect, restore into a new root | `rrflow/db/tests/logical_archive.rs`, `logical_archive_resilience.rs` |
| Application backup and restore with a catalogue | `rrflow/db/tests/backup_catalogue.rs` |
| A restore that fills the project's indexes | `rrflow/kv/tests/index_restore.rs`; run on a clone of this repository, 128,961 commits, on 2026-12-21 |
| A branch merged into the store it started from | `rrflow/db/tests/fold.rs`; run with three processes on a clone of this repository on 2026-12-21 |

## Not built

| What | Why it matters |
|---|---|
| **The layering.** The commit, the repositories and the read paths are still in `rrflow/kv`, and five crates that should be beneath rrflowDB depend on it | rrflowDB cannot own "the commit across kinds of data" while that code is elsewhere ([the framework](../../../docs/architecture/code-structure-and-conventions.md), section 4, package 7) |
| The system catalog | a project has one store today; nothing lists stores |
| The application database: tables, columns, rows and SQL, opened by a program or through the engine | part of the baseline since 2027-01-01 ([ADR-0016](../../decisions/0016-the-application-database-comes-first-as-a-library.md)); package 4 of [the plan](../../plans/project-baseline.md) |
| The PostgreSQL connection | [ADR-0007](../../decisions/0007-rrflowdb-postgresql-compatibility.md); after the tables |
| A merge into a running project; a branch that catches up; a conflict resolved | [ADR-0009](../../decisions/0009-agent-branches-and-merge.md) |
| Its words in code | the code says `fold` and `worker` where the adopted terms are merge and branch |

Open gaps with their own records: [POAM-105](../../../docs/poam/rrflow-1.0-alpha/poam-105.md), [POAM-098](../../../docs/poam/rrflow-1.0-alpha/poam-098.md).
