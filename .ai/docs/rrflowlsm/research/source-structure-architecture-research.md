# The source folders of rrflowLSM and rrflowDB: architecture research

**Status:** active research; it ranks ways to build and decides nothing
**Coordinate:** `rrflow://rrflow-instance/data/boundary/rrflowlsm/research/source-structure`
**Owner:** research on one question, 2027-01-01; a decision is the owner's and is held by a decision record
**Method:** researched independently from 3 sides (primary-sources, trend, fit), collapsed into one ranking, and the claims it rests on checked at their sources by another session ([the workflow](../../../workflows/research/README.md))

## Question

That the structure changes is decided: the owner required rrflowLSM's code modular and nested and its notes turned into one decision record (2026-12-21), the boundaries aligned (2026-12-20), and a narrow named interface in front of rrflowLSM, which stays the project's own code (2026-12-21; not built). Leaving the source as it is is therefore not an avenue. The framework fixes the shape of a crate and pattern.toml the names in a boundary's record folder, so the record half has one way once the owner confirms the pattern, which is still waiting. Open is the source: which subject folders and names rrflow/lsm/src gets in place of 28 top-level entries, where the narrow interface sits and whether it lands with the regrouping or before it, whether one crate stays one, and what rrflow/db/src becomes as the commit, the repositories and the read paths arrive from rrflow/kv (framework, package 7) beside the catalog, branches and merge.

## In brief

Move the storage engine's files into subject folders first, in one step that changes no behaviour. Cut its narrow interface (the short list of names other code may use) later, together with the new commit path (how a write becomes permanent).

Other code cannot see inside the storage crate (one Rust package), so moving files should break nothing outside it. The interface depends on how several agents will write at once, which is still being decided. All three researchers put splitting the engine into several crates last. Two other engines declined or undid such a split in 2025 and 2026.

rrflowDB gains folders for the catalog, the commit and branches. The PostgreSQL language and server stay outside it. Our records disagree on where the code that reads stored records belongs, so that question goes to you.

Repair comes first: two steps of the full check look for tests in the wrong crate, and the fuzz tests (random-input tests) cannot be built.

Nothing was compiled. The counts are text searches, which the first measurement checks with the compiler.

## What the check changed

8 confirmed, 2 refuted; the ranking holds.

The order holds. With K1's conclusion and K5 corrected, regroup-then-interface stays first: the move changes no calling crate's Rust code, and the interface still waits on the commit path. split-crates stays last. These parts of the text have to change.

1. regroup-then-interface, the proof. \"The same tests passing\" is not enough as written. The move must also edit the rrd-engine architecture test that opens src/batch.rs and three other files by path, and any of the four CI filters whose module is renamed. The drift check does not read those filters today, so a renamed module would let a CI step pass with no test run. The proof should be the list of test names before and after with paths mapped, which .ai/plans/engine-restructure.md:173 already asks for, and no filter that runs zero tests.

2. regroup-then-interface, the timing. Only the interface depends on the commit-path decision; the move does not. That research is not settled: .ai/runs/wf_0bab7644-edc.md:27 says its ranking does not hold as it stands. Waiting for it saves moving a few files twice, but it is a choice, not a dependency.

3. regroup-then-interface, the interface. \"About 25 concrete types\" is a target, not a measurement. Non-test code outside the crate uses 45 of the 134 names today, so reaching 25 needs redesign and not only narrowing. \"One implementation needs no trait\" must also be squared with the option the owner chose on 2026-12-21, that the store can be reorganised \"or another put behind it, without touching the rest\" (.ai/questions/2026-12-21-adapters-and-decisions.md:27). Line 31 of that page told the owner the interface is what makes the clean-up possible. Rank 1 reverses that order, so the owner should be told.

4. language-around-one-core. A named write surface in rrflowKV is not the only thing needed before the commit can move. rrflow-ds, which sits beneath rrflow-db, calls the semantic commit planner (rrflow/ds/src/openraft_adapter/apply.rs:139 and 144, and state_machine.rs:259 beside it). rrflowKV's own runtime repository and branch merge call it too (rrflow/kv/src/repository/runtime/commits.rs:84, 119 and 175, and fold.rs:129 beside it). So the write half of that repository has to move with the commit, and rrflow-ds needs another way to get its plan. Also, only rrflow-ql, rrflow-vector and rrflow-ds sit beneath rrflow-db: architecture.toml lists rrflow-engram and rrflow-security after it, so they may use it. What those three call still has to stay in rrflowKV, so the conclusion about repositories stands.

