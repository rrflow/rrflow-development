# The owner's answer on rrflowCX, and the namespace statement recorded

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/owner-direction-namespaces-20261203`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), fourth entry of 2026-12-03

**Starting revision:** `main` at `3eafbeb94`.

## Why

The owner answered the question the record had asked ("i kust meant rrflowCX that was a mistype") and, in the same message, named connectomeML, repeated that a missing engine capability is built in the engine, and asked for "a namespace system where we have different project able to work off the running engine". The whole message is in the owner-direction record. A durable owner direction is recorded in the owner's words; this package changes records only.

## What was read

- The owner-direction record, lines 140 to 185 and its list of changed records.
- [Instance topology](../../../architecture/instance-topology.md), lines 1 to 80; the [engram organisation contract](../../../reference/data/engram-organisation.md), lines 1 to 40 and its package table; Gate H's H-10 and H-11 rows; [POAM-020](../../../poam/rrflow-1.0-alpha/poam-020.md).
- By search: `connectomeML` in the repository outside `connectome/` (two records and the owner's local prompt log); `rrflowVCX` under `docs/` and the README (this record only); `RrdEngine` in `rrd/server/src`; `instance:` in `rrd/engine/src/engine/query.rs`; the head comment of `rrd/engine/src/engine/instance_registry.rs`.

Not read: the rest of instance topology and the organisation contract; the Connectome submodule; the bodies of the server and registry modules beyond the lines named.

## Changed paths

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the message, its table, the three disagreeing owner statements, two questions, and the tenth entry under the changed records. The rrflowVCX question is marked answered.
- `docs/reference/components/one-engine.md`: one line under what scopes the data.
- this record and its index.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

- Nothing was built or run.
- The disagreement is recorded, not resolved. Instance topology and the organisation contract still say one engine for each project, and stay so until the owner answers.
- Connectome's count of converted files and capabilities is the earlier entry's, not counted again.

## Roadmap and POA&M

No status change.
