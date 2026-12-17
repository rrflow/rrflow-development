# A removed function's name can be used again

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/function-lineage-20261217`

**Owner:** [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); package F2 of the [conversion plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md), which the owner ordered carried out on 2026-12-11

**Starting revision:** [the function description](function-description-20261217.md), engine pull request 622.

## Change brief

- **Outcome and roadmap item:** a person removes a function, or stops one running on a kind of write, and can make one of the same name later; Gate H, the public function catalogue.
- **Current behavior:** each function and binding is a chain of revisions that a removal does not break. The engine accepts a removed name only as the revision after its last, carrying that one's digest. No operation told a client either, so a removed name was refused for ever.
- **Target behavior:** `function-lineage-read` returns the last revision and digest of each name asked for, at the current catalogue revision.
- **Scope:** `rrd/contract/src/function/lineage.rs` (new), the operation's entries in the catalogue, OpenAPI, reference, client and server; `rrd/engine/src/engine/function/lineage.rs` (new), which takes the lineage rules out of `catalogue.rs`; their tests and the generated projections.
- **Failure oracle:** a removed name whose answer the engine then refuses, or an answer to a principal without the catalogue's read permission.
- **Research, trace and debugging decisions:** none needed.
- **Stop conditions:** it needed the lineage rule loosened. It did not; the rule is what keeps a receipt's definition unambiguous.

## What was decided

- A read of its own and not more fields in the catalogue, which is content a client sends back whole and whose digest is in every receipt.
- The engine's own check and the read use one lookup. It reads the history once for all the names of a replacement; it read it once for each.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib function` | 10 passed; the lineage test reads a removed function's and a removed binding's last revision, and publishing the revision after each is accepted |
| `cargo test -p rrd-contract --lib function` | 7 passed |
| `cargo test -p rrd-client --test functions` | passed: the operation over HTTP, allowed with the catalogue's read permission and refused without |
| `python scripts/dev/refresh_contract.py` | 97 operations |

## Not done

- A name that never was still costs one read of every catalogue revision, as before. Nothing measured it on a long history.
- Connectome's use of it, which follows the engine pin.
