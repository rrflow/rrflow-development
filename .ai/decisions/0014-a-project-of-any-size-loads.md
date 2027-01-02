# ADR-0014: A project of any size loads, and each stage shows as it lands

**Status:** proposed architecture decision. The outcome is the owner's direction of 2027-01-01; the design is the session's, and work goes on with it until the owner changes it. Not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0014-a-project-of-any-size-loads`
**Owner:** how a project's files become records: how often a file is read, the order of the stages, what one commit may hold, and when a stage is visible
**Decision date:** 2027-01-01

## Context

The direction ([owner direction](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2027-01-01-the-baseline-a-very-large-project-loaded-and-seen-within-minutes)): a very large project loads completely, and minutes after it is added Connectome shows its links, its vectors and its tables.

Measured that day with the release engine of 13:52, on Windows 11 with 24 cores:

| What | Result |
|---|---|
| Kubernetes at `3d1b70f3`: 32,134 files, 290 MB | refused after 193 seconds, because it has more than about 4,097 folders |
| The same with folders taken out until that limit is met: 25,015 files outside `vendor`, 228 MB | 189 seconds to plan the installation and 572 to apply it. 13 minutes pass before the engine listens. 43 minutes after that its first step is done and is refused, because the lease of 60 seconds under which it worked has run out, and the load begins again. So this project never loads, and no file of it is ever visible |
| This repository: 4,194 files | it listens after 120 seconds, has listed its files after 190, shows the first parsed file after 280, and has parsed and linked 1,693 files after 550. In the five minutes after that it still used half a core, with nothing left to load |
| Processor use while it loads | one core of 24 |
| Where that core's time goes (25 seconds sampled while parsing) | 47% is the loading step: 21% publishing, 11% reading the whole inventory again, 9% trial commits that only measure a size. 45% is the store's upkeep, 14% of it exporting cold history. The two take turns behind one lock ([ADR-0018](0018-upkeep-beside-the-writer.md)) |
| What is written | of the symbol records 30% are definitions and 70% are mentions of a name; the span records, about a quarter of all, are read by nothing in the engine or in Connectome |
| The import statements of the 12,932 Go files, 147 MB, read and resolved by a plain script on one thread | 58,931 links to folders of the project in 4.2 seconds |

From the code: the whole project is scanned about ten times in a first load, and one scan looks at each file about eight times, opening every folder above it again each time. The inventory is published as one change set with a fixed most, which puts its ceiling at roughly 12,500 entries. Only Rust, Python and Go files are read at all.

## Decision

1. **No limit counts the project.** A limit is on one file, one page, one batch, one worker, or the memory of a pass. What is over a limit is left out by name and shown as left out, and the rest loads. In a folder that is only named like build output (`build/`, `dist/`, `target/`) the files that Git tracks are loaded; today such a name alone hides them.
2. **Installing does not read the source tree.** The preview binds the project's root folder, by the identity the system gives it, the settings, and the paths RRFlow will write. Content is bound where it is used: every fact names the digest of the bytes it was read from.
3. **A pass opens a file at most twice:** once when it is listed, and once when its text is cut, which checks that its bytes are still the same. The walk runs on several threads and opens each folder once, from its open parent. The first read yields the file's digest, its kind, its import statements, its words and its table declarations. A file that changed since is the next pass's work, alone.
4. **What is cheap comes first.** The stages follow each other: files and folders; links from imports; tables ([ADR-0017](0017-a-projects-existing-tables-are-found.md)); vectors ([ADR-0015](0015-a-project-has-vectors-of-its-own.md)); the text, searchable; the links between names. The first four need no grammar and no endpoint. Which stages a project needs is composed by the engine from the finished list of its files, as decided on 2026-11-10: a pass is one job for the files and a second one, made from what was found, that begins where the first ended.
5. **A stage is published in pages and is visible page by page.** A page is one step of the job and one commit of bounded size. It also carries the stage's progress (how many are done, of how many, since when), the position of the pass and the renewed lease, and it is prepared before the writer is taken. Progress is one small record, read without reading the stage's tables. After a kill the same job goes on with its next page.
6. **One record stands for one file,** keeps its identity when the file changes, and every link joins those records and ends with them. The names a file mentions are one field of what was read from it and not a record each. A definition and a piece of text are records of their own. Spans are not stored. Every field is a plain value, so that a statement can ask for it.
7. **Every text file is read.** A file in a language without a grammar still gives its text, its words and, where the language has them, its imports.
8. **Parsing uses the machine.** Several bounded worker processes parse; one writer commits.
9. **What a pass has read stays in memory between its steps,** checked against the cursor at which each of its own tables last changed. A commit to any other table changes nothing.
10. **A commit refused for its size is split.** No commit is written once to learn its size and again to keep it.
11. **Secrets stay out, by rules that nothing can turn off.** Reading every text file makes this necessary: until now only Rust, Python and Go were read, and six patterns of file names kept the rest of the risk away. A file is left out as secret by its name, or because its first look finds the header of a private key or the known beginning of an access token. It is counted, and is not a record. That Git tracks it does not matter. This is a net and not a promise; the documentation says so.

## Consequences

- Files are consistent one by one, not as one instant of the whole project. The digest of the inventory still names one state of the whole; it is computed from the pages and is the result of the inventory stage, no longer a condition of installing. A job names the accepted state it starts from, and a new pass starts when a listing differs from the entries, not when a digest of the whole tree does. An unfinished stage says that it is unfinished, so a part is never taken for the whole (D-03).
- A name's mentions are found through the text index and the links, not through a record for each.
- Import links do not wait for a parser, so they exist for languages the engine has no grammar for. They say that one file names another, which is less than "this function calls that one"; that stays the work of the names stage.
- A project loaded by an earlier build is loaded again. There is no migration.

## Rejected alternatives

- **Raising the limits.** The refusal moves; the 13 minutes stay.
- **Publishing when everything is ready.** At the rate measured on this repository, a project of this size would show nothing for more than an hour.
- **A digest of the whole tree before every step.** It proves that nothing changed by reading everything, again and again, on a project that people are editing.

## Links

- [The baseline plan](../plans/project-baseline.md), which owns the order, the targets and the proof
- [Gate D](../../docs/roadmap/rrflow-1.0/gate-d.md), D-03 to D-05; [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md); [POAM-106](../../docs/poam/rrflow-1.0-alpha/poam-106.md)
