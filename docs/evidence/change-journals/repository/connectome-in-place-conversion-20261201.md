# Connectome's inherited views are converted in place, not rebuilt beside them

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-in-place-conversion-20261201`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md).

## Change brief

Baseline: `main` at `456dc3f90`, Connectome at `c39d8888`. The re-authoring map merged in pull request 530 rebuilt each inherited view in the runtime areas (`src/features/runtime/`) and deleted the old one. On 2026-10-27 the owner had read exactly that, an API reference tab added beside the inherited documentation view, as a parallel path rather than a conversion. On 2026-12-01 the owner said: "you understand we are going to make sure we author in place and get this properly covered by RRFLOW properly". Target: the map converts each view's own files in place, folds the parallel runtime tabs into the converted view, names the obstacle to using the established UI pieces, and holds every Connectome package until the owner has reviewed the design.

Failure oracle: the map still builds a second view for a capability, or names a file, size or rule that was not measured. Stop conditions: no Connectome file is moved or changed; the move of the established UI pieces to `src/components/` waits for the owner's approval of the map.

Research decision: none. Trace and debugging decision: none.

## Verified for the record

- Sizes of the nine inherited view folders and of the runtime tabs that overlap them: `git ls-files` and `wc -l` at Connectome `c39d8888` (for example Query 36 files and 4,728 lines against the Query lab's 5 files and 744 lines).
- `src/routes/runtime/$id/workbench/query.tsx` mounts `QueryLabView` from `src/features/runtime/query-lab/`.
- `scripts/check-architecture.mjs` lines 7 to 17 and 43: a feature does not reach into another; only route files and the embed screen may name a feature from outside `src/features`. The established pieces sit in `src/features/runtime/components/` (`glossary`, `inspector`, `notice`, `query-editor`, `Section`, `stat`) and `src/features/runtime/graph/`.
- The owner's words of 2026-10-27 are from the owner's local prompt record, as quoted in the earlier records.

## What changed

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the owner's message of 2026-12-01; the "What it changes" line on Connectome; the re-authoring map rewritten for conversion in place, with file and line counts per view, the parallel tab each one absorbs, the shared-components obstacle, and seven landing steps.

## Verification (Windows, local)

- `render_navigation.py`: OK, one index updated. `check_documentation.py`: OK. `check_architecture.py`: OK. `build_execution_inventory.py --check`: OK after the builder ran.
- No code changed, so no Cargo or Connectome test was run.

No roadmap status changed.
