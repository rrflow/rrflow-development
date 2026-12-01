# Connectome's established UI pieces move to `src/shared/ui`; the pin moves to the merged revision

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-shared-ui-20261201`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md).

## Change brief

Baseline: `main` at `60b14a4e1`, Connectome pinned at `c39d8888`, Connectome `main` at `6616defb`. The owner answered "go" again on 2026-12-01, to the next pass the previous report named: move the remaining established UI pieces into Connectome's shared layer. That is step 2 of the conversion map.

Starting that work showed an error in Connectome pull request 123. It put the graph canvas and `Section` in `src/shared/graph/` and `src/shared/components/`, but the framework's sections 1.3 and 1.5 put code that more than one subject uses in `shared/ui/` and pure functions in `shared/lib/`.

Target:
- Connectome pull request 124 moves every piece under `src/shared/ui/` or `src/shared/lib/`.
- The map says so.
- The engine's Connectome pin moves to the merged revision.

Failure oracle: a Connectome screen looks or behaves differently; the guide loses an anchor or signal; a feature imports another feature; a file grows past its size baseline. Stop conditions: none reached.

Research decision: none. Trace and debugging decision: none.

## Verified for the record

Connectome pull request 124, commit `a6a03874`, merged through Connectome's queue as `007ba238`.

**What moved:**
- The glossary became `glossary.ts`, `Hint.tsx`, `Term.tsx` and `GlossaryDrawer.tsx` (rule C5: one component per file).
- The inspector became `InspectorContext.ts`, `InspectorPanel.tsx` and `InspectorObject.tsx`.
- `useGuideSignal`, `useGuideState` and `GuideSignal` moved to `src/shared/ui/guides/useGuideSignals.ts`. The runtime guide engine provides that context.
- `ReadNotice.tsx` moved.
- `Stat.tsx` and `QueryEditor.tsx` moved with their stylesheet rules, which three runtime files now import.
- `format.ts` moved to `src/shared/lib/`.
- The graph canvas folder and `Section` moved under `src/shared/ui/`.

**Size baselines:**
- `RecordRow` and `LinkedList` moved beside the records tab, and the map-build model and its progress view moved beside the vectors tab.
- Those tabs' baselines fell from 1,116 to 1,016 lines and from 999 to 913. No baseline was raised.

**Checks:**
- `check-guides.mjs` also scans `src/shared/ui`.
- The capability inventory cites the new paths.

**Local verification (Windows):**
- `pnpm check`: passed.
- `pnpm test:smoke`: 38 passed.
- `vite build` of Connectome `main` (`6616defb`) and of the branch, with CSS-module names normalised: 2,045 rules each, with the same declarations. The one difference is the guide keyframe's hashed name.

**Not run:** screenshot capture. `tests/visual/capture-native.mjs` needs the desktop and engine built.

## What changed

- `docs/roadmap/engine-identity-owner-direction-20261130.md`:
  - The obstacle paragraph names `shared/ui/` and `shared/lib/`. It records the agent's reading that the inspector and the stat card belong in `shared/ui/` rather than `devkit/`, for the owner to confirm.
  - Step 2 records pull requests 123 and 124.
- `connectome`: the pin moves from `c39d8888` to `007ba238`, the merge of pull request 124 on Connectome `main`.

## Verification (Windows, local)

- `render_navigation.py`: OK, one index updated.
- `check_documentation.py`: OK.
- `check_architecture.py`: OK.
- `build_execution_inventory.py --check`: reported drift while the new pin was staged. After the builder ran, no tracked file changed and the check returned OK.
- No engine code changed, so no Cargo test was run.

No roadmap status changed.
