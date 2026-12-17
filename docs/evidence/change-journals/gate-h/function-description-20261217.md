# A function can say what it is for

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/function-description-20261217`

**Owner:** [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); package F1 of the [conversion plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md), which the owner ordered carried out on 2026-12-11

**Starting revision:** `main` at `8596f134a`.

## Change brief

- **Outcome and roadmap item:** Connectome's function view can keep a description, which the client it replaces could; Gate H, the public function catalogue.
- **Current behavior:** `FunctionDefinition` has no such field and refuses unknown ones, so a description cannot be stored.
- **Target behavior:** an optional `description`, at most 1,024 bytes, not blank, without control characters but line breaks and tabs.
- **Scope:** `rrd/contract/src/function/definition.rs`, `validation.rs`, `tests.rs`; `rrd/contract/src/lib.rs`; the engine's function tests; the generated projections; two records.
- **Failure oracle:** an existing definition whose digest changes, or a catalogue at its size limit that no longer fits one physical batch.
- **Research, trace and debugging decisions:** none needed; no new path runs.
- **Stop conditions:** a description needed a second store. It did not: it is part of the definition.

## What was decided

- The description is inside the definition digest. Changing it is a new revision, and a transaction binding that pins the function pins its description too.
- Absent means absent: a definition without one is encoded, and so digested, exactly as before. The golden contract fixture did not change.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrd-contract function` | passed, with the new `a_description_is_part_of_the_definition_and_bounded` |
| `cargo test -p rrd-engine --lib function` | 10 passed; the largest catalogue the contract admits, now with the longest descriptions in it, still fits one physical batch and reads back the same after reopening |
| `python scripts/dev/refresh_contract.py` | 96 operations; the five SDKs, the signal projections and the cited digests refreshed |

## Not done

- Connectome's field for it, which follows the engine pin.
- The SDKs' own suites were left to CI.
