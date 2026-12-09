# The internal build finds its checkout and shows the saved baselines

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/internal-build-finds-checkout-20261209`
**Owner:** [Gate J](../../../roadmap/rrflow-1.0/gate-j.md), J-04; [the internal build](../../../operations/internal-build.md)

## Change brief

Starting revision: `main` at `2566b7476`.

Current behavior: `rrflow-lab-console serve` read the coverage record and the runs folder relative to the current folder. On the owner's Windows machine it stopped with `io: .\docs/reference/components/capability-coverage.json: The system cannot find the path specified. (os error 3)`. On a fresh checkout started at the root it served a page with no measurements, because the default runs folder is empty and the measured baselines sit under `docs/evidence/`.

Target: the console finds the checkout from the current folder or any folder above it, then from the checkout it was built from (`CARGO_MANIFEST_DIR`), and names both when neither holds the coverage record. `serve` and `panels` show the committed baseline runs until the machine has runs of its own. `measure`, `baseline` and `suggest` keep saving to the local runs folder; they never write into the evidence.

Scope: `lab/console/src/repository.rs` and its tests (new), `command.rs`, `config.rs`, `lib.rs`, `docs/operations/internal-build.md`.

Failure oracle: the three tests in `repository/tests.rs`; `serve` started outside the checkout and inside a subfolder.

Research and trace: none needed. Stop condition: an engine file would have to change (none did).

## Commands and results

| Command | Result |
|---|---|
| `cargo test -p rrflow-lab-console --locked` | 25 passed |
| `cargo clippy -p rrflow-lab-console --tests --locked -- -D warnings` | clean |
| `serve` started in `/tmp` and in `lab/console` | `200`, 61,634-byte page, 12 committed runs shown; console names the checkout and the runs folder |

## Not verified

The owner's error is not reproduced: their checkout's root lacked `docs/reference/components/` although that folder is on `main`. This change makes the console find a checkout that has it, and its error now names every folder it tried. Windows was not run here.
