# 2026-12-22: an editor view of the AI work, and four specialist agents

## Asked

- "concise instructions, 150-175 lines warpoints/ grouped by taxonomy and internal UI vscode plugin that is stored with the code under .ai we should have clear specialized agents with instructioins, and have like other commercial products offer with baseline"
- "It needs to truly be getting built so i can finally start running it and testing it as we develop and have feeature flags"

## Changed

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 652 | open | The framework gives agents and the editor extension a place; the entry points' size is the owner's 150 to 175 lines, not the 40 and 60 written the day before | `docs/architecture/code-structure-and-conventions.md` |
| this record's pull request | open | The editor extension; four specialist agents | `.ai/vscode/model.js`, `.ai/vscode/extension.js`, `.ai/vscode/package.json`, `.ai/vscode/model.test.js`, `.ai/vscode/extension.test.js`, `.ai/agents/warden.md`, `.ai/agents/security.md`, `.ai/agents/ui.md`, `.ai/agents/normalization.md` |

Later the same day:

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 653 | merged | The editor extension and the four agents | as above |
| engine 654 | merged | The plan for `AGENTS.md`, line by line; nothing in it changed | `.ai/plans/agents-md.md` |
| engine 655 | merged | A stub in `.ai/decisions/` with the reason the decision records were in `docs/` | |
| this record's pull request | open | The decision records moved to `.ai/decisions/` on the owner's "yes move it" | `.ai/decisions/`, `docs/decisions/README.md`, `scripts/ci/check_documentation.py`, `scripts/knowledge/render_navigation.py`, `.ai/vscode/extension.js` |

The move: nine records and their index; 152 links in 70 files to them and 94 links inside them rewritten by a script that resolves each link and recomputes it; the check and the generator read `.ai/decisions/` as they read `docs/`; a pointer stays in `docs/decisions/`. Historical journals and evaluation inputs that name the old path as text were left as they were written.

Then, on "a clear tool created that allows you to present the plans, questions", with `devpulselabs` and `devforge` read as examples:

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 656 | merged | The decision records moved to `.ai/decisions/` | as above |
| this record's pull request | open | The extension presents a page: a panel with a button for each option, palette commands, a status-bar count, a notice for a new question, a link a session calls | `.ai/vscode/present.js`, `.ai/vscode/extension.js`, `.ai/vscode/present.test.js`, `.ai/vscode/extension.test.js`, `.ai/vscode/package.json` |

`node --test model.test.js present.test.js extension.test.js`: 13 passed. The last test presents a page, answers it from the panel, reaches a plan by the link, and is refused a path outside `.ai/`, all with a stand-in for the editor. It has still not been run in the editor, and it is not installed.

## What the extension does

A side panel with four views, built from files: questions (coloured by kind, with their files, answered by picking an option or typing), sessions (asked, changed, proven, open, and the files that matter), agents, and decisions. Any part of a session or a question can be copied.

## Proven

- `node --test model.test.js extension.test.js` in `.ai/vscode/`: 8 passed. Six test what a page means, on written pages and on every question page, session record and decision index of this repository, including that every file a question names exists. Two load the editor wiring with a stand-in for the editor: every view builds, a waiting item carries its colour, and answering by choice writes the page.
- `node --check extension.js`.

## Not proven

- **The extension has not been run inside the editor.** The stand-in is not the editor: a mistake in the manifest or in how the editor draws the tree would not be found by these tests.
- Nothing in the repository's checks runs these tests.

## Open

- The repository's `AGENTS.md` is still 282 lines and not grouped by taxonomy.
- No agent is started from its file; a file is instructions, and nothing assigns work by it yet. What "normalization" covers is a reading of one word.
- No feature flag, role, setting for how an AI works, or measurement exists; the extension shows files only.
- Not answered: "devforge"; "reserve the last few internal"; the earlier product name in quotes; what rrflowMX is.
