# Statements about the newest state read the table's current rows, page by page

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/statements-read-current-rows-20270101`

**Owner:** [Gate F](../../../roadmap/rrflow-1.0/gate-f.md) (F-01, F-02); [Gate C](../../../roadmap/rrflow-1.0/gate-c.md) (C-04) for what a commit keeps

**Starting revision:** `ca4d2f5dd` on `development/main`

## Change brief

**Outcome.** OBJ-05 and OBJ-07 of [the alpha objectives](../../../objectives/rrflow-1.0-alpha.md): a project of any size can be asked. It is package 1 of [the project baseline](../../../../.ai/plans/project-baseline.md) and is planned in [answers at the size of a real project](../../../../.ai/plans/answers-at-project-size.md), whose sections 3.1 to 3.3 hold every decision, place and failing test.

**Before.** A statement over a table copied every version of every row into memory before it had a plan, and read them again to run it: about six keys a row, each with its proof. `LIMIT`, filters, sorting and counting came afterwards. On this repository five rows of a table took 0.2 to 2.5 seconds, and the same question about 74,493 symbols was refused after 6 seconds. An index answered only from the time of its own last change on; asked one millisecond earlier, the whole table was read instead and the statement refused after 4 seconds.

**After.**

| Place | Change |
|---|---|
| The store, with each commit | keeps for every record and relation table its rows, copies and bytes, its newest start, end and retirement, and the cursor of its last change (`rrflow/kv/src/access/table_statistics.rs`). One place writes them, so a restore, a replay and a merged branch get them too |
| The store, reading | gives the current copies of a table in pages under one stamp and budget, and one identity's newest version with its proof (`access/versioned_read/current.rs`) |
| The store's format | `RRKV0002`. A store made by an earlier build is refused with a sentence that says so; there is no conversion |
| Binding and planning | choose the path in the snapshot the statement runs on, from the table's kept times: the number of rows, an index kept at commit, the current copies, or the versions (`rrflow/ql/src/plan/current_rows.rs`) |
| Evaluation | the library asks for a page when it needs one and stops when the statement has its rows (`fusion/stream.rs`, `execute/current_rows.rs`). Each returned row is read again as its version, with its proof, and compared. A pass over a whole table compares what it met with what the commits kept |
| The language | `AT VALID NOW`: the engine's clock, one moment for a statement and its subqueries, returned as `valid_at`. A live query, an index definition and GraphQL take a number |
| The engine | runs every statement, live poll and index build on one snapshot, so that what was planned is what is read while others commit |
| The schema read | gives each table's rows, its bytes and the time from which both hold |
| `rrflow verify --level full` | counts every table again from its versions and names each that differs |
| `scripts/dev/land.py` | builds the checks without debug information, as CI did. With it, linking one test program took over 5 GB, and one example did not link |
| `scripts/dev/prompt_log.py` | the check for quoted prompts reads the published text once instead of searching the tree for each phrase: 34 seconds instead of an hour, and no crash on a character Windows cannot print |

**Failure oracle.** The cases 1 to 24 of section 3.3 of the plan. The ones that matter most: the same statement by this path and over the versions gives the same rows at every time named in the commits and one before and after it; 200 statements answer from the path they planned while another thread commits; an altered or missing copy is refused, never returned; a caller with a row policy learns no number or time of the table.

**Stop conditions.** An answer that differs between the two paths; a path chosen other than by the kept times; a number of the table in a plan or a refusal.

## Files read

Complete: the files this change creates or rewrites under `rrflow/kv/src/access/`, `rrflow/kv/src/repository/runtime/`, `rrflow/ql/src/` and their tests; `rrflow/kv/src/snapshot.rs`; `rrd/engine/src/engine/{query,data,clock,error,retrieval,retrieval_query}.rs` and the folders beside them.

In part: `rrflow/kv/src/hot/`, `rrflow/kv/src/keyspaces/`, `rrd/contract/src/{query,data,read,operation_reference}.rs`, `rrd/engine/src/engine/installation/`, `rrflow/cli/src/`, the streaming table, sorting and limit code of the query library at the locked version.

Not read: the cold store, the vector index, the replication crate beyond its storage test.

## What building it found

- A record that is put and retired in one commit left no trace in the indexes, so an index answered a time in between as if the record had never been. A record with an end switched its table's text index off for good. Both are repaired: an index keeps no time of its own, and the table's kept times decide.
- A stored function in a projection ran for every row the statement looked at. It now runs for the rows that are returned.
- A vector computed from a record was stored although the record had changed after it was read. The rule for a writer that read an older state compared only what a commit writes, on `main` since 2026-12-19, and one test of `rrflow-inference` failed since then without being seen: the landing command compiles the crates that depend on a changed one and does not run their tests. This package ran the whole workspace. The rule now also compares the subject of a vector that names its provenance (`rrflow/kv/src/access/semantic_commit/conflicts.rs`); a vector supplied without one is taken as before.
- An answer's evidence still tells a caller with a row policy how large a table is (POAM-105, item 44).
- A commit to a table with a unique property reads the whole table (item 43). Ensuring a materialized index at a new time builds it again (item 45). An index asked for through the public operation still stores its whole result as one value (item 24).
- `kind`, like `id`, is answered by the built-in column, so a record's own property of that name cannot be read. Package 2 names its field `form` for that reason.

## Evidence

| Command | Result |
|---|---|
| the tests of the whole workspace, 295 programs, each run once | 2,641 passed in 318 seconds. Two of the lab's network tests (`lab/systems/tests/adapters.rs`) ended in a timeout: this machine loses packets on its own loopback for one block of ports in sixteen, because of a network driver of 2019 outside this repository. Run again 20 times outside that block, the program passed each time; inside it, it failed again |
| `cargo clippy --workspace --all-targets -- -D warnings` | no warning, in 78 seconds |
| `python scripts/dev/land.py check` | its result is in the pull request |
| the served engine on a clean clone of this repository | loaded in 373 seconds; then the table below. `rrflow verify --level full` on that store: passed, 10 tables counted again from their versions, none differs, 33 seconds |

The release build of this package, served on a clean clone of this repository at `cfc1a373b` (4,754 entries, 1,705 files read, 75,909 symbols, 15,651 pieces of text, 6,313 links between files), each statement asked seven times over HTTP. The figures before are the build of the same day without this package, on this checkout.

| Statement about the newest state | Before | Now, in the middle | Longest |
|---|---|---|---|
| five symbols | refused after 6,150 ms | 6.4 ms | 18.4 ms |
| five pieces of text | 1,698 ms | 6.8 ms | 7.8 ms |
| five spans | 2,534 ms | 6.1 ms | 7.0 ms |
| five entries of the tree | 508 ms | 6.6 ms | 7.5 ms |
| five read files | 206 ms | 6.9 ms | 7.2 ms |
| the number of rows of any of the eight tables | refused, or seconds | 4.5 to 5.1 ms | 5.9 ms |
| symbols counted by role, 75,909 rows read | refused | 674 ms | 718 ms |
| text search, five pieces | 24 ms | 23 ms | 37 ms |
| a symbol by name | 9 to 51 ms | 15 ms | 96 ms |
| the same one millisecond before the table's newest row | refused after 4,094 ms | 37 ms | 42 ms |

## Not proven

- Speed beside other databases. No comparison was run; the owner runs those from the lab module when it exists.
- Statements about an earlier moment, joins, walks over relations, events, series, geo values, vectors and claims. They read as before.
- What a total must prove is [the owner's question](../../../../.ai/questions/2027-01-01-answers-about-the-newest-state.md). The work went on with its first option: totals come from the copies, and `verify --level full` counts again.

## Roadmap and POA&M

F-01 and F-02 stay open: one provider streams, over one kind of source. [POAM-004](../../../poam/rrflow-1.0-alpha/poam-004.md) is reduced, [POAM-075](../../../poam/rrflow-1.0-alpha/poam-075.md) is brought up to date, and [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md) has items 5 and 27 answered in the engine, 26 and 36 in part, and three new ones.
