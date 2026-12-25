# 2026-12-24: step 1 of the `AGENTS.md` plan, nothing removed

## Asked

- "resume"

Nothing new was asked. Five cards were still waiting, so the work taken up was the approved plan that depends on none of them: [the `AGENTS.md` plan](../plans/agents-md.md), step 1.

## Changed

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 664 | merged | the cards' four next steps | `.ai/vscode/extension.js` |
| this record's pull request | open | step 1: raw notes, four rules copied to their owners, two decision records | `.ai/notes/README.md`, `.ai/notes/landing-process-history.md`, `.ai/notes/the-twelve-steps.md`, `.ai/decisions/0010-first-party-code-lives-in-this-repository.md`, `.ai/decisions/0011-generated-things-have-one-owner.md`, `docs/operations/agent-sessions.md`, `docs/README.md`, `docs/architecture/code-structure-and-conventions.md` |

Stacked on it, in a second pull request: the draft of the new `AGENTS.md` (`.ai/plans/agents-md-draft.md`), 150 lines against today's 282, every link resolving, all seven fragments the documentation check reads present.

`AGENTS.md` itself is unchanged.

Then, at the owner's word: the plugin gained a read-and-edit window for `AGENTS.md` and pages under `.ai/` (`.ai/vscode/instructions.js`, `.ai/vscode/extension.js`), with each saved change recorded in `.ai/chats/edits-<day>.md` for the session to read.

Then the next view the owner asked for: the real code of a part in plain words, with the plugin's own icon library (`.ai/vscode/code.js`, `.ai/vscode/icons.js`, `.ai/vscode/extension.js`).

A mistake of this session, repaired in the same pull request as the code view: the edit that recorded the owner's words of 2026-12-24 replaced the heading "Records changed with this record" in the owner direction record instead of writing before it. The pull request for the edit window carried that; the heading is back. The cause was a scripted replacement that left out the text it matched.

The owner then reported that neither key opened a window. Cause: the plugin had never loaded. It was copied into the extensions folder on 2026-12-23, which registers it for the default profile, and the project's window uses the profile "Dev". Repaired with `scripts/dev/install_editor_plugin.py`, which packs the plugin and installs it into a named profile; the editor's log then showed it activated in six windows with no error. Written up in `.ai/lessons.md`.

Then, at the owner's word: `/clyffy show agents` and `/clyffy show agents all` (`.claude/commands/clyffy.md`, `scripts/dev/clyffy.py`, `.ai/vscode/extension.js`), with batches above 20 pages.

Last: the rules the draft only links to were compared with their owning records. Twelve more paragraphs of `AGENTS.md` were copied word for word into their owners (`docs/operations/ci.md`, `docs/reference/agent-bootstrap.md`, `docs/roadmap/rrflow-1.0-execution-map.md`, `docs/roadmap/rrflow-1.0.md`, `docs/reference/client/connectome.md`, `docs/README.md`, `.ai/decisions/0002-adaptive-reasoning-governed-effects.md`, the framework).

Then the owner said what the file must be: links, by taxonomy, one shape, a short summary for each section, nothing dumped, each section leading to its domain's records. The draft (`.ai/plans/agents-md-draft.md`) was rewritten to that: 152 lines, 18 domains in five groups, after the limits, each a summary of at most three sentences, one **Go to** and at most five more links. Taken out: the twelve steps, the checks' commands, the decisions and the component pages one by one. `AGENTS.md` is still unchanged. Open: whether "engram for that domain" means the index record (my reading) or the running engine's store.

Then the owner asked to move toward a development version that runs. The engine of this checkout was built in debug, the preview app was built, and both were run on a fresh clone of this repository by a new script, `scripts/dev/real_project/app_run.mjs`: plan shown in 54 s, installed and opened in 113 s, 519 files, 22,214 symbols and 5,097 chunks after 507 s, and a text search that returned the right files. Three faults found are in POAM-105 as items 25 to 27. A mistake on the way: the script's first safety check read the page's title, not the window's, and stopped a run that was in fact a preview; the owner's own Connectome folder was looked at afterwards and had not been written since 2026-11-22.

## Proven

- Each copied text was taken from `AGENTS.md` by its line numbers by a script that first asserted the first and last words of every range, so the copies are the file's own words.
- The repository checks and the structure tests passed; the commands and counts are in the pull request.

## Not proven

- That a window appears on the owner's screen for Ctrl+Alt+E or Ctrl+Alt+C. The log shows the plugin activated; it does not show a window.
- (Now shown, see above: a line-by-line comparison found every non-blank line of `AGENTS.md` in an owner or a note, except a pointer and one paragraph that stands joined on one line.)

## Open

- Step 2: the documentation check expects the session record where it expects the journal.
- Step 3: the draft is written; the owner has not compared it, and the rules it only links to are not yet confirmed word for word against their owners.
- Step 4: `README.md`.
- Five cards wait for the owner: the boundary pattern (5), the editor's functions for AI (2), and three on the cards page.
