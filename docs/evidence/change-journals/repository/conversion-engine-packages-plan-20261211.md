# The engine work Connectome's conversion waits on, planned by subject

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/conversion-engine-packages-plan-20261211`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-11-the-conversion-is-planned-by-taxonomy); the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md)

**Starting revision:** `main` at `0e4a9b52a` on 2026-12-11; Connectome `main` at `c9bd1d7e`, then `d6a94d58`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-11: "truly planned out … properly nest properly under existing boundaries properly grouped by taxonomy". Gate H, H-06 (Connectome over the public engine).
- **Current behavior:** Connectome's conversion ledger lists the capabilities the engine cannot serve one row at a time, by the inherited screen they came from. No record grouped them by the engine subject that would serve them, or said where that work goes.
- **Target behavior:** one plan that puts every blocked row in one subject, names the existing boundary and the files for each, and orders the packages.
- **Scope:** documentation only. A new plan record, one entry in the owner direction record, this journal, and the generated indexes.
- **Failure oracle:** the rows of the plan's groups sum to the ledger's count of blocked rows, and each group names files that exist on `main`.
- **Research decision:** none outside the repository.
- **Stop condition:** a group has no existing boundary. Met once: the embedded runner needs a hosted or in-browser engine, and the plan says it waits for kernel package K15.

## What was done

- The 85 rows with status "engine cannot do it" were read in full from Connectome's ledger at `c9bd1d7e` and sorted into eight subjects.
- Connectome pull request 163 (the native Functions view) was green and not set to merge. Its removed source lines (two, neither a screen) and its added colours (red, slate, yellow and orange, all in the palette) were read, and it was set to merge; it merged on 2026-12-11. The ledger then read 73 blocked rows, and the groups were counted again against it.
- The plan was written against the framework record, the workspace map and outlines of the code in each boundary.

## Evidence

| Check | Result |
|---|---|
| Ledger counts at Connectome `d6a94d58`, by a script over `inherited-capability-parity.json` | 182 native, 58 partial, 6 no native screen, 73 engine cannot do it, 6 missing, 23 not applicable; 348 |
| Groups summed | 22 + 10 + 10 + 9 + 6 + 6 + 5 + 5 = 73 |
| `rrflow-kv` uses the schema types | `rrflow/kv/src/access/semantic_commit/schema_check.rs` found by search; not read |
| `python scripts/knowledge/render_navigation.py`, `python scripts/ci/check_documentation.py` | see the pull request's checks |

## Files read

In full: the 85 ledger rows; `docs/architecture/code-structure-and-conventions.md` sections 1 to 5; `docs/architecture/workspace-map.md`; the owner's words in `docs/roadmap/access-and-query-owner-direction-20261207.md`. In part: `rrflow/core/src/schema/types.rs` (lines 1 to 80, 160 to 200), `rrd/contract/src/catalogue/function.rs` (lines 1 to 40). As outlines only: `rrflow/security/src`, `rrd/engine/src/engine/security.rs`, `rrflow/ql/src`, `rrd/contract/src/function` and `catalogue`.

## Not proven

- No file body in any boundary was read, so every new file name in the plan is a proposal.
- The 58 partial rows are not sorted.
- Nothing was built or run.

## Roadmap and POA&M

No status change. The plan notes that no POA&M entry for accounts was found; it is not added here.
