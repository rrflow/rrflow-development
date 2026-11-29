# Owner prompts are saved, recorded and reconciled with the records

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/owner-direction-capture-20261129`
**Owner:** [Engine structure owner direction of 2026-11-24 to 2026-11-29](../../../roadmap/engine-structure-owner-direction-20261129.md); [development framework](../../../architecture/code-structure-and-conventions.md).

## Change brief

Baseline: `main` at `edb5e62a8`. The owner asked on 2026-11-29: "ensure all branches are absorbed and that my prompts are actually being captured and updating anything existing that conflicts".

Current behavior: owner prompts reached a record only when a session chose to write one; the last owner-direction record was of 2026-11-20. Prompts were dumped once, on 2026-11-09, into `eval/inputs/staging/` as evaluation input. The owner asked on 2026-11-09 and 2026-11-11 for chats to be saved under `.ai`; nothing did that.

Target: every prompt saved on the owner's machine as it is typed; one record of the owner's direction for 2026-11-24 to 2026-11-29 and of earlier direction no record held; every record that contradicted later direction corrected or, where two owner statements disagree, both recorded for the owner.

Failure oracle: `check_documentation.py` or the prompt-log tests fail; a record claims an owner decision the transcripts do not hold. Stop condition: a correction would decide between two owner statements.

Research decision: none. Trace and debugging decision: none.

## Branches

Read on 2026-11-29. Development repository: `main` only, no open pull request apart from 525. Connectome development repository: `main` only, none open. Every branch on the official repository and every stale `swag-delivery` remote-tracking ref has no commit missing from development `main` (`git rev-list --count development/main..<ref>` is 0 for each). Sibling checkouts outside this repository: `connectome.split-retired` holds only file-mode changes; `connectome-legacy-surreal-qdrant` has its branch pushed; the old `devlabs/connectome` holds nine Connectome architecture-check files whose plans are archived on Connectome `main` and whose code is not. Nothing was deleted or moved.

## How the prompts were checked

`scripts/dev/prompt_log.py backfill` read the five session transcripts on the owner's machine: 535 prompts, 2026-09-23 to 2026-11-29, now in `.ai/chats/` (ignored by Git). Those from 2026-11-09 to 2026-11-29 were compared with the session memory and this repository's records, by two read-only audits (11-09 to 11-14, 11-15 to 11-20) and by reading 11-24 to 11-29 directly. Every quotation in the owner-direction record was checked against the extracted text.

Two findings were not taken from the audits as written:

- The audit proposed correcting `tiered-persistence.md` to "CLD is a columnar copy first". The 11-14 prompt behind that is the owner sending back three proposals as questions; a session read it as acceptance of all three, and the owner later rejected the third. It is recorded as conflict 5, not applied.
- The component table of 2026-11-26 was checked for origin: no assistant message in the transcripts contains it before the owner's paste.

## What changed

- New: `docs/roadmap/engine-structure-owner-direction-20261129.md`, indexed in `docs/roadmap/README.md`.
- New: `scripts/dev/prompt_log.py` and `scripts/dev/test_prompt_log.py`; the tests join the script-tests job. `.gitignore` ignores `.ai/chats/`. The owner's local editor settings run `prompt_log.py capture` on every prompt; that file is not in the repository.
- `AGENTS.md`: a block that owner direction is written into the owner-direction record with the work it governs, that pasted text is not the owner's words, and that two disagreeing owner statements are both recorded and asked about.
- Corrected: the system overview (freeze lifted; `rrflow-core` without a kernel alias; the in-memory store's location; conflict 1 at rrflowMX); the roadmap's order and the roadmap index; the kernel contract's status, Lab location and COSTAR sentence; the engine-baselines direction's COSTAR row; the lineage record (the earlier internal name is rrflowLSM's; MX never folded); `README.md` (what RRFlow is); `rrflow-core`'s manifest description and crate doc line; `.ai/README.md`.
- Framework: the owner's component definitions in 1.2, the three kinds of code in 1.3, processes in 1.6 (restored from the record of 2026-11-25, which the rewrite of 2026-11-28 had dropped), the roadmap as the owner of product order in 4, the six conflicts and the earlier Qdrant integration in 5.

## Verification (Windows, local)

- `python scripts/dev/test_prompt_log.py`: 3 passed. `prompt_log.py capture` with an empty prompt, with invalid JSON, and with the script missing behind the hook's guard: exit 0 each time.
- `render_navigation.py`, `check_documentation.py`, `check_architecture.py`, `check_code_shape.py`, `check_workflow.py`, `check_selected_tests.py`, `check_generated_surfaces.py`, `build_execution_inventory.py --check`; `test_architecture`, `test_code_shape`, `test_select_ci_lanes`: OK.
- `cargo test -p rrd-engine --test workspace_architecture`: the first run failed `retired_pre_release_identity_is_absent_from_the_active_repository`, because the two new records named the earlier product, which only the lineage records may. They now point to the lineage record; 36 passed.
- Not run: any `cargo` suite; the only Rust change is one doc-comment line in `rrflow-core`, at the same line count.

## Not done

- The six owner conflicts are open.
- The direction recorded in "Earlier direction that no record held" is recorded, not built.
- The old `devlabs/connectome` files belong to the Connectome package; they were left in place.

No roadmap status changed.
