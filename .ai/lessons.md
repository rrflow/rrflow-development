# Lessons

Each entry is something that cost the owner time, what the repository shows about it, and the rule that replaces it. Newest first.

## 2027-01-01: a resume ran finished work again and spent 8.5 million tokens in three minutes

1. **Two research runs had stopped when one model's usage limit was reached.** They reported themselves completed, with nothing collapsed and no word of it.
2. **They were resumed with the client's own resume.** Every prompt had been compared with the first run's, byte for byte, and was the same. The client replays calls in the order they are made, though: the first collapse had changed, so every researcher that came after it ran again. 34 agents started, and the work of 21 researchers that had finished the night before was being done a second time.
3. **Nothing could refuse it.** What a launch would spend was not known before it started, and no limit existed. It was found by reading the run's journal and stopped after three minutes.

**Rules that replace it**

- What a launch spends is admitted before it starts ([what agents spend](../docs/operations/agent-sessions.md#what-agents-spend)). The same resume is now refused in about a second, with its price.
- A stopped run is completed from what it finished, never resumed.
- A check made before a costly step has to check the thing that can go wrong. Comparing the prompts proved that they were the same, not that they would not run.
- A run that could not do its work says so in its result.

## 2026-12-31: a commit that was not checked failed its gate and raised an alarm

1. **A commit was built without a checkout.** Two research runs were reading the working tree, so a one-paragraph framework change and its session record were written as a commit with git's plumbing, on a branch that was never checked out.
2. **No check ran on that tree.** The pull request said so, and the gate then failed on it: the session record named no file in a table, which the editor extension's test requires of every session record. A merge-blocked alarm opened.
3. **The same session's other record passed** only because it happened to have a table of files.

**Rules that replace it**

- A tree that no check has run on is not pushed. When the checkout is in use, the tree is checked where it can be: at the least, each new record through the parser or test that reads that kind of record.
- A session record has an `Asked` section and names the files it changed in a table. The editor extension reads both (`.ai/vscode/model.js`), and its test fails a record without them.
- Saying in a pull request that a check was not run does not replace running it.

## 2026-12-24: the plugin was called installed for a day and had never run

1. **A listing was taken for proof.** On 2026-12-23 the editor plugin was copied into the editor's extensions folder, and `code --list-extensions` listed it. The owner was told it was installed and to reload the window, four times over two days.
2. **It never loaded.** The project's window uses a profile named "Dev". A copied folder is registered for the default profile only. The editor's log held no activation of it in any window, and one line saying it "cannot be installed because it was not found", written each time a session called its link.
3. **The owner found it,** by pressing a key and seeing nothing.

**Rules that replace it**

- "Installed" is claimed from the running program's own record that it loaded the thing, not from a listing: for the editor, `_doActivateExtension` in the window's `exthost.log`.
- The plugin is installed by `scripts/dev/install_editor_plugin.py` into a named profile, never by copying.
- A step the owner is asked to repeat twice without effect is investigated before it is asked a third time.

## 2026-11-27: a rename broke a digest, and a suite that was not run hid three failures

1. **A rename rewrote history.** Pull request 519 replaced folder paths inside `eval/lab/tasks/rrflow-package-planning.json`. Each task there names a repository revision, and its file list is the paths at that revision. A study pins the catalog's SHA-256, so the nightly on `main` went red (issue 520). The same pass on 2026-11-27 first rewrote `eval/inputs`, `eval/results`, `docs/history` and `docs/research` before they were restored.
2. **"Not run" was left standing.** The `Repositories` change was committed with the engine suites not run. Three `workspace_architecture` tests had been failing since.
3. **The plan was wrong about `rrflow-arrow`.** It said `rrflow-cld` absorbs it. A test already forbade the dependency that would create. The plan had not been checked against the tests.

**Rules that replace it**

- A record that names a revision, a digest or a date of measurement is history. A rename script excludes `eval/inputs`, `eval/results`, `eval/lab/tasks`, `docs/evidence`, `docs/history` and `docs/research`; only a link the checker rejects is repointed.
- A structural change is not committed with a suite "not run" when that suite is the one that tests structure. `workspace_architecture` and `direct_read_source_closure` run before any commit that moves or renames.
- Before a plan merges or splits a crate, search the architecture tests for that crate's name.

## 2026-11-26: the first alignment plan was wrong in shape and in method

The plan was section 6 of `docs/architecture/code-structure-and-conventions.md`, written 2026-11-25.

1. **It staged the work like a released product.** Fourteen packages, one pull request each, a nightly between them, renames held back until after splits. After a day, one crate of twelve had its name (`rrd-lsm` → `rrflow-lsm`) and `rrd-store` was still everywhere. This is pre-release. There is no compatibility to protect, so a rename happens in one pass and the errors it surfaces are fixed in the same branch.
2. **It invented a `foundation` tier.** Commit `17914bb92` (2026-11-25) moved the kernel crate to `crates/foundation/rrflow-kernel` and the plan built a tier around it. Nobody asked for a foundation tier. The name described nothing and gave a grab-bag crate a permanent home.
3. **It never asked what the kernel was.** Measured on 2026-11-26, the 12,321-line "kernel" is not a kernel. 6,200 lines are the database's record and schema model, 1,180 lines are used only by the store, 1,451 lines are used only by the contract (which is why the reasoning tree exists twice), and LSM takes only a 249-line digest module from it. The crate existed so that anything could reach anything.
4. **An earlier "absorb" was cosmetic.** Commit `6e4fdbb6b` (2026-11-22) answered "absorb the kernel into the engine" by moving the crate's folder to `crates/authority/rrd-engine/kernel`. It stayed a separate crate. A crate nested in another crate's folder is not part of that crate in Rust; the move satisfied the words and changed nothing.
5. **Its measurement of the store was wrong.** The plan said no store module depended on another upward. A text scan of `crate::` paths missed re-exports at the crate root. In fact the storage port returned the six repositories, and the key-value code called the semantic commit planner, so the key-value layer depended on the layers above it.
6. **It put the layers in a different order from the owner's.** The plan had KV below TX below DB, and made rrflowMX the agent memory layer. The owner's table (in the plan file) has TX below KV, MX as the in-memory leaf, and DB on top.

**Rules that replace it**

- Pre-release: rename and move in one pass; let the compiler and the tests show what broke; fix it there. No alias, re-export shim, forwarding module or second path is left behind, and no step is held back to keep an old name alive.
- A folder or crate name must describe what is in it. If the honest description is "things other crates need", the contents belong to their owners instead.
- Moving a folder is not absorbing. Code is part of a crate when it is a module of that crate.
- Before a crate is moved, renamed or kept, measure who uses each part of it. A plan states the measurement and how it was taken.
- A dependency measurement comes from the compiler (`cargo metadata`, or errors after the move), not from a text scan.
- The owner's component table is the layering. A plan that needs a different order says so in its first line and asks.

## 2026-11-26: reporting

- "Nothing merged" was the owner's view because the local checkout sat on a feature branch with `main` behind, and the official repository never receives pushes. A report says where each change is: the development repository's `main`, the local checkout, the official repository.
- The Connectome alarm hook prints on every message. It is a missing macOS runner on an old run, not a code failure, and the owner ruled that Connectome is not worked on until the engine is reorganized. It is mentioned once, not every reply.
- The macOS runner has still not been made to run reliably and the macOS code is not trusted. That is its own phase, after the restructure.

## 2026-12-21: proof at the project's size, and a trace the owner can read

- Three fixes passed their tests and failed on a clone of this repository: a restored store refused every write; its first fix exceeded the store's 16 MB batch; its second moved a revision that publication checks. A change to storage, restore or indexing is run on the clone, with a release build, before it is called done, and the record names the run.
- A test that passes is run once without the change it proves. One of this day's did not fail without it until it was written against the right store.
- The scripts that ran those proofs were in a session folder that is not kept, so no one else could run them. They belong in `scripts/dev/real_project/`.
- The owner saw several days of work as chaos: each pull request was clean, and nothing showed the series. A session writes its record in `.ai/sessions/` in the pull request of the work, and a reply ends with what changed, where, and what is open.
- A message of the owner used the engine's earlier product name and the gate failed on the record that quoted it. Before a quote is committed, the name checks are run on it.
- Agents ran without a limit of their own. One researcher at the highest effort cost more than ten at a lower one and brought back as much; six runs took 12 to 80 and more minutes of work. A stage gets its steps, minutes and dollars before the run starts, and the default comes from kept traces.
- The limiter counted calls and not answers, and would have stopped an agent inside the step that first told it to finish. What a rule counts is written in its test, with the case where the two readings differ.
- Agents searched the repository through the shell: one command took five and a half minutes, and the waits were longer than the thinking. An agent that reads gets the tools that read, and no shell.
- A pull request was said to be merged because the watch had ended without an error. It had ended because nothing was listed. Landed is what GitHub says of that pull request, and a program that waits names what it saw.

## Standing

- `origin` is the official repository and is never pushed. The only push target is `development`. No force push, no history rewrite, no stash.
- RRD is the daemon: the running service. `rrd-` names the daemon's own crates and nothing else.
- Proposing a layout the owner did not ask for costs more than asking one question. Asking a question the records already answer costs more than reading them.