5. split-crates. The SlateDB sentence is about a crate for the interface, so it speaks for keeping the narrow interface inside the storage crate, not against a log crate. Fjall is evidence on both sides. The log does not use segment, manifest or memtable types. What keeps this avenue last is the owner's table of one crate for each component, the types that segment, manifest and memtable share, and that waiting loses nothing.

6. interface-first and one-pass-regroup. Their counts reproduce: 28 of the 38 files that name the crate, and nine files with 5,399 lines. One of the nine is a fuzz target, so it cannot become a unit test.

Corrected statements:

- In rrflow/lsm/src/lib.rs every module is private except `filesystem` and, with the crash-test feature, `crash_test`. The file re-exports 134 names at the crate's root by default and 12 more with the physical-policy-lab feature, beside two functions of its own. As long as `filesystem`, `crash_test`, those two functions and these names stay, moving files inside the crate changes no Rust path that a calling crate uses. It does change file paths and test-module paths that code outside names: one architecture test in rrd-engine opens four source files by path, scripts/ci/build_execution_inventory.py lists 15 by hand (four of them already gone), and four CI test filters name modules.
- SlateDB's RFC 0030 names a separate crate for the write-ahead log's trait definitions, that is, for the interface, among its rejected alternatives. Its reasons are that the manifest definitions and RowEntry would have to move out of the engine's crate, and that implementors would import slatedb anyway. It does not consider a separate crate for the log itself. Lines 798-799 keep both the traits and the native log in the `wal` module of the one crate.

## Options, ranked

The order and its reasons are as they were before the check; read them with the section above.

### 1. Move the files once with no change in behaviour; cut the narrow interface in the commit-path package

Two researchers reached this separately; primary-sources called it move-only-then-narrow. The move needs no interface: every module but `filesystem` is private, so moving files changes no path a caller can name (K1). The interface does need the commit-path decision: every write takes the store exclusively, the conflict check sits inside rrflowLSM, and staged writes exist in two types (K2). A move on its own can be proven by the same tests passing before and after, and it is what the framework asks for (K3). rrflow/lsm stays one crate. Beside lib, error and config it gets store, wal, memtable, segment, scan, manifest, compaction, flush, recovery, snapshot, transaction, filesystem and dev. A subject keeps its own limits in its own config.rs. In the second package the exported names fall from 134 to about 25 concrete types; one implementation needs no trait. The move lands once the commit-path record exists and before that path's code is written, so few files move twice.

