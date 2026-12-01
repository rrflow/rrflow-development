# Connectome's Query view runs on RRFlow; the Query lab is folded into it

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-query-view-20261201`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

## Change brief

**Baseline:**
- Engine `main` at `9a7b4c487`, with Connectome pinned at `007ba238`.
- Connectome's desktop crate pins the engine's client and contract crates at `3564b705`.

**Why:**
- The owner said "go" to the next pass, the Query view, then "plan it out on scratch pad so you can properly then do a pass to implement it all cleanly".
- The plan was written to the session's scratch pad first.
- Its decisions are recorded here and in the pull requests.

**Current behaviour:**
- The inherited Query view ran another database's language through that database's client.
- It opened only for old saved connection profiles, which the shipped Connectome no longer reaches.
- Labs › Query lab was a separate, single-query runtime tab beside it.

**Target:**
- One Query view at Labs › Query lab, running rrflowQL against the open project's engine session, with every capability the inherited view had.
- Map step 4: convert in place, fold the parallel tab in, capture both themes.

**Failure oracle:**
- a captured state is neither reproduced nor improved;
- an RRFlow route reaches the inherited client;
- a feature imports another feature;
- a file grows past its size baseline;
- a smoke step fails.

**Stop conditions:** none reached.

**Research decision:**
- A read-only search of the engine (`rrd/contract`, `rrd/engine`, `rrflow/ql`, `connectome/src-tauri`) for query, live, export, value types, statement separators and parse operations.
- Its key claims were checked against the code (section 1.3 of the plan; the citations are in pull request 127).

**Trace and debugging decision:** none.

## Decisions

- **No engine change.**
  - rrflowQL reads one query per request and has no comment syntax.
  - The view's editor holds a script: `;` outside a string ends a query and `--` starts a note.
  - Each query is sent on its own, with only the parameters it names, as a SQL client runs a script.
  - The engine reads only rrflowQL.
- **Typed values.**
  - The native client flattened values to display text.
  - It now also returns them typed (Connectome pull request 125).
  - The lenses that read the display text are unchanged.
- **Live-query parameters.** The pinned contract's live-query stream already took parameters; the native client now sends them (pull request 125).
- **The embedded mini runner.**
  - It keeps its layout and says it needs an RRFlow engine the page can reach.
  - It never started in the shipped app (`tools/mini-embed.html` lacks its meta tag), and RRFlow has no browser deployment.
  - This is the agent's default, recorded for the owner.
- **The inherited `/c/$connection/query` mount is removed.** It needed the other database's client.

## Verified for the record

**Connectome pull request 125**, merged as `fa514d89`:
- Rows carry `typed` (`src-tauri/src/rrd/view/query_value.rs`), and a live query carries `parameters` (`src-tauri/src/rrd/client/live.rs`).
- Local results:
  - `cargo test --all-targets`: 89 passed.
  - Clippy and rustfmt: clean.
  - The engine-backed live process tests: 4 passed against an engine built from rrflow-development `main` `9a7b4c487`, including a new live query bound to `$at`.
  - `pnpm check`: passed.
- Its first macOS CI job never got a runner (no steps, cancelled at 15 minutes); alarm issue 126.
- The owner approved re-running that one job; it passed, and the alarm closed.

**Connectome pull request 127**, merged as `2b5c36fe`:

*Commits:*
- `2860bfeb` moves the feature to framework 1.5 by pure moves.
- `3c16a06c` converts it.
- `c6e719a1` curves the result graph and updates the records.
- `54c9516b` adds the capture.

*What the Query view now does:*
- runs a script query by query;
- uses the native editor in script mode;
- takes variables typed by the contract;
- shows six result modes: Combined, Individual, Table, Graph, Live, and Plan (the lab's account of how the engine answered);
- opens record links in the shared inspector;
- starts with read-only scripts written from the project's schema.

*What was removed:*
- `src/features/runtime/query-lab/`;
- the inherited mount, its flag, its run and live code;
- the other database's starter scripts;
- the store slices only the view used.

*Shared code that changed:*
- The `~/editor` index no longer carries the inherited client.
- The shared graph canvas takes `curved`; its baseline drops from 659 to 633 lines.
- `commands.tsx` drops from 733 to 651 lines.

*Records:*
- **Capability record, Query studio** (37 rows):

  | | Native | Partial | No native UI | Engine cannot | Missing | Not applicable |
  |---|---|---|---|---|---|---|
  | Before | 8 | 6 | 17 | 3 | 2 | 1 |
  | After | 27 | 5 | 0 | 3 | 1 | 1 |

- **Requirement record:**
  - 270 of 348 capabilities not yet native (was 289);
  - 53 inherited-client importers (was 55);
  - 61 of 66 visual items not yet shown (was 66).

*Local verification (Windows):*
- `pnpm check`: passed, with `scripts/test-rrflowql-script.mjs` (8 tests) and `scripts/test-query-view.mjs` (6 tests) added.
- `pnpm build`, then `pnpm test:smoke`: 41 passed, three of them new.
- Desktop capture:
  - preview debug build, `capture-native.mjs --window 1440x900 --only query`, both themes;
  - 15 states each, 0 failed, over a fresh engram seeded by the native fixture.
- Each state was judged by eye against `tests/visual/baseline/inherited/38142b7` and its PARITY.md items. Five of the result graph's six items are met.
- The controls item stays open: there is no pause, because the shared canvas lays the graph out once.

**Not run:**
- the macOS native job for pull request 127 locally;
- a pixel comparison, since the views differ by design.

## What changed here

- **`docs/roadmap/engine-identity-owner-direction-20261130.md`:** map step 3 records the Query package and what it left open. The Query row names what rrflowQL lacks.
- **`connectome`:** the pin moves from `007ba238` to `2b5c36fe`, the merge of pull request 127 on Connectome `main`.

## Verification (Windows, local)

- `render_navigation.py`: OK, one index updated.
- `check_documentation.py`: OK.
- `check_architecture.py`: OK.
- `build_execution_inventory.py --check`: reported drift while the new pin was staged; after the builder ran, no tracked file changed and the check returned OK.
- No engine code changed, so no Cargo test of the engine was run.
- **Connectome `main` after the merges:** the macOS job of its run for `fa514d89` (pull request 125's merge) again got no runner and was cancelled at 15 minutes, raising alarm issue 128 ("Main is red"). No workflow cancels a waiting job, so this is runner capacity, as on pull request 125. The run for `2b5c36fe` is the check that `main` builds.

No roadmap status changed.
