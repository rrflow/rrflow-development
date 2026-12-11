# The framework names the Connectome features the conversion plan needs

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/framework-connectome-features-20261211`

**Owner:** the [development framework](../../../architecture/code-structure-and-conventions.md#15-connectome); package 0 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#6-connectomes-features)

**Starting revision:** `main` at `bfb8e4eff` on 2026-12-11; Connectome `main` at `d6a94d58`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-11: "execute", after the plan of the same day. Package 0 of that plan. Gate H, H-06.
- **Current behavior:** section 1.5 of the framework lists ten Connectome features. Two of them exist as folders. Five folders that do exist (`explorer`, `documentation`, `functions`, `control-plane`, `runtime`) are not in the list, and the plan's `access`, `schema` and `projects` have no place.
- **Target behavior:** the framework names seven more features, says which engine subject each shows, which subjects nest inside it, and what stands on Connectome `main` today. It says how a subject inside a feature is named, and that nothing new goes under `features/runtime/`.
- **Scope:** `docs/architecture/code-structure-and-conventions.md`, section 1.5, and this journal. No file in Connectome moves.
- **Failure oracle:** every feature folder the plan creates is named in section 1.5.
- **Stop condition:** the extension would contradict a rule of section 1.5. Not met.

## Files read

`docs/architecture/code-structure-and-conventions.md` sections 1 to 5. In Connectome at `d6a94d58`: the names of the folders under `src/features/` and `src/features/runtime/`, and the file names inside `control-plane`, `runtime/designer`, `runtime/engines`, `runtime/policies` and `runtime/project`. No file body in Connectome was read.

## Evidence

| Check | Result |
|---|---|
| Folders under Connectome `src/features/` | `control-plane`, `create-connection`, `diagnostics`, `documentation`, `explorer`, `functions`, `overview`, `query`, `runtime` |
| Folders under `src/features/runtime/` | 34 |
| `python scripts/knowledge/render_navigation.py`, `python scripts/ci/check_documentation.py` | passed |

## Not proven

- `create-connection` and `overview` are not placed by this change. They belong with `connections` and `workspace` of the 2026-11-28 list, and that move is not planned here.
- No check fails a Connectome folder that the framework does not name; section 3 already records that the layout of 1.5 is not enforced.

## Roadmap and POA&M

No status change.
