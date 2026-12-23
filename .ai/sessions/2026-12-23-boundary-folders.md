# 2026-12-23: a folder of records for each boundary

## Asked

- "you need to have this research captured and organized under .ai folder, we then need to discuss the boundary for this rrflowdb?  so we can have the individual folders that are boring and predictable i.e .ai/docs/rrflowdb .ai/docs/rrflowlsm"
- "default opinionated with the ability to alter and extend taking lessons learned from stacks like next.js and angular as opinionated but went too rigid"
- "Imagine how effective and token optimized they would be with all of the paths pre-defined and plunmbing established"

## Decided by the owner, each asked as a choice

- A boundary's folder is named as the product names it: `.ai/docs/rrflowdb`.
- Every boundary has three files: `README.md`, `boundary.md`, `status.md`.
- rrflowDB is the database as a whole, as a caller sees it.
- Existing records move in stages, after the pattern is confirmed on two example boundaries.

## Changed

| Pull request | State when written | What | Files that matter |
|---|---|---|---|
| engine 657 | merged | The extension presents a page and takes an answer from it | `.ai/vscode/present.js` |
| engine 658 | merged | The proposal and its four questions | `.ai/plans/boundary-docs.md`, `.ai/questions/2026-12-23-boundary-pattern.md` |
| this record's pull request | open | The example: two boundary folders, the pattern file, the check, the Boundaries view | `.ai/docs/pattern.toml`, `.ai/docs/README.md`, `.ai/docs/rrflowdb/README.md`, `.ai/docs/rrflowdb/boundary.md`, `.ai/docs/rrflowdb/status.md`, `.ai/docs/rrflowdb/decisions.md`, `.ai/docs/rrflowdb/research/README.md`, `.ai/docs/rrflowlsm/README.md`, `.ai/docs/rrflowlsm/boundary.md`, `.ai/docs/rrflowlsm/status.md`, `scripts/ci/check_documentation.py`, `scripts/knowledge/render_navigation.py`, `.ai/vscode/model.js`, `.ai/vscode/extension.js` |

Moved: `turso-capability-inventory.md` and `project-data-separation-architecture-research.md`, from `docs/research/` to `.ai/docs/rrflowdb/research/`, with 20 links recomputed.

Later the same day, at the owner's word: the extension was installed and named RRFlow (`rrflow.rrflow`, engine 660, merged); then tailored to a reader who is not technical: plain view names, a start-here guide, one search box, pages in a window of their own, two settings (`.ai/vscode/package.json`, `.ai/vscode/extension.js`, `.ai/vscode/walkthrough/`).

The owner then corrected two words I had read wrongly: the "spotlight" is the editor's own focus effect at first start, to be extended so the editor's functions are easy for AI. Built: a session can point the owner at a listed section or a line (`.ai/vscode/model.js`, `.ai/vscode/extension.js`). The real effect cannot be drawn by an extension; `.ai/questions/2026-12-23-editor-spotlight.md` asks where it is built.

The owner then chose a plugin with "cards that are variants". Built: one card frame with three variants, choice, plan and memory (`.ai/vscode/model.js`, `.ai/vscode/present.js`); first used on `.ai/questions/2026-12-23-cards.md`.

The owner answered the plan card with "get it done". Built: the count on the icon, the "what was done" card, the "setting" card (`.ai/vscode/model.js`, `.ai/vscode/present.js`, `.ai/vscode/extension.js`), and the plugin's tests in the gate's documentation job (`.github/workflows/ci-reusable.yml`).

## Proven

- `check_documentation.py` reads the boundary folders: 1,542 records checked. With `status.md` taken away it failed ("required by the pattern and missing"); with an undeclared folder added it failed ("not in the pattern; declare it"); with both put right it passed.
- The extension: `node --test model.test.js present.test.js extension.test.js`, 19 passed, two of them on this repository's own pattern and folders.

## Not proven

- The extension is installed, but no view, the search box, the guide or the separate window has been seen running in the editor by the session. Its tests use a stand-in for the editor.

## Open

- A change to `.ai/vscode/` is a path the gate's lane selector does not know, so it runs every lane and compiles the workspace. Naming `.ai/**` for the documentation lane would be cheaper; not done, because the engine's tracked-file name tests would then not run for such a change.
- **Step 3 of the plan: the owner looks at the two folders and confirms or changes the pattern.**
- The other boundaries are not written; about 130 records are still filed by kind under `docs/`.
- What each folder says is short and new. The longer component pages still stand beside them until they move, so for these two boundaries the same subject is in two places.
- rrflowLSM's notes are not yet one decision record; its narrow interface is not built.
- Still unanswered: "reserve the last few internal"; the earlier product name in quotes; what rrflowMX is. The `AGENTS.md` plan waits for a go.
