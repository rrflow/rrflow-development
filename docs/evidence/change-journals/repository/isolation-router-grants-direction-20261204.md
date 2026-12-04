# The owner's answers on ConnectomeML, isolation and the gate recorded

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/isolation-router-grants-direction-20261204`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-answers-to-the-three-open-questions-2026-12-04); [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md); [POAM-099](../../../poam/rrflow-1.0-alpha/poam-099.md)

**Starting revision:** `main` at `1132a21b3`.

## Why

The record asked three questions on 2026-12-04. The owner answered all three in one pasted text, written in the first person. Documentation comes before code, so this package records the answers and corrects every record they change. It changes no code.

## What was read

- The owner's text, whole, from the prompt log.
- `rrflow/security/src/model.rs` and `authorization.rs` as reported by the delegated read of 2026-12-04 (the grant type and prefix matching); not re-read here.
- The records changed below, at the lines changed.

Not read: the Connectome submodule; `rrd/engine/tests/direct_read_source_closure.rs` beyond what the previous package read.

## Changed paths

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the answers whole; a table of what each settles against `main`; what pull request #553 built against the new answer, marked as the assistant's reading; one question; two earlier questions marked answered; the twelfth entry under the changed records.
- `docs/poam/rrflow-1.0-alpha/poam-098.md`: the remedy rewritten in seven steps for a directory for each project, one router and blocked-by-default grants; the progress note says what the address is now for.
- `docs/poam/rrflow-1.0-alpha/poam-099.md`: the owner's choice of remedy.
- `docs/architecture/code-structure-and-conventions.md`: `connectome-ml/` in the layout as planned; section 1.6. `docs/roadmap/kernel-contract.md`, S6. `docs/reference/components/rrflowkv.md`.
- this record and its index.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |
| `python scripts/ci/check_architecture.py` | passed |

## Not proven

- Nothing was built or run.
- `AGENTS.md` is not changed. Its sentence that Connectome supplies no engine source and the owner's "Connectome should clearly drive the engine" are read as agreeing; the record says so and the owner can correct it.
- Whether the address of pull request #553 stays is recorded as the assistant's reading.

## Roadmap and POA&M

POAM-098's remedy is rewritten; it and POAM-099 stay open.
