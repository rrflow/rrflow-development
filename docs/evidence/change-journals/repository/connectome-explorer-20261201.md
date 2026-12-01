# Connectome's Explorer and record inspector run on RRFlow; the Tables tab is folded in

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-explorer-20261201`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

## Change brief

**Baseline:** engine `main` at `5b4702b34`, with Connectome pinned at `2b5c36fe`.

**Why:**
- The owner said "go" to the next view on the map.
- The 2026-12-01 instruction is to plan a pass in the scratch pad, then implement it in one pass. The plan was written first, and its decisions are recorded here and in the pull request.

**Current behaviour:**
- The inherited Explorer, its record creator and the global inspector drawer ran the other database's language through that database's client.
- They opened only for old saved connection profiles.
- Knowledge › Tables read up to 50 rows of a table as display text, with no writes.
- The Query view had its own read-only inspector.

**Target:**
- One Explorer at Knowledge › Tables, one inspector and one record editor, all on the open project's engine session, with every inherited capability kept or stated.
- Map step 4 applies: convert in place, fold the parallel tab in, capture both themes.

**Failure oracle:**
- a captured state is neither reproduced nor improved;
- an RRFlow route reaches the inherited client;
- a feature imports another feature;
- a file grows past its size baseline;
- a smoke step fails.

**Stop conditions:** none reached.

**Research decision:**
- Read in this repository:
  - `rrd/contract/src/transaction.rs` and `data.rs`: the mutations, DataValue, the geo values and the relation rules;
  - `rrd/contract/src/identity.rs`: ids are canonical and required;
  - `rrflow/ql/src/syntax/parser.rs`: no ORDER BY, OFFSET, COUNT or OR;
  - `rrflow/ql/src/plan/fields.rs`: the built-in fields per family.
- Read in Connectome: `src-tauri/src/rrd/client/transaction.rs` and every file converted.

**Trace and debugging decision:** none.

## Decisions

- **No engine change.** `put_record`, `put_relation` and `retire_data`, previewed and then committed through the native client, cover the creator, edits and deletes.
- **One read of up to 1,000 rows.**
  - rrflowQL has no ORDER BY, OFFSET or COUNT, so the Explorer pages, sorts and counts within one read, in identity order, and says so when a table holds more.
  - The engine package that removes this is rrflowQL ordering, offset or continuation, and count.
  - The agent took this default; it is recorded for the owner.
- **Writes go through the engine's preview, which is the confirmation.**
  - Nothing is written until it is committed.
  - Delete becomes retire, so earlier versions stay in history.
- **One inspector and one record editor**, under `src/providers/Inspector/`, opened from any view.
- **Knowledge › Graph is kept.**
  - The map first listed it as a parallel tab. It is the August `graph` view that `scripts/check-menu.mjs` keeps in the menu floor, and it shares only a record panel with the Explorer.
  - This is the agent's reading, for the owner; the map now says so.

## Verified for the record

**Connectome pull request 129**, merged as `b194c5b0` after every CI job passed, the macOS native job included.

*Commits:*
- `248a779d` moves the files.
- `1d0de55e` converts them.
- `485564f7` records the capabilities.
- `527c18fc` adds the capture steps and fixes a font.
- `11731c47` keeps the capture.

*What the Explorer now does:*
- **Lists the schema's tables** with:
  - an icon per model;
  - pins;
  - search;
  - hide, reveal and resize.
- **Shows one table's records** with:
  - typed cells, and `kind:id` links for ids and relation ends;
  - a geo row's point or box in degrees, which opens a map;
  - a filter the engine checks.
- **Pages, sorts and counts** within one read.
- **Selects rows,** copies them, and queries a record in a new Query view tab.
- **Creates, duplicates, edits and retires records,** every write through the engine's preview.

*The inspector:*
- reads a record by identity;
- walks back through what was opened;
- jumps to a typed `kind:id`;
- lists incoming and outgoing relations, read by endpoint.

*Removed:*
- the inherited `/c/$connection/explorer` mount and its flag;
- the inherited relation graph's dead files;
- the inherited cells;
- `src/features/runtime/tables/`;
- the Query view's own inspector;
- an unused coordinates dependency.

*Records:*
- **Capability record, Explorer and records** (43 rows):

  | | Native | Partial | No native UI | Engine cannot | Missing | Not applicable |
  |---|---|---|---|---|---|---|
  | Before | 1 | 8 | 23 | 8 | 1 | 2 |
  | After | 25 | 11 | 2 | 2 | 1 | 2 |

  - Rows of other areas that cited the moved files were corrected.
- **Requirement record:**
  - 240 of 348 capabilities not yet native (was 270);
  - 39 inherited-client importers (was 53);
  - 60 of 66 visual items not yet shown (was 61).

*Local verification (Windows):*
- `pnpm check`: passed, with `scripts/test-explorer.mjs` (11 tests) added.
  - The test caught generated ids of different lengths sorting out of creation order; they are now padded.
- `pnpm build`, then `pnpm test:smoke`: 44 passed, three of them new.
- Desktop capture:
  - preview debug build, `capture-native.mjs --window 1440x900 --only explorer`, both themes;
  - 13 states each, 0 failed, over a fresh engram seeded by the native fixture;
  - each state judged by eye against `tests/visual/baseline/inherited/38142b7`.
- The capture found two defects, both fixed before the baseline was kept:
  - the view had no height inside the runtime shell;
  - the inspector's address box used a font the desktop build does not bundle.

**Not run:**
- the macOS native job locally;
- a pixel comparison, since the views differ by design.

## What changed here

- **`docs/roadmap/engine-identity-owner-direction-20261130.md`:**
  - map step 3 records the Explorer package and what it left open;
  - the Explorer row names what the engine lacks and why Knowledge › Graph is kept.
- **`connectome`:** the pin moves from `2b5c36fe` to `b194c5b0`, the merge of pull request 129 on Connectome `main`.

## Verification (Windows, local)

- `render_navigation.py`: OK, one index updated.
- `check_documentation.py`: OK.
- `check_architecture.py`: OK.
- `build_execution_inventory.py --check`: OK once the builder ran with the new pin staged.
- No engine code changed, so no Cargo test of the engine was run.

No roadmap status changed.
