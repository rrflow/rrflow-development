# The owner approved Connectome's in-place conversion; the map now builds on what Connectome already has

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-conversion-approved-20261201`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md).

## Change brief

Baseline: `main` at `4bc8370a1`, Connectome at `c39d8888`. Asked to approve the conversion map with the move of the established UI pieces, whether Connectome comes now, and whether to re-run the macOS job behind Connectome's merge alarm, the owner answered "go" on 2026-12-01. Starting the work showed two errors in the map: the ratchet it planned to add already exists in Connectome, with a 348-capability parity inventory and a 66-item visual checklist; and it named the inherited `src/components/` as the destination, where the framework's rules C1 and C5 put shared code in `shared` with `PascalCase.tsx` component files. Target: the answer recorded; the map corrected; the order recorded in the roadmap, the framework and the restructure plan.

Failure oracle: a record still holds Connectome's conversion behind the ACID proof, or the map still plans a check Connectome already has. Stop conditions: none reached.

Research decision: none. Trace and debugging decision: none.

## Verified for the record

- Connectome run 45672191968: the failed jobs were re-run; `Native macos-15` succeeded and the run concluded `success`; issue 122 is closed.
- Connectome at `c39d8888`: `scripts/check-native-client-requirement.mjs`, `scripts/native-client-requirement.mjs`, `docs/native-client-requirement.json` (4 dependencies, 55 importers, parity counts, 66 visual items), `docs/inherited-capability-parity.json` (348 capabilities; status counts by script), `tests/visual/PARITY.md` (66 items).
- Framework rules C1 and C5 and the note at the end of section 3, read in `docs/architecture/code-structure-and-conventions.md`.
- Connectome pull request 123 (the first move): five byte-identical renames; `pnpm check`, `pnpm build` and 38 smoke tests passed locally.

## What changed

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the owner's answer and how it was read; the map's destination is `src/shared/`; the existing ratchet, parity inventory and visual checklist named; steps 1, 2 and 7 corrected; the order question settled.
- `docs/roadmap/rrflow-1.0.md`, `docs/architecture/code-structure-and-conventions.md` section 4, `.ai/plans/engine-restructure.md` row 13: the in-place conversion proceeds now.

## Verification (Windows, local)

- `render_navigation.py`: OK, one index updated. `check_documentation.py`: OK. `check_architecture.py`: OK. `build_execution_inventory.py --check`: OK after the builder ran (an earlier drift came from the Connectome gitlink, which had been staged by mistake while the submodule sat on the pull request 123 branch; it was unstaged, and the pin is not moved here).
- No engine code changed, so no Cargo test was run.

No roadmap status changed.