**Where it is heading.** Steady outside, rising here. Outside, moves are kept apart from behaviour changes: SlateDB moved its log's files in a change of their own on 2026-08-17 (19 files, +610/-552), three weeks after the change that introduced the log's interface (2026-07-28). Storage cores are being joined, not divided: Fjall folded its value-log crate back into lsm-tree (repository last pushed 2025-09-05). Here, files over the size limit fell from 103 (2026-11-13, fit's count) to 1, and no mod.rs is left since 2026-12-20. rrflowLSM's five path attributes and one misnamed settings file have not moved since 2026-11-28. The crate is quiet: one change, on 2026-12-17, since it took its present path on 2026-11-27.

**First step here.** Write .ai/docs/rrflowlsm/plans/source-structure.md: one row for each of the 81 files with its new place, the seven types that move below their users, and the baseline figures. Change the framework first, in its own pull request (docs/architecture/code-structure-and-conventions.md). Section 4 has no row for rrflow/lsm: add one for the move and one for the interface, so the second cannot drop out of sight. Section 1.3 has no place for fuzz/ and does not say that dev/ may be compiled for tests. Step 1 of the plan is a repair, before any file moves. Teach workflow_selectors in scripts/ci/selected_tests.py to read a filter on a line without ` -- `, a filter used with --lib, and a line with two --test targets. scripts/ci/check_selected_tests.py should then fail on two steps of the full run that ask rrflow-kv for tests now in rrflow/db/tests. Correct them at .github/workflows/ci-reusable.yml:159 and :271 and at scripts/ci/check_workflow.py:1273. Give rrflow/lsm/fuzz/Cargo.toml a path dependency on rrflow-lsm; cargo cannot parse that manifest today (I ran it).

**Proof.** On Windows and on Linux: `cargo test -p rrflow-lsm --locked -- --list` before and after shows the same tests under their mapped names. `cargo check --workspace --all-targets --all-features --locked` passes with no product file changed outside rrflow/lsm; one structure test follows batch.rs to its new path. `cargo test -p rrd-engine --locked --test workspace_architecture` passes, and so do check_selected_tests.py, check_read_closure.py and check_code_shape.py in scripts/ci, with rrflow/lsm gone from code_shape_baseline.json. Speed: `cargo run --release --locked -p rrflow-kv --example engine_benchmark -- --trials 9 --operations 70000 --batch-size 128 --reads 2048 --read-width 64 --write-path-diagnostics --output <file>` twice before and once after; the later run lies within the gap between the first two. scripts/dev/real_project/store_proof.py passes every step against a release build serving a clone of this repository (by its own header a working check, not a speed measure). The normal candidate run covers only Linux with default features, so the other checks are run by hand and the full matrix after the merge.

### 2. The rrflowDB half, to go with number 1: catalog, commit and branch beside archive and backup, with the PostgreSQL language and server outside

This answers the other half of the question and is not a rival to number 1. The owner's answer of 2026-12-23 gives rrflowDB the system catalog, the commit across kinds of data, branches and their merge, backup, restore and archive (K10). So rrflow/db/src becomes lib, error, config, catalog, commit, branch, archive and backup; it has no error.rs and no config.rs today. SQL parsing stays in rrflow/ql and the listener in rrd/server, as the PostgreSQL contract already says. A `table` subject waits for the relational-store decision. The trend lens also put repositories and reads here. The code speaks against that: rrflow-ql, rrflow-vector, rrflow-engram, rrflow-security and rrflow-ds call the repositories and sit below rrflow-db. Before the commit can move, rrflowKV must offer a named write surface, because the commit uses a key grammar that is private to rrflowKV.

**Where it is heading.** Rising, but resting on one young project. Turso added PostgreSQL as a folder beside one core on 2026-07-16 (about 2,425 commits by 2026-12-30), and on 2026-11-23 moved its syntax tree out of its first parser so that the core depends on no parser. Long-lived databases use the same subject names (catalog, storage, parser, executor). Here rrflow/db returned as a crate on 2026-12-20 with four subjects.

**First step here.** Add a page under .ai/questions/ that puts one conflict to the owner: do the repositories and read paths stay in rrflow/kv (.ai/plans/engine-restructure.md, section 5 item 4; architecture.toml) or go to rrflow/db (framework section 4, row 7)? Put the compiler's answer on the page: on a scratch branch move rrflow/kv/src/access/semantic_commit.rs and its folder, then rrflow/kv/src/repository.rs and its folder, into rrflow/db/src, and count the errors in rrflow-ql, rrflow-vector, rrflow-ds, rrflow-engram and rrflow-security after each move. The first code package is then small: error.rs, config.rs, backup/capture_tests.rs under an allowed name, and the rename of fold to the adopted terms in rrflow/db/src/fold.rs and rrflow/kv/src/repository/runtime/fold.rs.

**Proof.** `cargo check --workspace --all-targets --locked` and `python scripts/ci/check_architecture.py` pass with no crate below rrflow-db naming it; `cargo test -p rrflow-db --locked` passes; `git grep -in fold -- rrflow/db/src` finds nothing. By hand, on a release build: make a branch, write the same record in the branch and in the project, merge, and read a refusal that names the commit in conflict.

### 3. One subject at a time: settled subjects first, the log and commit with their own interface last

The same destination as number 1 in more packages: narrow the exports to what callers use today, move the settled subjects, then do the log and commit when their decision exists. Its best idea is kept in number 1: the commit path's interface is named only when that decision names it. It ranks lower on fit. The framework wants a move in one pass, and the lesson of 2026-11-26 records a plan in many staged packages as a mistake made here (K3). Between packages the crate would stand half in the old shape. It is the fallback if the single move cannot be shown to change nothing.

**Where it is heading.** Rising, on two engines. Pebble gave its log an interface first on 2024-01-18 (older than eighteen months) and did the same for value separation on 2025-10-22. SlateDB went from an agreed design (2026-07-21) to the interface (2026-07-28) to moved files (2026-08-17).

**First step here.** In rrflow/lsm/src/lib.rs remove the exported names that no file outside the crate uses (41 by the fit lens's text scan, 23 of them default constants) and let the compiler correct the list. Then move manifest and segment as the first pure move.

**Proof.** After each package `cargo check --workspace --all-targets --all-features --locked` passes, the crate's own test list is unchanged, and rrflow/lsm/src/lib.rs shows the shorter list.

### 4. The narrow interface first, then the regrouping behind it

It keeps the move pure and has real precedents, and two of the three lenses put it second. But what it promises, freedom to move the inside unseen, already holds here (K1). The precedents covered one subject and had a second implementation in view; this avenue covers a whole store with one implementation. The interface would be cut around today's exclusive writes and cut again after the commit-path decision (K2), with rrflow/kv, rrflow/tx and rrflow/ds edited twice. Narrowing also touches 28 of the crate's 38 test, example and fuzz files before any visible improvement.

**Where it is heading.** Rising for an interface around one subject, above all the log (SlateDB 2026-07-28; Pebble 2024-01-18). Flat for an interface around a whole store, which is what this avenue means: TiKV's engine_traits dates from 2019-09-25 and its own text still calls it work in progress (K9). PostgreSQL's table interface, begun in March 2019, was still being extended on 2026-12-18.

**First step here.** Write .ai/docs/rrflowlsm/plans/storage-interface.md with the calls each commit-path avenue needs (append, sync, order, completion, replay, retention) side by side. Only if the lists agree, add rrflow/lsm/src/store.rs as the interface and move rrflow/kv/src/hot/, rrflow/tx/src/write_set.rs and error.rs, and rrflow/ds/src/openraft_adapter.rs onto it.

**Proof.** With every other re-export removed from lib.rs, `cargo check --workspace --all-targets --all-features --locked` passes, and `git grep -n "rrflow_lsm::" -- rrflow rrd lab` shows only the named interface and `filesystem`.

### 5. One pass that moves the files and cuts the interface together

It is right about the destination and obeys the one-pass rule. All three lenses object to the bundling: once the exported names change in the same step, the same tests passing no longer proves that the move changed nothing. Nine test files that use the crate's internals (5,399 lines) would have to become unit tests in the same change. The interface would still be cut before the commit path has said what crosses it (K2). If the owner wants a single pull request, two ordered commits, first the move and then the interface, recover most of the proof.

**Where it is heading.** Steady for the result: the Rust engines listed group their core by subject inside a crate, although SlateDB's source is still mostly flat (about 80 entries) and Fjall keeps its log and its tree in two crates. Weak for the method: the one single-sweep change found, in SurrealKV on 2025-09-02, replaced the engine and was not a pure move. SlateDB made its folders one at a time (2026-01-26 and 2026-01-28).

**First step here.** On one branch, commit the pure move first and by itself, as in number 1. Then move the files in rrflow/lsm/tests/ that use Segment, Memtable, WalWriter or ManifestStore into each subject's tests.rs, and only then shorten rrflow/lsm/src/lib.rs.

**Proof.** At the first commit, everything listed under number 1. At the last, rrflow/lsm/src/lib.rs shows about 25 exported names, `cargo check --workspace --all-targets --all-features --locked` passes, and the crate's test count is unchanged.

### 6. Split the storage engine into several crates

All three lenses put it last. The log, the segment format, the manifest and the memtable use each other's types today (K8), so a split would make internal types public, the opposite of a narrow interface. SlateDB declined a log crate for that reason (K5), and Fjall folded a separate crate back in (K6). The one measured split of a database core gained between nothing and 15 percent on warm rebuilds and lost about 6 percent on a cold build (K7). It also changes the owner's table of one crate for each component. Waiting loses nothing: after the regrouping a split is a smaller step.

**Where it is heading.** Falling inside storage engines. Fjall's value-log repository was last pushed on 2025-09-05 and is archived. SlateDB aimed at separate table and log crates in January 2026 and listed the log crate as rejected by August 2026. Turso's core split closed unmerged on 2026-09-24. The wish is still alive: SlateDB's issue 1768, for a standalone log, has been open since 2026-06-08. Splits are rising only around an engine: tools, simulators and query layers.

**First step here.** Only measure, and only after the regrouping: `cargo build --timings`, cold and after one edited line in rrflow/lsm/src/segment/page.rs and in wal.rs. If rrflow-lsm dominates, put it to the owner on a page in .ai/questions/ with the four checks a split would change: rrd/engine/tests/workspace_architecture/storage.rs:175-185, scripts/ci/check_workflow.py:518-523, the framework's section 1.2, and scripts/ci/check_architecture.py:98-103.

**Proof.** The timings page shows rrflow-lsm's share of the wait from an edit to a test result. A trial split has to cut that wait by clearly more than the 15 percent reported elsewhere, with a cold build no slower.

## Settled already in this repository

- The structure will change, rrflowLSM stays the project's own code, and one small named interface goes in front of it (owner, 2026-12-21). docs/roadmap/engine-identity-owner-direction-20261130.md:995 and :1008; .ai/questions/2026-12-21-adapters-and-decisions.md, item 1.
- The framework already fixes the names lib, error, config and tests, at most four folders below src, no mod.rs, no path attribute, settings in config.rs, and a move in one pass with nothing kept at the old path. A subject may have its own config.rs, so one file for every tunable is not required. Still open are the subject names and the order of work. docs/architecture/code-structure-and-conventions.md, sections 1.3 and 1.4.
- rrflowDB is the database as a whole: the system catalog, the commit across kinds of data, backup, restore and archive, branches and their merge. It does not own keys, time or conflicts (owner, 2026-12-23). .ai/docs/rrflowdb/boundary.md:14-29.
- The PostgreSQL contract puts SQL parsing in rrflow-ql and the listener in rrd-server, so rrflow/db needs no PostgreSQL folder now. docs/reference/protocol/postgresql.md:58-81.
- The owner has not yet confirmed the two example folders as the pattern for every boundary (question 5 in .ai/questions/2026-12-23-boundary-pattern.md is still waiting). This run should make no folder for rrflowTX or rrflowKV; a subject between components is filed where its code changes, the physical commit under rrflowlsm and the semantic commit under rrflowdb, each linking the other.
- Record names for this decision under .ai/docs/pattern.toml: .ai/docs/rrflowlsm/research/source-structure-architecture-research.md with a README.md beside it, .ai/docs/rrflowlsm/plans/source-structure.md, .ai/docs/rrflowlsm/decisions.md, and a decision record in .ai/decisions/ under the next free number, 0014.
- One crate for each component is the owner's table, so only the owner can allow a split. The storage research of 2026-09-13 names nine internal responsibilities and says they are not nine crates. docs/research/rrflowkv-rust-storage-engine-architecture-research.md:286-306.
- Pure moves have worked here: database.rs went from 3,056 to 454 lines with 253 tests passing (journal of 2026-11-14), and the key-value crate moved whole on 2026-12-08. docs/evidence/change-journals/repository/lsm-database-split-20261113.md and rrflow-kv-crate-20261208.md.
- ADR-0013 takes the Fjall baseline out of the product, so rrflow/kv/src/fjall_baseline.rs leaves rrflow/kv under any layout.
- Correction to the intake list: rrflow/lsm exports 134 names by default, 12 more with the lab feature, two functions and the filesystem module, not about ninety names.
- Correction to the intake list: nine of the eleven files in rrflow/lsm/src/database/ add methods to the one Database type; options.rs and point_index.rs do not.
- Correction to the intake list and to .ai/lessons.md:51: the Rust test direct_read_source_closure was removed on 2026-12-04 and replaced by scripts/ci/check_read_closure.py. docs/poam/rrflow-1.0-alpha/poam-099.md:42.
- Correction to .ai/docs/rrflowlsm/README.md and status.md: both say the crate links no C code. It depends on ring, which compiles C and assembly (owner record, corrected 2026-12-26).
- The shared folder .ai/docs/research/ proposed in .ai/plans/boundary-docs.md would fail scripts/ci/check_documentation.py, because every folder under .ai/docs must be a declared boundary.
- What was opened for this summary: the sources above at revision f5fd0287f on 2027-01-01, except the journal of 2026-11-14, status.md, and the count of files that extend the Database type. Those three stand as the fit lens reported them at revision 3df5beae4.

## Where the researchers agree

- One crate with its source grouped by subject is the right result. No lens argues for the flat list of 28 entries or for more crates.
- Splitting the storage engine into crates ranks last with all three, for the same reason: the log, the segments and the manifest share types that would have to become public. All three cite Fjall folding its value-log crate back into lsm-tree.
- Moving files and changing the interface should be separate steps. A pure move is proven by the same tests passing; a mixed one is not. The lenses differ only on which comes first.
- The interface around the log and the commit cannot be settled before the commit-path decision says what crosses it.
- The transaction contract in rrflow/tx cannot serve as the interface. Primary-sources and trend show that it leaves out maintenance and inspection, among others. Fit and primary-sources show that the dependency runs the wrong way: rrflow-tx uses rrflow-lsm (architecture.toml:79-107), so the interface belongs at the root of rrflow-lsm.
- The crate exports 146 names, 12 of them only with the lab feature, and product code outside uses about 50 (53, about 52 and 50 by three separate text scans).
- The crate breaks the framework in the same places for every lens: five path attributes, no config.rs, and tunables spread over several files.
- Storage engines share a vocabulary for their folders, and most of it is already in use here: wal, memtable, manifest, compaction, snapshot, recovery, transaction.
- A move must carry more than the files: the test names that CI selects, the source paths that the structure test reads, and the scripts that name files.
- rrflow/db has four subjects today (archive, backup, coordinator, fold), and fold still uses the words that ADR-0009 replaced with merge, branch and agent.
- No lens compiled anything. All three ask for the compiler's count before a number is treated as final.

## Where they differ

- Interface first or move first. Primary-sources and trend point to projects that named the interface first: SlateDB (2026-07-28, files moved 2026-08-17), Pebble (2024-01-18), PostgreSQL (March 2019). Fit answers that the benefit, freedom to move files unseen, already exists here because every module but filesystem is private. Fit is stronger on this point: it is this repository's own code, and I checked it. The outside cases also covered one subject and had a second implementation in view, as the trend lens itself notes. Primary-sources reaches the same order as fit. Result: move first.
- One move, or one subject at a time. Trend prefers small packages, as SlateDB did in January 2026. Fit and primary-sources want one pure move. The repository's records decide it: the framework asks for one pass, and the lesson of 2026-11-26 names a plan of fourteen staged packages as the mistake. Trend's other point is kept: name the commit path's interface only when its decision exists.
- The runner-up. Fit ranks the combined pass second; the other two rank interface-first second. I put interface-first above the combined pass, because it keeps a move that can be proven by itself, and all three call the bundling the weak part of the combined pass. This is a close call and does not affect number 1.
- The direction of interface-first. Primary-sources calls it rising. Trend calls it rising for one subject and flat for a whole store (TiKV, since 2019). Trend's reading is stronger, because it separates the two cases and the avenue here is a whole-store interface.
- Subject names. Fit groups the code into twelve subjects, among them maintenance and scan. Primary-sources suggests about seventeen, with compaction, flush and reclamation apart. Fit's grouping is stronger, because it was tested against what the code uses. Primary-sources is stronger on names: none of its eight listings has a maintenance folder at the top, while compaction and flush are standard. So number 1 keeps fit's grouping with those two names; the plan places garbage collection and reclamation. Whether io joins filesystem waits for the first run's findings.
- Where repositories and reads belong in the rrflowDB half. Trend puts them in rrflow/db, following one outside project. Fit and primary-sources find five crates below rrflow-db that call the repositories, so they would stay in rrflow/kv. The repository evidence is stronger, but this project's own records contradict each other (K10), so it goes to the owner with the compiler's count.
- Which checks a move must pass. Primary-sources and trend list direct_read_source_closure; fit says it is gone. I opened the files and fit is right: the check is scripts/ci/check_read_closure.py.
- Whether a test filter that matches nothing passes unseen. Primary-sources says so from memory. The header of scripts/ci/check_selected_tests.py states it, and fit found the forms of command that this check does not read. I read both files and agree with fit.
- How quiet the crate is. Trend counts two commits since 2026-11-01, fit one since 2026-11-28. Git shows why: the crate took its present path on 2026-11-27, so trend counted that move plus one change, and earlier work sits at the old path. The shared fact holds: the last change is of 2026-12-17.
- When to move. Fit wants the commit-path, read-path and compaction records first; primary-sources sets no such wait. Fit also shows that those subjects already have a place in the layout, so moving early costs some files moved twice, not a wrong layout. Result: write the plan now, and move after the commit-path record exists and before its code.

## To be measured here

| What | How | What it settles |
|---|---|---|
| Whether the move breaks anything outside the crate | On a scratch branch, move the files as the plan lists them. Run `cargo check --workspace --all-targets --all-features --message-format=json` on Windows and on Linux, and count the files with errors outside rrflow/lsm. | None means the move needs no interface, and number 1 stands. Errors beyond the users of `filesystem` mean the inside leaks, and interface-first rises. |
| Which names really cross the interface, and whether the commit path changes them | Make the exported names crate-private group by group, collect the compiler's errors for each calling crate, and keep the list. Do it again against a draft of the store handle that the commit path needs, and compare the two lists. | The same list twice means the interface can be cut in the same package as the move. More than a few differences mean it waits, as number 1 says. |
| That no test is lost by the move | Compare `cargo test -p rrflow-lsm --locked -- --list` before and after, name by name. Run `python scripts/ci/check_selected_tests.py` once it reads every form of filter. | A missing test, or a filter that matches nothing, stops the merge. |
| That write, read and recovery speed is unchanged | Run the engine_benchmark command given under number 1 twice before and once after, on the same machine with a release build, and keep the raw output files. Then load and reopen a clone of this repository with the same build. | A difference larger than the gap between the two earlier runs means the change was more than a move, and it is taken apart. |
| Which subjects still use each other in a circle | Repeat the scan after the move with the compiler's own name resolution. By text scan it is 17 of 19 today, 11 of 12 after a bare move, and 5 of 12 after the seven types move. | If only the five subjects tied to the store type remain, the log, memtable and segment format could become crates later, and the build-time figure decides whether that is worth doing. |
| What a crate split could save in build time | Run `cargo build --timings` cold and after one edited line in rrflow/lsm/src/segment/page.rs and in wal.rs, debug and release, several runs each, keeping the raw pages. | Only a large share for rrflow-lsm alone puts split-crates to the owner. A small one closes the question. |
| Where the semantic commit, the repositories and the read paths can live | On a scratch branch move rrflow/kv/src/access/semantic_commit.rs and its folder to rrflow/db, then rrflow/kv/src/repository.rs and its folder. After each move count the compiler's errors in rrflow-ql, rrflow-vector, rrflow-ds, rrflow-engram and rrflow-security. | Errors after the second move show that the repositories stay in rrflow/kv under the owner's table of dependencies. No errors would support the framework's row 7. |

## The claims it rests on

| Claim | Source | Check |
|---|---|---|
| In rrflow/lsm/src/lib.rs every module is private except `filesystem`, and `crash_test`, which is compiled only with the crash-test feature. The file re-exports 134 names at the crate's root by default and 12 more with the physical-policy-lab feature. So, as long as `filesystem` and these exports stay, moving files inside the crate changes no path that code outside can name. | rrflow/lsm/src/lib.rs:8-115 (last changed 2026-12-17) | refuted |
| What the interface must carry depends on the commit-path decision. rrflowKV holds the store as RwLock<Database> and takes the exclusive side for a write; the write-conflict check runs inside rrflowLSM's own commit; staged writes are held in two types, rrflow_lsm::Transaction and rrflow_tx::TransactionWriteSet. | rrflow/kv/src/hot/types.rs:72-80; rrflow/lsm/src/database/transactions.rs:184-204; rrflow/lsm/src/transaction.rs:198-208; rrflow/tx/src/write_set.rs:27-35 | confirmed |
| The development framework requires a rename or a move to happen in one pass and forbids #[path] and mod.rs. The repository's lesson of 2026-11-26 records as a mistake a plan of fourteen packages, one pull request each, with renames held back until after splits. | docs/architecture/code-structure-and-conventions.md:84-87; .ai/lessons.md:54-58 | confirmed |
| SlateDB kept its file move apart from its interface change. Pull request 1961 (2026-07-28, 22 files) put the write-ahead-log traits into the write path. Pull request 2029 (2026-08-17, 19 files, +610/-552) moved the log's files under one module and describes itself as having no functional changes. | https://github.com/slatedb/slatedb/pull/1961 ; https://github.com/slatedb/slatedb/pull/2029 | confirmed |
| SlateDB's RFC 0030 names a separate crate for the write-ahead log among its rejected alternatives, because types such as the manifest definitions and RowEntry would have to move out of the engine's crate. | https://github.com/slatedb/slatedb/blob/main/rfcs/0030-pluggable-wal.md, Alternatives, lines 840-847 (last changed 2026-08-19) | refuted |
| The Fjall project archived its separate value-log crate and moved that part into lsm-tree, so that blob files and tables share one Version. | https://github.com/fjall-rs/value-log (README note; archived; last push 2025-09-05); https://fjall-rs.github.io/post/fjall-3/ | confirmed |
| Turso pull request 8382 split four foundation crates out of a core its author gives as about 360,000 lines. It reports 13.4 s to 11.4 s after touching btree.rs, no change (12.1 s) after touching execute.rs, and 95.8 s to 101.2 s for a cold core build. It was closed unmerged on 2026-09-24. | https://github.com/tursodatabase/turso/pull/8382 (2026-08-16 to 2026-09-24) | confirmed |
| Inside rrflow/lsm the main parts import each other's types: wal.rs takes PhaseClock and WalAppendPhases from write_diagnostics; segment/format.rs takes Memtable and SegmentDescriptor, which is defined in manifest/records.rs; memtable.rs takes ProjectedReadRange (segment reader) and RecoveredBatch (log). The fit researcher's text scan, not the compiler, puts 17 of 19 subjects in one cycle. | rrflow/lsm/src/wal.rs:2; rrflow/lsm/src/segment/format.rs:1; rrflow/lsm/src/manifest/records.rs:6; rrflow/lsm/src/memtable.rs:2 | confirmed |
| TiKV's interface over a whole storage engine, engine_traits, was added on 2019-09-25, and its own documentation still calls it a work-in-progress attempt. | https://github.com/tikv/tikv/blob/master/components/engine_traits/src/lib.rs (read 2027-01-01) | confirmed |
| The records disagree on where the semantic commit, the repositories and the read paths belong. The framework gives commit planning to rrflow-tx (section 4, row 4) and the semantic commit, repositories and read paths to rrflow-db (row 7). The restructuring plan gives the commit to rrflow-tx and keeps the repositories in rrflow-kv, because crates below rrflow-db call them. architecture.toml says rrflow-kv holds the repositories and the read paths. The owner's answer of 2026-12-23 gives rrflowDB the commit across kinds of data, and leaves keys to rrflowKV and conflicts to rrflowTX. | docs/architecture/code-structure-and-conventions.md, section 4, rows 4, 5 and 7; .ai/plans/engine-restructure.md:136-137 and :183; architecture.toml:103-107; .ai/docs/rrflowdb/boundary.md:14-29 | confirmed |

## Not verified

- Nothing was compiled, tested or timed. Every count of names, callers, cycles and tests is a text scan, including about 50 names used outside, 17 of 19 subjects in one cycle, and 229 integration and 67 unit tests.
- The subject list and the interface of about 25 names are proposals read from the source; no compiler has seen them. That moving seven types below their users changes no behaviour is also untested.
- No lens read the first run's findings on the read path, compaction and input and output. That those need no new top-level subject rests on the research of 2026-09-13.
- Whether the full run has failed on its two wrong steps since 2026-12-20. The steps and the test folders were read; nobody saw a run.
- What a crate split would save in build time here. The only comparable figures (Turso) are single runs by an AI agent on a core about fifteen times larger, and that pull request closed for inactivity, not on its merits.
- How large rrflowKV's write surface must be before the commit can leave. Fit's figure of 95 items of a private key grammar is a text count.
- Whether moving modules shifts speed. Code placement can change with module boundaries; only the benchmark will show it.
- Fjall's post, the Rust compiler survey and the Rust goals pages were read partly through a summarising tool. Fjall's post shows 2026-09-15, although version 3.0.0 was released on 2026-01-02.
- Why engines group their files as they do. No maintainer's explanation was found, and three searches found no paper on structuring a storage engine's source.
- Not checked by the verifier: What each researcher ranked. Their reports were not given to me, so "two researchers reached this separately" and "all three lenses put it last" are not verified.
- Not checked by the verifier: No build and no test was run. That the architecture test and the CI filters are affected comes from reading them. The import cycle and the counts of names and files come from text scans, not from the compiler.
- Not checked by the verifier: Whether every file of the storage crate has a place in the proposed folder list, and whether that list stays within the four-folder limit.
- Not checked by the verifier: The commit-path decision itself. I found no decision record for it in .ai/decisions and read only the run note.
- Not checked by the verifier: The owner's original prompts in .ai/chats. I relied on the tracked question pages and owner-direction records.
