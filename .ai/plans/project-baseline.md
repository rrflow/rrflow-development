# Plan: the baseline, a very large project loaded and seen within minutes

**State:** second version, 2027-01-01, after an audit by five specialists ([what it changed](#12-what-the-audit-changed)). Of package 1 the storage half and the query half are typed and tested; nothing of it runs in the engine yet, and nothing else is built. Four points are [questions for the owner](../questions/2027-01-01-the-project-baseline.md); work that does not wait on them goes on.

**Built from:** two loads measured on 2027-01-01 with the release engine of 13:52 (this repository, and Kubernetes at `3d1b70f3`), one processor sample while parsing, and the code named below, read at `be6783d08`.

**Decides with:** [ADR-0014](../decisions/0014-a-project-of-any-size-loads.md) (loading), [ADR-0015](../decisions/0015-a-project-has-vectors-of-its-own.md) (vectors), [ADR-0016](../decisions/0016-the-application-database-comes-first-as-a-library.md) (rrflowDB's own tables), [ADR-0017](../decisions/0017-a-projects-existing-tables-are-found.md) (the project's existing tables), [ADR-0018](../decisions/0018-upkeep-beside-the-writer.md) (the store).

**Serves:** the [direction of 2027-01-01](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2027-01-01-the-baseline-a-very-large-project-loaded-and-seen-within-minutes); OBJ-04, OBJ-07, OBJ-09 and OBJ-11; D-03, D-04 and D-05 in [Gate D](../../docs/roadmap/rrflow-1.0/gate-d.md); E-02 to E-06; H-06, H-08 and H-12 in [Gate H](../../docs/roadmap/rrflow-1.0/gate-h.md). Closes [POAM-106](../../docs/poam/rrflow-1.0-alpha/poam-106.md).

Until this baseline stands, no CI work and no new research run is started.

## 1. The outcome, and where it stands

A person adds a very large project in Connectome. Within minutes, and growing while they watch, they see its files and how they link, its vectors as a map, its existing tables and columns, and its own rrflowDB in which they can create tables and rows.

| Seen in Connectome, counted from adding the project | Kubernetes, today | Kubernetes, target | This repository, today | This repository, target |
|---|---|---|---|---|
| the engine listens | 794 s (and refused outright with all its folders) | 5 s | 120 s | 3 s |
| first files | never: the first step fails after 43 minutes and begins again | 10 s | 190 s | 5 s |
| every file and folder | | 30 s | 190 s | 10 s |
| every link from an import | does not exist | 60 s | does not exist | 15 s |
| the vector map | does not exist | 90 s | does not exist | 20 s |
| the project's tables and columns | does not exist | 90 s | does not exist | 20 s |
| all text and names, and the links between names | | 5 min | 550 s, for 1,693 of 4,194 files | 60 s |
| memory, at most | | 2 GB | 0.55 GB | 1 GB |
| the store on disk, against the source | | 6 times | 7 times (379 MB), with two fifths of the files read | 6 times |
| an edit is learned | | 2 s | 941 s once while loading; otherwise up to the next walk of the tree | 2 s |
| an idle engine uses, of one core | | 1% | 27% | 1% |

The targets are targets. Nobody has reached them here, and the proof (section 11) says for each whether it was met. Kubernetes is 32,134 files, 290 MB and 6,191 folders; 5,478 of the files are copies of other projects under `vendor/`, which the default rules leave out. Today's column is a copy made smaller (25,015 files outside `vendor/`), because the whole is refused. On Lemmy the tables are there after 10 seconds. Machine: Windows 11, Core Ultra 9 275HX, 24 cores, 63 GB.

## 2. What stands in the way

| | Fault | Shown by | Package |
|---|---|---|---|
| 1 | A project with more than about 4,097 folders is refused, after three minutes | the refusal; `installation/inventory/git_inputs.rs:327` notes one observation for each folder against `ignore_sources: 4096` | 2 |
| 2 | The tree is scanned about ten times in a first load, by one thread, each file looked at about eight times | 189 s to plan and 572 s to apply; `walk.rs`, `scan.rs`, `rrflow/lsm/src/filesystem/source.rs:254` | 2 |
| 2a | A step that takes longer than its lease of 60 seconds is refused when it is done, and the load begins again. On this project that is the first step, which takes 43 minutes, so the load never ends | the engine's own log after 44 minutes: "attunement worker lease is stale, expired or foreign" | 2 |
| 3 | The file list is one change set that must fit 16 MB, so its ceiling is near 12,500 files (estimated from the code) | `attunement/inventory/publication.rs:367` | 2 |
| 4 | Parsing uses one child process and one core of 24 | the sample; `attunement/parse/worker.rs` | 2 |
| 5 | Each step reads the whole list again, and writes its batch twice more to learn its size | 20% of the sample; `attunement/parse/step.rs`, `attunement/batch.rs` | 2 |
| 6 | A quarter of what is written is read by nothing; seven tenths of the symbols are mentions | `parse/records/facts.rs:184`; 60 files counted | 2 |
| 7 | Only Rust, Python and Go are read | `attunement/evidence.rs:84`; 1,693 of this repository's 4,194 files | 2 |
| 8 | Links between files wait for every file to be parsed, and no screen draws them | `attunement/link.rs:69` | 2 |
| 9 | A statement over a large table is refused | [the first package's own plan](answers-at-project-size.md) | 1 |
| 10 | A loaded project has no vector | `derivation.rs:167` plans vectors only with an outside endpoint | 3 |
| 11 | Nothing finds a project's tables, and rrflowDB offers nothing to open | the code map of 2027-01-01 | 4 |
| 12 | Upkeep and loading take turns behind one lock; a relation is written seven times | the sample; `rrflow/kv/src/hot/store.rs:241` | 5 |
| 13 | An idle engine uses a quarter of a core, walking the tree every 5 seconds | 8.1 of 30 seconds | 6 |

## 3. Order, and why

| Package | What a person sees when it lands |
|---|---|
| **1. Answers at the size of a project** | every table opens, filters, sorts and counts, however large |
| **2. Loading at any size** | Kubernetes loads; a Files view draws folders, files and their links while they arrive; Home says how far it is |
| **3. Vectors** | a map of the project in the Vectors view, where the near files of a file can be asked for, and why they are near |
| **4. Tables** | a Databases view: the project's own tables and columns, SQLite files with their rows, and rrflowDB, in which a table can be created and filled |
| **5. The store keeps up** | the same loads in less time; the screens answer while it loads |
| **6. Edits are noticed** | an edit shows within two seconds; an idle engine uses next to nothing |

Package 1 comes first because it is typed, every screen over a large table needs it, and package 2 uses what it keeps about each table. Package 5 moves before 3 if, after package 2, Kubernetes misses a target of its stages by more than twice. Packages 2, 3 and 4 follow each other: each adds to the stages, the contract and the reader of project files, and two of them at once would rewrite the same generated files. If the vectors still wait for the owner's answer when package 2 has landed, 4 goes before 3; whichever comes second adds the tables to the map.

Each package is one branch and one pull request in the engine, and one in Connectome (section 10).

## 4. What is stored, and what can be asked

### 4.1 Records and relations

Every field is a plain value that a statement can read. Today an entry keeps what it is in a field `kind`, and a statement that asks for `kind` gets the name of the table, so nobody can ask which files were left out; the field is called `form` from now on.

| Table | One for | Fields |
|---|---|---|
| `source-tree-entry`, changed | a file, a folder, or a link or mount that is not followed | `path`; `form` (file, folder, symlink, mount); `left_out`: the rule or reason, absent when it is loaded; for a file `bytes`, `content_sha256`, `language`, `classification`, and `outside`: what it imports that is not in the project. Its identity is made from its path and stays the same when it changes |
| `source-tree-snapshot`, changed | a finished pass; the newest finished one is the accepted state | the digest of all entries in path order, their counts, the commit Git names; no list of entries. Its relation to the root folder stays |
| `source-tree-contains`, as today | a folder and what is in it | |
| `source-imports`, new | a file and the file or folder it imports | `lines` |
| `source-parse`, changed | a file whose text was read | `status`, `reason`, `language`, counts, and `mentions`: the names it uses, with how often |
| `source-symbol`, fewer | a definition | as today; mentions are no longer records |
| `source-chunk`, as today | a searchable piece of a file | |
| `source-uses`, changed | a file's entry and the entry of the file that defines a name it mentions; today it joins what was parsed from them | as today |
| `source-table`, new | a declared table | `database`, `table`, `path`, `line`, `dialect`, `made_by`, `changed_by` |
| `source-column`, new | a column of it | `table`, `column`, `position`, `type`, `nullable`, `default`, `primary_key`, `made_by`, `changed_by` |
| `source-declares`, new | a file and the table it declares or changes | `lines` |
| `source-references`, new | a table and the table it refers to | `columns`, `to_columns` |
| `attunement-progress`, new | the project's pass; one record, replaced with each page | what `attunement-progress-read` answers, and the position: the stage, and the first path of its next page |
| `source-span`, `source-tree-change-set` | go: the first is read by nothing, the second holds every path in one record | |

A relation ends when one of its ends does. A file that was left out as secret, by name or by content, is counted and is not a record. Vectors and places are files of an index, rebuilt from these records. rrflowDB's own tables are in stores of their own.

### 4.2 Operations, and who may ask

| Operation | Needs the right | Given | Answers |
|---|---|---|---|
| `attunement-progress-read` | `EngramRead`, `QueryExecute` | | `state` of the whole (none yet, off, running, paused, cancelled, failed, done), `reason`, `retryable`, `pass`, `updated_at`; `stages`, each with `stage`, `state` (not needed, waiting, running, done, failed), `done`, `total` (empty until it is known) and `made` for the whole project, `pass_done` and `pass_total` for the running pass, `began_at`, `ended_at`, `refused`, `reason`; `left_out`, each with `rule`, `class`, `files`, `folders` |
| `source-graph-read` | `EngramRead`, `QueryExecute` | `folder`, `after_path`, `read_at`, `limit` up to 200 | `children`, each with `reference`, `path`, `form`, `left_out`, `language`, `bytes`, `files`, `links_in`, `links_out`; `links_in` and `links_out` count what crosses the border of a folder; `children_total`; `links` between children, each with `from`, `to`, `count`, on the page of the child they start from; `links_state`; `read_at`, `next_after_path` |
| `source-file-links-read` | `EngramRead`, `QueryExecute` | `path`, `direction` (imports, importers), `after_path`, `read_at`, `limit` | `links`, each with `path`, `form`, `lines`; `outside`; `links_total`, `read_at`, `next_after_path` |
| `vector-map-read` | `VectorSearch`, `QueryExecute` | `collection`, `after_reference`, `map`, `limit` up to 5,000 | `places`, each with `reference`, `label` (the path), `group`, `x`, `y`; `groups`, each with `group`, `name`, `places`; `places_total`; `state` (none yet, building, behind, current) with a `reason`; `map`, `next_after_reference` |
| `database-list` | `QueryExecute` for what was found, `DatabaseRead` for rrflowDB's | | `databases`, each with `database`, `name`, `origin` (declared, file, rrflowdb), `path`, `dialect`, `tables`, `rows_readable`, and `unreadable`, each with `path`, `line`, `reason`; the stage's `state`, with a `reason` when there are none |
| `database-read` | as `database-list` | `database`, `after_table`, `limit` up to 100 | `tables`, each with `table`, `path`, `line`, `made_by`, `changed_by`, `columns` (`column`, `type`, `nullable`, `default`, `primary_key`, `made_by`, `changed_by`), `keys`, `unique`, `references` (`to_table`, `columns`, `to_columns`); `next_after_table` |
| `database-rows-read` | `ProjectSourceRead` on that file for a found one, `DatabaseRead` for rrflowDB's | `database`, `table`, `after_row`, `limit` | `columns` with their types, `rows`, `next_after_row` |
| `database-create` | `DatabaseDefine` | `database` | |
| `database-execute` | `DatabaseRead` to ask; the statement, once read, decides whether `DatabaseWrite` or `DatabaseDefine` is needed too | `database`, `statement`, `parameters`, and the limits a query has: time, memory, rows, bytes, and rows changed | `columns`, `rows`, `changed` |

A right counts only without a row or field rule on it: a session that would see some rows of a table gets none of these, with that reason. One helper in `~/session/authorization.rs` checks the listed rights, so that no operation forgets one. `read_at` and `map` name the state the first page was read from and are given back with the next one; a state that is gone is refused by name, so two states are never drawn as one.

`load_proof.py` asks for each of these by these names and waits for the stages by the names below; its own tests compare both with this page, so that the plan, the contract and the proof cannot drift apart unseen.

### 4.3 Stages

| Stage | Phase in the contract | In the plan when | Comes after |
|---|---|---|---|
| `files` | Connect, Inventory | always | |
| `links` | Graph | a file has an import, or a link in Markdown | `files` |
| `tables` | Normalize | a file declares tables | `files` |
| `vectors` | Embed | a file is loaded | `links`, when the plan has it |
| `text` | Parse | a file holds text | `files` |
| `name-links` | EntityLink | a loaded language has a grammar | `text` |

A stage is the public name of these phases. They run one after the other in this order; none needs a grammar or an endpoint except where the table says so. A stage that is not in the plan is shown as not needed, with the reason.

**A pass is two jobs.** The first has the stage `files` and starts from the accepted state; "none yet" has a fixed digest of its own. The second is composed by the engine from what the first one found, as the owner decided on 2026-11-10, and begins at the finished list; it does not list or read the project again to begin. Both already fit the contract: a plan is made over one source state, and its first checkpoint starts from the digest of that state.

## 5. Package 1: answers at the size of a project

Its plan is [package 1 of the other plan](answers-at-project-size.md#3-package-1-a-table-is-evaluated-while-it-is-read). Its storage half and its query half are typed and their tests pass. Left: move the engine's callers to one snapshot, land, and measure again on the served engine.

## 6. Package 2: loading at any size

### 6.1 How a pass works

1. **List.** Several threads list the tree; each folder is opened once, from its open parent, and closed when it is listed. The total is known from here on.
2. **Read.** Several threads read each file once. That read yields its digest, its kind, its import statements, its words and its table declarations, and decides whether it holds a secret.
3. **`files`**: entries and containment.
4. **`links`**: an import that leads to a file or folder of the project is a relation; one that leads outside is a field of the file.
5. **`tables`** and **`vectors`** (packages 4 and 3).
6. **`text`**: worker processes cut each file into searchable pieces and, for languages with a grammar, its definitions. This is the second and last time a file is opened in a pass. Its bytes must still have the digest of its entry; if not, it is left for the next pass, which its change starts.
7. **`name-links`**: a name that one file defines and another mentions links the two.

What holds for every stage:

- **A page is one step of the job and one commit,** through `~/attunement/batch.rs`: its records, the progress record, the job's new revision and its renewed lease. It is prepared first; the writer is taken only to commit it, so other writers are served between two pages.
- **The position belongs to the pass.** It is the stage and the next path, in the progress record. It does not depend on the store's cursor, so another writer's commit takes nothing back.
- **After a kill the same job goes on** at its next page. The follower takes it up again (`RecoverExpired`, `Resume`); a lease held by an earlier run of the engine is free when the engine starts.
- **What the pass keeps in memory** is the list, the file states and who defines which name. It belongs to the engine and carries, for each of its tables, the cursor at which that table last changed (package 1 keeps it with every commit). That cursor is compared under the writer's permit before a page is committed. If somebody else changed the table, the memory is made again from the records; a commit elsewhere in the store changes nothing.
- **A pass starts when a listing differs from the entries,** by size, time or file identity, and the file's new digest differs too. If nothing differs no job is made. Until package 6, a listing waits at least fifty times as long as the last one took.

### 6.2 Parts

`~` is `rrd/engine/src/engine`. What packages 2, 3 and 4 all need for an operation, a stage or a right is in section 10.

| Part | Change |
|---|---|
| `rrd/contract/src/attunement/{derivation,plan,replan,discovery,installation,digests}.rs`, `~/attunement/evidence.rs` | the stages of 4.3: their order, what each needs, and the evidence that puts them in the plan (files with text, with imports, that declare tables). `source_sha256` names the accepted state a job starts from. A finished job of any stage may be followed by another; today only Connect, Inventory, Parse and EntityLink may. A job is known by the one before it and its generation. `max_files` and `max_input_bytes` of the parse policy go, since both count the project |
| `~/installation/{planning,admission,apply,open,recovery,storage,validation,records}.rs` | the plan holds no digest of the tree; it names the root folder by the identity the system gives it, and applying refuses another folder at the same path. The form of `.git` is still checked before anything is written. Opening reads no source file and says when the last pass ended, instead of whether the source is current. Printed by `rrflow/cli/src/installed.rs` |
| `~/installation/inventory/` | goes, with a map of what moved where in the pull request: what plans the written paths stays in `installation/`; listing and reading move to the next four; `install discover` lists with them |
| `~/attunement/inventory/list.rs` (new) | the list: a queue of folders and a bounded number of threads; yields folders in path order; compares a folder's identity with its name after listing it |
| `rrflow/lsm/src/filesystem.rs`, `filesystem/source.rs` | one new call: open a child folder from its open parent, following no link, checking for a mount, keeping the path in the project; the number of folders held open is bounded |
| `~/attunement/inventory/rules.rs` (new) | ignore rules, compiled once for each folder that has a file of them and inherited below it. Each rule has a class. *Output* (`build/`, `dist/`, `target/`, `coverage/`) gives way for the files that Git tracks, and only for those. *Own* (`.git`, `.rrflow`, `.swag`) and *secret* never give way |
| `~/attunement/inventory/read.rs` (new) | the read of a file, on a bounded number of threads; a file that changes meanwhile is read again, a bounded number of times. Holds the checks that a file given to an outside worker needs, which live in the folder that goes: `~/endpoint_worker/execute.rs` calls them here |
| `~/attunement/inventory/secrets.rs` (new) | a bounded look at the content before anything is made from it: headers of private keys, and the known beginnings of access tokens. It is a net and not a promise, and the record says so |
| `~/attunement/inventory/{publication,records,reuse}.rs`, `~/attunement/inventory.rs` | pages instead of one change set, through `batch.rs`; the earlier state is compared in path order, page by page; a retired entry takes its relations with it |
| `~/attunement/inventory/links.rs` (new) | import links as relations `source-imports`, in pages |
| `~/attunement/pass.rs` (new), `~/instance.rs` | what a pass keeps in memory, as said above |
| `~/attunement/progress.rs` (new) | the progress record |
| `~/attunement/parse/{step,worker}.rs`, `parse/pool.rs` (new) | a pool of worker processes, several files a round; half the processors, at most eight, a setting. One total of memory for all of them, divided; fewer workers when it does not fit. A worker may start no process. Text without a grammar is cut in the engine, by lines and with no recursion, so it also works where no worker can be contained |
| `~/attunement/parse/records/{facts,mutations}.rs`, `rrflow/attunement/src/facts.rs` | a definition is a record; mentions are fields of the file, with its language; spans go, with their table and index |
| `~/attunement/batch.rs` | a batch is sized by what the last ones took, and split when refused; no trial commit |
| `~/attunement/link/` | links from the names in the pass, once at the end of it, between entries |
| `~/attunement/{control,replan,follow}.rs`, `attunement.rs` | a pass is as many steps as it has pages: `MAX_JOB_TRANSITIONS` and `MAX_FOLLOW_STEPS` go; Start, Resume and the finish no longer compare the tree; a file edited meanwhile is the next pass's work |
| `~/source_graph.rs` (new) | answers a folder's children, the links between them, and the links of one file, from a graph held in memory with the same cursors as the pass, compared in the reader's own snapshot |
| `rrflow/attunement/src/imports.rs`, `imports/{manifest,statements,resolve}.rs` (new) | reading import statements by a table of languages: Go, Rust, Python, JavaScript and TypeScript, Java, Kotlin, C#, C and C++, Ruby, PHP, shell, protocol buffers, and links in Markdown; finding the file or folder they mean from `go.mod`, `Cargo.toml`, `package.json`, `tsconfig.json` and package folders. Line by line, with a bound on a line, on the depth of a settings file and on how often one may extend another |
| `rrflow/attunement/src/text.rs` (new) | pieces of a file without a grammar: by heading in Markdown, otherwise by blank lines |
| `rrflow/attunement/src/graph.rs`, `inventory.rs` | the graph itself: parents, links in both directions, sums for each folder |
| `rrflow/attunement/Cargo.toml` and the test that lists its dependencies | `toml`, which the lock file has |
| `rrd/engine/assets/install/default-profile-v3.json` and its siblings | limits that count the project go; those on a file, a page, a worker and a pass's memory stay or are added. Each rule gets its class. Secret by name, added: `id_rsa`, `id_dsa`, `id_ecdsa`, `id_ed25519`, `.npmrc`, `.pypirc`, `.netrc`, `.git-credentials`, `*.pfx`, `*.jks`, `*.keystore`, `*.tfvars`, `*.tfstate` |
| `~/project_map.rs` | writes its page from the records instead of walking the tree |

**In Connectome:**

| Part | Change |
|---|---|
| `src/routes/runtime/$id/knowledge/files.tsx`, `src/features/knowledge/files/` (new) | the tree; the graph of one folder; what a file imports and who imports it, by page; the path above the graph leads back up. Above 100 children the most linked are drawn and the rest are in the list beside it |
| `src/ui/graph/GraphCanvas.tsx`, `GraphMenu.tsx`, `live-layout.ts` | opening a node (double click, Enter, menu); the width of an edge and its number from its count; a changed count changes the edge and moves no node |
| `src/project/ReadingPanel.tsx` (moved from Home, because two areas use it), `src/features/overview/home/{ProjectHome.tsx,reading.ts}` | the stages with their counts, on Home and above the graph |
| `src/project/{Layout.tsx,queries.ts}`, `src/project/live/use-live-changes.ts` | opening a project, Home and Files no longer starts the one very large read: counts come from `data-schema-read`. While a stage waits or runs, the progress is read once a second, and a stage that moves on refreshes only the graph. This part of package 4 of the other plan moves here |
| `src/shell/projects/{AddProject.tsx,useRowActions.ts}`, `installation/{InstallationSummary.tsx,installation-facts.ts}`, `src-tauri/src/rrd/engram.rs`, `engram/{host,lifecycle}.rs` | the folder is listed at once as being prepared; the review stays, and the time counts from accepting it; the accepted plan is applied and not made again; Home opens as soon as the engine listens |
| `src-tauri/src/rrd/client/{tasks.rs,process/followed.rs,process/attunement.rs}`, `src-tauri/src/rrd/view.rs`, `src/project/graph/inventory-neighborhood.ts`, `src/features/reasoning/plan/Plan.tsx`, `scripts/{check-inventory-neighborhood,test-project-reading}.mjs`, `tests/smoke/support/diagnostic.ts` | read the changed entry and snapshot, so that picking a source in Tasks, and the folder graph in Visuals, go on working. Visuals keeps its folder graph until Files shows the same, and then keeps its record graph and storage pipeline |

### 6.3 Failing tests first

| | Case |
|---|---|
| 1 | a project with 5,000 folders is installed and served |
| 2 | planning an installation opens no source file (counted at the file boundary); another folder put at the same path before applying is refused; a linked worktree is refused before anything is written |
| 3 | 20,000 small files: no commit over the bound, the first page can be read before the last file is, and a second writer is answered between two pages |
| 4 | the process is killed once in `files` and once in `text`, with a foreign commit between: the first new page is there within 5 seconds of the restart, no finished stage runs again, every entry exists once, and the digest is that of an uninterrupted pass |
| 5 | the digest does not depend on the number of threads |
| 6 | a file changes between the list and its text: no fact names other bytes than its digest, and the next pass reads that file alone |
| 7 | a file that is too large, unreadable, not text, or has a second name is left out by reason, and the rest loads |
| 8 | for each language a small project whose links are written down; for Rust, Python and Go the import reader finds on this repository what the grammar finds |
| 9 | a file is deleted that an unchanged file imports and names: its links, text and names end with it, in both directions |
| 10 | a word that stands only in a Markdown, YAML or JSON file is found |
| 11 | another writer saves a memory during the load: the load does not start over and keeps its memory; it writes an entry of the files' table: the memory is made again and the answers are right |
| 12 | a worker dies, and a hostile file for each reader (deep nesting, a settings file that extends itself): the file is named, the engine answers, and the next start does not stumble over it again |
| 13 | each file is opened at most twice in a pass, and only the edited one in the next; a fresh install shows links before text |
| 14 | a session with a row rule on `QueryExecute` alone, one with a rule that only hides fields, and one without `QueryExecute` get neither the graph nor its counts nor the progress |
| 15 | a folder `build/`: its tracked files are loaded, an untracked one beside them is not, and a tracked `.env` inside it is not |
| 16 | a private key inside a YAML and a JSON file, `id_ed25519` and `.npmrc`, with and without Git: no piece, word, mention or relation comes from them, and the progress counts them |
| 17 | a statement asks which entries were left out, and by which rule; it finds none that were left out as secret |
| 18 | a pass with more than 10,000 pages (page size 1) ends; a page that takes longer to prepare than the lease commits |
| 19 | a project loaded to its last stage: one edit is learned by exactly one new pass, nothing changed makes none, and the receipts read back and validate |
| 20 | a folder swapped for a link, moved out of the project, or made a mount between list and read, and a file swapped for a link: nothing outside is read; on Windows a folder can be renamed during the load |
| 21 | a file is loaded and then ignored: giving it to an outside worker is refused |
| 22 | a project of Markdown and SQL files alone plans and completes its stages, and the names of the stages are those of 4.3 |
| 23 | in Connectome: the count on screen is at most 2 seconds behind the engine's while 20,000 files load; opening Home and Files never starts the very large read; a source is picked in Tasks; a file with 500 importers lists them all |

### 6.4 Built in this order, each measured with the proof

Installing without reading the tree; list, read and pages; import links; progress, the graph reads and the Files view; the pool, text of every file, names; name links and the pass's memory. The engine is usable after each.

**Records that change:** [installed lifecycle](../../docs/reference/deployment/installed-lifecycle.md) (planning, what a start checks, which stages run), D-03, D-04 and D-05 in Gate D, [engine data flow](../../docs/architecture/engine-data-flow.md) (the inventory as one snapshot, its bound on files, where import links come from), [system overview](../../docs/architecture/system-overview.md), [source-bound plans](../../docs/architecture/source-bound-plan-design.md), the spans in OBJ-07, Gate D and [the one-engine plan](../../docs/architecture/one-engine-execution-plan.md), [the Connectome client page](../../docs/reference/client/connectome.md), POAM-020, POAM-069, POAM-105 items 25, 28, 29, 33, 37 to 41, POAM-106.

## 7. Package 3: vectors

Waits for [question 1](../questions/2027-01-01-the-project-baseline.md).

| Part | Change |
|---|---|
| `rrflow/vector/src/derive.rs`, `derive/{config,words,links,time}.rs` (new) | the three parts of ADR-0015 as plain functions over arrays; widths 128, 96 and 32 and the weights in `config`. Only addition, subtraction, multiplication, division and square root, summed in a fixed order; fading by halves; the logarithm of `qjl.rs`, which is made of these. Nothing uses the platform's logarithm or a width of the processor's registers |
| `rrflow/vector/src/layout.rs` (new) | each vector's place on the map: nearest neighbours first, found with whole numbers, then a bounded number of moves from a fixed seed; starts from the last map, so that a small change moves little. Groups come from the folders |
| `rrflow/vector/src/compact.rs` | as it is: candidates may have no model. Scores by part are worked out beside it |
| `~/vector/derived.rs` (new) | holds the open file of the derived collection `source-files` and its places, in the engine's own folder, so that deleting and copying a project take it along. Nothing of it is a record, and no edit writes one |
| `~/vector/search/{operations,results}.rs`, `~/vector/collection/operations.rs` | a search asks the derived collection in its own state and names that state in the answer |
| `rrflow/ql/src/{catalog.rs,plan/fields.rs,execute/read_path.rs,execute/nearest.rs}` | `NEAREST` reads a derived collection through a small trait that the engine implements, because rrflowQL may not use the vector crate |
| `rrflow/attunement/src/history.rs`, `history/{config,objects,pack,changes}.rs` (new) | which files changed together, read from the project's Git objects with no Git program, by position and not as a whole. The newest 2,000 commits; one that touches more than 100 files, a merge, a first commit and the edge of a shallow clone say nothing. Bounds on the size of an object, on all of them, on the chain of differences, on depth and on time; no path outside the repository is followed; a missing object ends the walk with a reason. `gix-object` and `flate2` are in the lock file; reading packs is written here |
| `~/attunement/derive.rs` (new) | the stage; after an edit the whole is worked out again from arrays the pass keeps |
| contract | `vector-collection-list` names derived collections, how they are made and the figures of their measurement; `vector-map-read`; a search result says how much came from words, links and time; a search may start from a file or from words |

What is settled so that two people build the same:

- Rarity counts the files that hold a word, so one edit moves every file that holds an added or removed word a little. The vectors after an edit are those of a rebuild from nothing.
- Age counts from the newest change in the data and not from the clock. Edits the engine sees come from the versions of the entries; the first pass leaves no set.
- A file without a word or a link gets the fixed sign vector of its own name as its links part, so no vector is empty and no search by cosine fails.

First words and links, then the map, then time from the engine's own edits, then Git history. The map is on screen after the second.

**In Connectome:** `features/knowledge/vectors/{ProjectMap,Neighbours}.tsx` (new): the view opens on the project's own map; pointing at a file names it and its group, choosing it lists its neighbours and why. `src/ui/graph/placed.ts` (new) and given `x`, `y` and size in `GraphCanvas`: a placed graph never runs a layout, and a page is added without moving the others. `VectorsTab.tsx` shows the supplied collections, as today. No part of today's view is removed before this one shows the same.

**Failing tests first:** the same records give the same bytes with one thread and with eight, and the digests of a small example are written in the test, so that another processor is checked too; a file without words, links or history has a place, and `NEAREST` by cosine over a project that holds one answers; a tenth of the links held back is found again more often than by words alone and than by chance, on this repository, with the figures printed; after an edit the vectors equal those of a rebuild, and a file that shares no changed word and is more than three links away keeps its links and time parts; no vector record or object is in the change log after an edit; `NEAREST` and the search agree; histories: shallow, partial, a worktree, SHA-256, none, a chain of 50 differences, a damaged file for each bound; the map is refused to a session that may not read the files; 30,000 given places come out of the canvas unchanged, 5,000 more move none of them, and a map rebuilt between two pages is not drawn mixed.

**Records that change:** D-05c and its acceptance in Gate D, after the owner's answer; E-04 to E-06; the rrflowDB plan for memories, tables and vectors; POAM-105 items 31, 34 and 35.

## 8. Package 4: tables

Built in this order, so that each step shows something and nothing is built twice: tables declared in SQL text; Prisma; the new value types; SQLite files with their rows; then rrflowDB: opening, creating a table, writing and reading rows, and its form in Connectome. Joins, several statements in one transaction, references and the shell follow.

### 8.1 The project's own

| Part | Change |
|---|---|
| `rrflow/ql/src/sql.rs`, `sql/{split,parse,statement,catalogue}.rs` (new), behind a feature of its own | SQL text to our own statements, in one module. The text is cut into statements first (text between dollar signs is one piece) and each is read alone. One that cannot be read is named with its path and line; only if it begins with `CREATE`, `ALTER` or `DROP TABLE` is that table marked as uncertain. Adding `CREATE`, `ALTER` and `DROP` up to a catalogue of tables; the same catalogue is 8.2's |
| `rrflow/attunement/src/tables.rs`, `tables/{migrations,prisma}.rs` (new) | which files declare tables and in which order, by folder and by tool. Of a pair `up` and `down`, only `up` counts. The text goes to rrflowQL's reader through `~/attunement/tables.rs`; this crate does not use that one |
| `rrflow/attunement/src/tables/{sqlite,sqlite/config}.rs` (new) | the SQLite file format, read only, known by its header whatever its name or size: its table of tables, and rows by page. Bounds on pages, depth, a value, a page of rows and the log beside it; a view, a trigger and a virtual table are listed and never run |
| `~/attunement/tables.rs` (new) | the stage: the records and relations of 4.1. Cutting and adding up run in the worker pool of package 2: bytes in, facts out |
| `~/database_files.rs` (new) | rows of a SQLite file, by page, each page through the same admitted read as any source file: the rules, no link, unchanged before and after. The request names the database by its record and never by a path |

A file that Git ignores is not looked at, and a development database usually is one. The screen says so where no database is found, and naming a file to look at is a setting of the project.

### 8.2 rrflowDB's own

| Part | Change |
|---|---|
| `rrflow/core/src/schema/types.rs` and every match on it (about 30 files of the product, the SDKs and nine sources of Connectome) | six value types: floating point (its 64 bits, with one not-a-number and one zero), bytes (as text in JSON), date, time and timestamp (whole numbers), UUID. `rrflow-core` may not grow: as many lines leave it first, and the limit in `architecture.toml` is not raised |
| `rrflow/db/src/database.rs`, `database/{config,session,rows}.rs` (new); `architecture.toml` lets `rrflow-db` use `rrflow-ql`, as the owner's table of components has it | `Database::open(path)`, `create`, `execute`, `query`, later `BEGIN`, `COMMIT`, `ROLLBACK`. Columns are stored by number, so that one is added, renamed or dropped without reading or writing rows; a row has a fixed identity of its own |
| `rrflow/kv/src/access/semantic_commit/{constraints,schema_check,plan}.rs`, `access/index/{binding,effects}.rs`, `repository/control.rs`, `keyspaces/indexes.rs` | a key and a unique column are entries of a unique index, never the mark `unique` on a property, which reads the whole table. A table and its key become visible in one commit. A reference is checked inside the commit: the parent by its key's index, a delete by an index on the child's columns. One form for equal decimals, so that 1.0 and 1.00 are one key |
| `rrflow/ql/src/sql/{lowering,values}.rs` (new) | statements to writes and reads. A statement that is not on our list is refused by its name before anything runs |
| `rrflow/ql/src/execute/` | `SELECT` over these tables through the paged reader of package 1. First step: count how many recorded statements the SQL planner of the execution library answers rightly over them, and choose by that count |
| `~/database.rs`, `~/stores.rs` (new); `~/{engram_layout,instance,maintenance,backup}.rs`, `installation/{recovery,worker_store}.rs`, `installation/deletion/{census,apply}.rs` | the stores a project has. An application database is a folder under `.rrflow/databases/`, opened on first use and closed when idle, with one allowance of memory for all. Backup, restore and removal name the store they act on; removal asks for each, as it does for a backup. A worker's copy has no databases and says so. A change is written to the audit chain before and after (ADR-0008); what a kill leaves between the two is settled at the next start |
| `rrflow/cli/` | `rrflow sql`, a statement or a shell, on a served project or, through an entry in `rrd-engine`, on a folder |

**Who may open it.** Served by the engine, a database needs a session and every change is in the audit chain; with a damaged context store the engine refuses. Opened as a folder by a program of the owner's, it is guarded by the rights on the files and by nothing else, and the page that describes it says so. Only one of them has it open at a time; the other is told by name that it is in use and how to reach the server.

**In Connectome:** a route file `knowledge/databases.tsx` and `src/features/knowledge/databases/`: the databases, each marked with where it comes from; tables, columns and the file and line that declare them; the references drawn with the cards of `GraphCanvas` (the schema diagram shows the engine's own tables and stays as it is); rows by page; for rrflowDB a place to run a statement, with the editor parts of `src/ui/code`, and a table created by a form. The menu says of Tables, Schema and Databases whose tables each holds.

**Failing tests first:** the 352 migrations of Lemmy give the 56 tables its own schema file lists, with their columns; a block of code between two changes of a table loses neither; `down.sql` beside `up.sql` changes nothing; a migration that cannot be read is named and the rest still adds up; a SQLite file written by another program gives its tables, columns and rows, also with long values, a table without row numbers, a log file beside it, and 50 MB; a damaged one for each bound; its rows are refused without `ProjectSourceRead`, and once the file has become a link or secret. A program of its own opens an rrflowDB, writes, is killed at each step of creating a table and in the middle of a write, and finds every committed row and no other; two writers add the same key and one is refused; one adds a child while another deletes the parent, and one is refused; 1.0 and then 1.00 as a key is refused; a column is added to a table of 100,000 rows without reading or writing one; the insert of row 100,000 reads a bounded number of keys; each value type comes through commit, log, history, batch, index order, contract, SDK and Connectome unchanged; the recorded answers of PostgreSQL 18.6, counted; two statements in one call, a write inside `WITH`, reading or writing a file, and a statement that is not supported are refused by name; a join of everything with everything ends at its limit; names like `..` and `CON` are refused; a session without `DatabaseWrite` cannot write; the context store is damaged and the library opens the folder; a project with a database, open and closed, is removed.

**Records that change:** [rrflowDB](../../docs/reference/components/rrflowdb.md), H-08 and H-12 in Gate H, the pointer in ADR-0001, [the card of 2026-12-21](../questions/2026-12-21-adapters-and-decisions.md), and a section for rrflowDB in the coverage of capabilities.

## 9. Packages 5 and 6

**5. The store** ([ADR-0018](../decisions/0018-upkeep-beside-the-writer.md)).

| Part | Change, and the rule that keeps it safe |
|---|---|
| `rrflow/lsm/src/database/{flush,open,reads,snapshot,drop}.rs`, `database.rs`, `manifest.rs`, `wal.rs`, `inspection.rs`, `tail_repair.rs`, `snapshot_bundle.rs` | a full memory table is closed to writes and read until its segment stands; a second log takes the next writes. The manifest names its first log, and recovery replays that one and every later one in order; only the last may have a torn end; cleaning up keeps all from the first on. At most one table is closed; when a second is full the writer waits. Reads, conflicts, snapshots and exports see both |
| `rrflow/lsm/src/database/{compaction,gc,transactions}.rs`, `compaction.rs` | choose under the lock, build without it, put in place under it. What a running step writes is registered when it is chosen, so cleaning up keeps it. Inputs are named by segment; putting in place checks that those still stand and changes the newest manifest, so a flush meanwhile does not throw the work away. The oldest state a reader still needs is fixed when choosing. A write no longer merges or flushes; it waits only at the hard limit |
| `rrflow/kv/src/hot/store.rs:241` | a step of upkeep no longer holds the store's lock |
| `rrflow/kv/src/access/semantic_commit/{effects,conflicts,retirements}.rs`, `versioned_read/`, `table_statistics/recount.rs`, `access/vector.rs`, `access/index/backfill.rs` | a history entry names its change instead of repeating it; a direction entry holds the other end, the kind, the identity and the times. Conflicts are decided from the key's cursor, without reading content |

The change log is never cut while a history entry names a part of it, and this package cuts none. Tests first: a failure placed at each new step and between them, among them a kill after commits to the second log and before the segment is named; a conflict with a write in the closed table; 50 commits and two flushes during one merge, which still lands; a commit during a large merge takes no longer than one without; a reader that began before a merge sees what it saw; replacing a record with 1,000 versions reads a fixed number of entries; a question about the past answers after an export as before; bytes for a record and a relation, before and after. The format moves, and [its record](../../docs/reference/storage/rrflowkv-current-format.md) with it.

**6. Edits.** The engine's own event record (I-01) comes first, as far as such a notice needs it, because [the data flow](../../docs/architecture/engine-data-flow.md) lets a notice only ask for a reading and never be one. Then `~/attunement/watch.rs`, `watch/{windows,linux,macos}.rs` (new): the operating system names the folders that changed, and only those are listed and read; when it says that it lost some, the whole is listed once. Idle subscriptions and waiting writers stop asking every 10 to 200 milliseconds. Tests first: 1,000 files changed at once; a folder renamed; a lost notice; an idle engine measured for a minute.

**Straight after:** [starting and asking from the command line](command-line-and-local-serving.md), then packages 2 and 4 of [the other plan](answers-at-project-size.md): context from the indexes, and the other screens reading what they show. Its package 3, every text file, is part of package 2 here.

## 10. What each package brings to land

**For a new operation, stage or right,** in packages 2, 3 and 4:

| Where | What |
|---|---|
| `rrd/contract/src/` | the operation in `catalogue/`, its shapes in a module of their own (`source_graph.rs`, `vector_map.rs`, `database.rs`, `attunement/progress.rs`), the right in `audit.rs`. `lib.rs` may not grow: the modules are named there, and re-exports that nothing outside uses leave it |
| `~/invocation.rs`, `~/session/authorization.rs` | the operation's right, and the helper of 4.2 |
| `rrd/server/src/http/`, `rrd/client/src/operations.rs` | the handler and the client's call |
| `rrd/contract/fixtures/rrd-sdk-conformance-v1.json`, then `python scripts/dev/refresh_contract.py` | the document, its digest and the five SDKs |
| Connectome: `src-tauri/src/rrd/client/{source_graph,vector_map,databases}.rs`, `src/rrflow/client/{source-graph,vector-map,databases}.ts` (new), because the files that hold the others are full | the native call and the typed one |
| Connectome: `src/rrflow/views.ts`, `src/rrflow/fixtures/engine-offer.json`, `scripts/view-registry-at-the-pin.json`, `STRUCTURE.md`, `tests/smoke/support/diagnostic.ts`, and one `tests/smoke/*.spec.ts` for each view | the view is known, needs what it needs, and is tried. A view is a route file with its own menu entry; `view.json` comes when the generator does |

New rights change the list that an installation made earlier was sealed with. Before the alpha that means: install again, and the refusal says so.

**For every package:** the change brief in the pull request; one [journal](../../docs/evidence/change-journals/README.md) and its index; the session record; the workspace map; the coverage of capabilities; `selected_tests.py` and `read_closure_allowances.json` where tests move; both `--tighten` runs; the records named in its section.

**In which order:** the engine lands first. Connectome then moves its pin (`src-tauri/Cargo.toml`, `package.json`, both lock files and the three fixtures), lands the same day, and the engine's pointer to it moves with the next engine change that needs it. Both land with `python scripts/dev/land.py land`, whose checks run on this machine.

## 11. The proof

`scripts/dev/real_project/load_proof.py` takes an engine and the folder of a project, adds the project as a person would, and asks the served engine, through public operations only, when each row of section 1 was first true. The targets are data, in `load_targets.toml` beside it. It prints one line for each row: met, missed with the time, or not offered by this engine; and it fails unless all are met. Its own tests run without an engine.

It is run on Kubernetes, on this repository and on Lemmy after each step of a package. Results go to `docs/evidence/real-project/`. Only the program decides that the baseline stands; then the same is shown in Connectome, by hand, on the same projects, and one of them is added beside an engine that already serves another.

No comparison with another product is part of this. That waits until it can be run from Connectome (2026-12-29).

## 12. What the audit changed

Five specialists read the first version against the code on 2027-01-01: loading, vectors and tables, structure, interface, security. None built or ran anything. 60 findings came back, 39 of them in the way of starting. All are answered above; the ones that changed the design:

| First version | Now |
|---|---|
| vectors and tables beside the text stage, under phases the contract allows only after it | the stages in an order of their own, one after the other, and a second job composed from the finished list (4.3) |
| the digest of the tree taken out, with nothing said of what it protected | the accepted state names a job's start; the root folder's identity protects the installation; the file's digest protects its facts |
| "the next path is the whole state of an unfinished pass", kept by a job that a restart replaces | the position belongs to the pass, and the same job goes on |
| every text file read, secrets kept out by six file names | more names, a look at the content, and rules that can never give way |
| a right for each operation left open | a list of rights, and one helper that checks them |
| progress carried by the change stream, which is slower than a load writes | read once a second |
| a merge and a flush without the lock, in one sentence each | two logs, registered outputs, and what each step checks |
| one SQL file is read or it is not | statement by statement |
| references checked beside the commit | inside it |
| packages 3 and 4 at the same time | one after the other |

One proposal was not taken: a first plan that names every stage. The owner decided on 2026-11-10 that the stages are composed from what was found.

## 13. Stop and ask

- when a part would change what an answer means, and not only how it is found;
- when a screen would lose something it shows today;
- when the store to be replaced holds something the owner wrote;
- when a target turns out to be out of reach for a reason found in the design. Then the figure and the reason are reported; the target is not moved quietly.

## 14. What this plan does not know yet

- The times in section 1 are sums from measured parts: 0.5 ms of writing for a record, 4.2 seconds to read and resolve all Go imports on one thread. Nothing of packages 2 to 6 has been run.
- That words, links and time together say more than words alone is a judgement. Package 3 measures it and drops what adds nothing.
- The time to read 2,000 commits of a large history, and to find neighbours for 27,000 files with arithmetic that is the same everywhere, is reasoned and not measured.
- Kubernetes is one language for the most part, and the scratch copy has no Git history. Neither it nor this repository declares tables in files that package 4 reads. Which of Lemmy's statements the SQL reader refuses was read from that reader's source and not tried.
- How smoothly the canvas moves with 30,000 places is not known.
- The Linux and macOS halves of packages 5 and 6 are only tested when somebody starts the full matrix.
