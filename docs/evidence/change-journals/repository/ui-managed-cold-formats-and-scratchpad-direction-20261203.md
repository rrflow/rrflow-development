# The cold formats are to be managed from the UI, and the scratchpad is a session's own

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/ui-managed-cold-formats-and-scratchpad-direction-20261203`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entry of 2026-12-03; [POAM-090](../../../poam/rrflow-1.0-alpha/poam-090.md) keeps the cold tier's boundary

**Starting revision:** `main` at `e18ca85bf`.

## Why

On 2026-12-03 the owner wrote:

> WSL was fixed, but why do we even need it?  We want paraquet to be managed by the UI where we have vortex and paraquet we can test with so they should be using the same adapter we have for this no?
> scrtachpad is for each session of thinking and reasoning like codex and chatGPT

`AGENTS.md` requires a durable direction to be written into the current owner-direction record, and every record it contradicts to be corrected in the same pull request. This package is the record. The engine package it calls for is named below and is not in it.

## What was read

- `rrflow/cld/Cargo.toml`: the features `cld-parquet` (default) and `cld-vortex`.
- `rrflow/cld/src/history.rs`: `HistoryFormat`, `HistoryWriter` and the `ColdStorageBackend` trait.
- `rrflow/cld/src/formats.rs`, to its first eighty lines.
- `rrd/contract/src/deployment/cold_history.rs`: `ColdHistoryEncoding`.
- `rrd/contract/src/scoped_configuration.rs`: the eleven members of `ConfigurationSetting`.
- `rrd/engine/Cargo.toml` and `rrflow/cli/Cargo.toml`: where each codec feature is forwarded.
- `rrd/engine/assets/install/default-engram-configuration-v3.toml`: the installed encoding.
- `.github/workflows/ci-reusable.yml`: the lines that build and test with `cld-vortex`.
- Connectome at `75521b13`, by search only: every file under `src/` that names the cold tier, Parquet or Vortex.
- POAM-090 and the open questions of the reference-modules record.

Not read: the codec modules themselves, the engine's cold-history publication and readback, and the Connectome engine tab beyond the lines the search returned.

## What the record now says

- **WSL.** Nothing in the product or the gate needs it. A session used it for local Linux measurements, and the Linux runner gives the same numbers on dispatch.
- **One adapter.** Parquet and Vortex both implement `ColdStorageBackend` in `rrflow/cld`. The owner's expectation holds.
- **Managed by the UI: not built.** Four gaps, engine first: the default build holds Parquet only; the format is fixed at install and is not one of the settings `project-configuration-apply` changes; no engine answer says which formats a build holds; Connectome has no control for either.
- **Scratchpad.** A session's own space for thinking and reasoning. Nothing holds one today.

Two questions are recorded as asked: which builds offer the two formats to the UI, and whether a scratchpad outlives its session.

## Changed paths

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the owner's words of 2026-12-03, the table against `main`, the two questions, and the eighth entry under the records changed.
- `docs/roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md`: open question 2 marked answered.
- this record and its index.

## The engine package this calls for

In the order the owner set on 2026-12-02, an engine gap is an engine package first:

1. The engine reports which cold formats its build holds and which one the engram writes.
2. The cold format becomes a setting that `project-configuration-preview` and `project-configuration-apply` can change. A generation already written is still read with the format its receipt names.
3. Connectome then shows and changes it through those operations.

Which builds carry both codecs waits on the owner's answer.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

Nothing was built or run. The four gaps are read from the named files, not from a running engine.

## Roadmap and POA&M

No status change.
