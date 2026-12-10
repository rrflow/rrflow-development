# Connectome pinned at `c9bd1d7e`

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-pin-c9bd1d7e-20261210`

**Owner:** the [Connectome checkout](../../../reference/client/connectome.md#repository-checkout); the [owner direction of 2026-12-10](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `25ceee7d9`, with the submodule at `5b46c2ac`.

## Why

The engine repository pinned Connectome three merges behind its `main`, so a checkout showed the submodule as changed and the session-end check could not pass. The pin moves to Connectome `c9bd1d7e`, which itself pins this engine at `e2042ca1`.

## What the pin now includes

| Connectome pull request | What it does |
|---|---|
| #160 | measures how much of Connectome is still the upstream client: `scripts/ci/inherited_lines.py`, `docs/inherited-lines.json` (17,137 lines in 203 files at that commit) |
| #161 | removes 71 upstream declarations nothing uses; 16,496 lines remain |
| #162 | pins the engine at `e2042ca1` and reads the list of projects in the engine's serve announcement |

## Changed paths

- `connectome` (gitlink): `5b46c2ac` to `c9bd1d7e4987`.
- this record and its index.

## Evidence

| Check | Result |
|---|---|
| Connectome #162's own checks, on the commit pinned here | passed: frontend build and smoke, native on Windows, macOS and Linux, SDK and RRD process integration |
| Connectome `main` CI on `c9bd1d7e` | passed |
| Locally, with an engine built from `e2042ca1`, before #162 merged | 37 real-engine process tests, 97 native unit tests, `pnpm check`, the build and 51 smoke tests passed |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

- Connectome was not run against an engine built from this repository's `main` after #594, which adds an optional member to the serving record. Connectome does not read that record's members by name.
- Connectome still starts one engine process for each project.

## Roadmap and POA&M

No status change.
