# Plan: one command to run the engine, one to ask it

**State:** proposed 2027-01-01, second version, after the audits of the first by the structure, security, interface and wording specialists. Nothing here is built. It follows [the baseline](project-baseline.md).

**Built from:** the command tree of `rrflow` at `ca4d2f5dd` and [the record that owns it](../../docs/reference/deployment/installed-lifecycle.md#canonical-command-tree); the [documented commands](https://surrealdb.com/docs/reference/cli/db/commands) of the reference database, read that day; one day of serving this checkout.

**Serves:** requirement 6 of [2027-01-01](../../docs/roadmap/engine-identity-owner-direction-20261130.md): the engine is run the way the reference database is run. D-01 in [Gate D](../../docs/roadmap/rrflow-1.0/gate-d.md), H-04 and H-07h in [Gate H](../../docs/roadmap/rrflow-1.0/gate-h.md); H-08g and H-06 for the export. Outcomes OBJ-07 and OBJ-09.

## 1. Every process of the reference database, and ours

| It does | Reference | RRFlow today | After this plan |
|---|---|---|---|
| Make a store when there is none, and serve it | `start` | four commands with one identity and one digest given by hand: `install identity`, `install plan`, `install apply`, `serve` | `rrflow start` |
| A prompt on a running engine | `sql` | in the command tree, not built; only Connectome's editor | `rrflow query` |
| Run a file of statements | `import` | not built | `rrflow query --file FILE` |
| Write the data as a file of statements | `export` | a file that Connectome builds itself, in its own format | `rrflow export`: the project's own current records and relations. It is not a backup |
| Check statements without running them | `validate` | not built | `rrflow query --check` |
| Is it up? An exit code | `is-ready` | `rrflow ready` | as today |
| Repair a store | `fix` | `rrflow repair` handles one case, a damaged end of the log | as today |
| Convert a store of an earlier version | `fix` | nothing converts one | not built, not planned here: pre-release |
| Its version | `version` | `rrflow version` | as today |
| Go on with a newer program | `upgrade` fetches it | `rrflow upgrade` lets a stopped project go on with the program installed now | as today: RRFlow fetches nothing |
| Serve AI tools over standard input | `mcp` | a program of its own, `rrflow-mcp` | not built, not planned here: `rrflow mcp` is in the command tree |
| A named user and a password at start | `--user`, `--pass` | a credential file made at installation | not built, not planned here: sign-in for people has its own direction |
| The context an AI session would be given for a prompt | none | in the command tree, not built | `rrflow context` |

## 2. What a person does and sees

```text
$ rrflow start
This folder is not an RRFlow project yet. Starting it will
  write   .rrflow/                in this folder, kept out of git by a file of its own
          .rrflow-install.lock    in this folder, so that two installs cannot meet
          one line in your list of RRFlow projects
  read    1,685 files of this folder: every file that git does not ignore
  use     at most 2 GiB of memory while reading them
  plan    4f1c…9a02
Go on? [y/N] y
RRFlow listening at http://127.0.0.1:9377
project  default::rrflow   instance-631f54bb18785b14721faaf3
ask it   rrflow query          (in this folder, in another terminal)
stop it  Ctrl+C, or rrflow stop

$ rrflow query
rrflow> FROM record:source-symbol WHERE name = "RrdEngine" PROJECT path, name LIMIT 3;
  path                    name
  rrd/engine/src/lib.rs   RrdEngine
1 row, 4 ms, index source-symbol-name
rrflow>
```

The figures show the form and promise nothing. The statement needs decision 8 of [the answers plan](answers-at-project-size.md): today each one must name its valid time and its commit.

## 3. Decisions, each with its default

| Decision | Question | Chosen | Why, and what would change it |
|---|---|---|---|
| 1 | A new command, or more in `serve`? | `rrflow start`, made of the engine's own plan, apply and serve steps. `serve` keeps its meaning for scripts and supervisors. | `serve` may not write into a project it was not told to. A person needs one command. |
| 2 | What does `start` do in a folder that is installed? | It serves it. It never upgrades, repairs or replaces anything; when one of these is needed it says which command does it. | One command with one meaning. |
| 3 | How is consent given? | One plan is made; the preview is printed from it, with its digest; a yes applies exactly that digest, and a folder that changed meanwhile is asked about again. Without a terminal, `--yes` counts only for installing; reading the source needs `--allow-project-source-read` or `--expect <digest>` as well. | AGENTS.md: preview, explicit configuration and authorization, permissions named. |
| 4 | What does an installation write? | What the preview lists. A file `.rrflow/.gitignore` is added, so that no project's Git follows the store or its credential. | Nothing else keeps another project's Git from it today. |
| 5 | Under which name is it served? | `default::<folder name>`, so the app lists it. A second folder of that name is told to choose one. | The app lists only projects placed in a namespace until package 4 of the answers plan. |
| 6 | Who cuts a text into statements? | The engine, by a read-only operation: text of at most 64 KiB in, the statements with their places out, and where an unfinished rest starts. | One grammar. The command line and Connectome send text and read no statement themselves. |
| 7 | How does `query` sign in? | With the operator's credential of the installation, to the address the running engine recorded, after the same proof `rrflow ready` makes: another process holds the store and the recorded process lives. Otherwise nothing is sent. | A credential must not go to whoever listens on that address. A program of the same user could still do that; it is entered as an open gap. |
| 8 | What is shown, and what is kept? | Control characters in values are escaped. Text comes from the prompt, a file or standard input; an argument is possible and its help says that other programs of the user can see it. No history file. An idle prompt's session ends. | The terminal gives line editing. No new dependency. |
| 9 | Form of the output | A table on a terminal, one JSON row per line into a pipe, `--json` the whole answer with its plan. Exit 0 when every statement was answered, 1 at the first that was refused, which is named. | |
| 10 | The default port | 9377, declared once in `rrd/contract/src/protocol.rs`; the server, the command line, the lab console, the operator with its network policy, the OpenAPI document, the scripts and the guides take it from there or are changed with it. | 9477 lies in the one range in sixteen that an old packet-capture driver damages on loopback ([how it was found](../sessions/2027-01-01-research-records-and-connectome-checks.md)). [The public registry](https://www.iana.org/assignments/service-names-port-numbers/service-names-port-numbers.csv) lists 9375 to 9379 as unassigned. |
| 11 | The form of an export | rrflowQL statements: the tables, then `PUT`, each row with its valid time, and a last line with the counts that says the file is whole. `rrflow query --file` runs it, and accepts only these two kinds of statement unless told otherwise. | A person can read it, and there is one way in. Connectome's own format goes, and files written in it with it. |
| 12 | What an export leaves out | The engine's own tables, memories among them; what is rebuilt from the source; vectors, events, series and geo values, which no statement writes yet. Each is named in the file and in the answer, with its rows. | A file that is taken elsewhere must not carry sessions and memories without a word. |
| 13 | Who may export | A caller with the right to run queries and without a row policy, checked for each page; the audit names it as an export. The file is new, readable only by its owner, never written over another or through a link. | |

`start` and `export` are not in the command tree yet. Their first step is the record that owns it, and the names are put to the owner.

## 4. Package 1: start and ask

After package 1 of the answers plan. The engine's contract changes again, so Connectome's pin moves after it, and the app must first follow an engine that moved (package 4 of that plan; that one fault is mended here if it is not yet).

| Part | Change |
|---|---|
| `docs/reference/deployment/installed-lifecycle.md`, Gate D | `start`, `query`, `context`: names, meaning, files written |
| `rrflow/cli/src/command.rs` | the three commands |
| `rrflow/cli/src/installed/startup.rs` (new) | plan, preview, question, apply, then the serving that exists |
| `rrflow/cli/src/installed/operator_session.rs` (new) | the operator's session on the recorded address, out of `ready`, which then uses it |
| `rrflow/cli/src/installed/query.rs`, `query/{prompt,render}.rs`, `context.rs` (new) | reading, sending, showing; an error marks the place in the text |
| `rrflow/ql/src/syntax/statement.rs` (new) | the splitter that exists in `syntax/schema/parse.rs`, for every kind of statement, with places; a program from `BEGIN` to its end is one |
| `rrd/engine/src/engine/query/statements.rs` (new), `rrd/contract/src/query.rs` | decision 6 as an operation |
| `rrd/contract/src/protocol.rs` and the places of 9477 | decision 10 |
| `rrd/engine`, installation | `.rrflow/.gitignore` among the managed files |
| `rrflow/cli/tests/` | `query` and `context` leave the lists of commands that must be refused (`installed_lifecycle/commands.rs:241-283`, `scripts/ci/selected_tests.py:21-23`) and join those that must work |

**Fails first:** start in an empty folder; in one with its own files; in an installed one; in one whose engine runs already; answered no, where nothing may be written; a file changed between the preview and the yes; without a terminal and without `--yes`, and with `--yes` but without the source permission; a second folder of the same name. A statement over several lines; `;` inside a string; a program; a refused statement in the middle of a file; an engine that is not running; something else listening on the recorded address, which receives nothing; a value with control characters.

**`rrflow context TEXT`** gives the answer of the operation an AI session's prompt calls, as the operator may see it: what was found, from which path, and what was not searched. Until package 2 of the answers plan it is refused on a large project, and the command says so.

## 5. Package 2: export

After package 1 of the answers plan, whose snapshots and current rows it uses. An operation `data-export` (`query-export`, which writes one query's rows as Parquet, exists): pages by a cursor, all at one commit, which the cursor carries. In Connectome, `features/knowledge/dump/` calls it and its writer goes; its restore screen stays, over an operation that checks a file whole before it runs it.

**Fails first:** every value type written and read back equal; a row with an end and one dated in the future; a relation before its ends; an export while another session writes; a file with its last line missing is refused; a memory's unique word is not in the file; a caller with a row policy is refused; the file of one project run in an empty one gives the same counts.

## 6. Package 3: a local connection without TCP

A named pipe on Windows, a Unix socket elsewhere, beside the port. Designed with the security specialist before any code, to these requirements: it grants nothing, and signing in stays as it is; only the same user may open it; no remote client can; the server refuses to start when the name is taken, and never takes over a socket that answers; the client checks owner and process before it sends; the name holds the instance; it is removed on stop. The client opens its stream in two places (`rrd/client/src/endpoint.rs`, `subscription.rs`).

## 7. Order, proof and stopping

Package 1 of the answers plan, then package 1 here; the exports and the local connection after package 2 of the answers plan. Each is one pull request, with a session record and a linked change journal.

Proof on this repository with the release build: a folder becomes a running project with one command and one yes; a second terminal asks it; a file of statements from one project runs in another. The reference database is not run or timed here: comparisons are run from Connectome.

**Stop and ask** when a name is not wanted, when `start` would write something the preview does not list, or when a part needs a new dependency.

## 8. Not in this plan

- `rrflow mcp`, `attune`, `backup`, `salvage`, `uninstall`: in the command tree, each owned by its roadmap item.
- Sign-in for people, and more than one user.
- A log of slow statements. No plan owns it; it is proposed for [the measurement plan](../../docs/roadmap/engine-measurement-view-engineering-plan.md).
- CSV, JSON and Parquet files into tables.

## 9. What the audits changed

| Said in the first version | Found |
|---|---|
| `start` writes `.rrflow/`, nothing else | a lock file and a line in the user's list as well, and nothing keeps Git from the store in other projects |
| it reads the files that Git follows | every file that Git does not ignore, and planning has read them before the question |
| the two first packages share no file | both change the contract, which carries a digest and five client libraries |
| the sample statement | was not valid rrflowQL |
| the command line reaches the splitter through the engine crate | an operation, so that Connectome uses the same one |
| everything is written by an export | only records and relations can be; memories and sessions must not leave by it |
| `--yes` is consent | not for reading the source |
