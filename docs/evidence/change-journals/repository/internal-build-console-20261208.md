# The internal build: coverage and live measurement panels, baselines and suggested defaults

**Status:** active landing evidence; baselines measured on one machine
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/internal-build-console-20261208`
**Owner:** [Gate J](../../../roadmap/rrflow-1.0/gate-j.md), J-04 (measurement); [the internal build](../../../operations/internal-build.md)

## Change brief

Starting revision: `main` at `a724c89` (pull request 563), branch `claude/project-thread-7vi5de`.

Current behavior: no build shows coverage or measurements. [capability-coverage.md](../../../reference/components/capability-coverage.md) said a Connectome development view reads the coverage record; no such view existed. Nothing measured a running RRD through its public interface and kept the results, and the bundled `[storage]` values had no measurement behind them.

Target: one lab crate, `lab/console` (`rrflow-lab-console`), that counts the coverage record per component, times a running RRD through `rrd-client` and the public vector API, keeps every run as a file, installs and measures baseline storage configurations through the public `rrflow` CLI, works out suggested defaults from the measured runs only, and shows all of it as one page with a toggle per panel. Owner direction of 2026-12-05 asked for an internal build "where we can toggle UI" to check rrflowQL coverage; of 2026-12-07, for "UI measurements and internal builds", "baseline configurations and suggested defaults".

Why a lab crate and not Connectome: `architecture.toml` says the lab measures the product from outside and no product crate depends on a lab crate, so the console never enters the signed distribution; the framework's rule C8 asks a development view to show measured values, never a placeholder. Connectome's checkout is a separate repository with its own pull requests and another package is replacing its client, so a view there could not ship in this package. Connectome can read the same run and coverage files later.

Unchanged: every engine crate, the bundled configuration, the coverage record, the contract.

Failure oracle: a query or exact vector search that returns another answer than the data the console wrote fails the run; the coverage panel must show every row of the record once; a baseline setting not already in the bundled `[storage]` is refused.

Stop conditions: an engine file would have to change (none did; findings went to the POA&M instead); a number would have to be typed by hand.

Research decision: none taken from another product. Trace and debugging decision: `strace` on a served RRD to find the per-request floor; no trace added to the engine.

## Files read in full

`lab/systems/src/adapters/rrflow.rs` (vector adapter, reused), `rrd/client/src/client.rs` (public calls), `rrd/contract/src/deployment/storage_limits.rs`, `rrd/engine/assets/install/default-engram-configuration-v3.toml`, `rrd/engine/src/engine/installation/profile.rs` (`load_engram_configuration`), `rrflow/cli/src/command.rs` (install, serve, stop), `rrd/server/src/http/router.rs` and `envelope.rs` (invocation audit), `rrd/engine/src/engine/invocation.rs` (`record_public_invocation`), `rrflow/ql/src/plan/fields.rs`, `rrflow/ql/src/syntax/parser.rs` around `TokenKind::Number`, `docs/reference/components/capability-coverage.json`.

## Paths created and changed

- Created `lab/console/` (19 Rust files): `coverage`, `engine`, `latency`, `host`, `run`, `measure` (`records`, `vectors`), `baseline`, `defaults`, `panel` (`history`), `server`, `command`, with tests beside each subject.
- Changed `Cargo.toml`, `Cargo.lock`, `architecture.toml` (the crate and its uses), `docs/architecture/workspace-map.md` (regenerated), `.github/workflows/ci-reusable.yml` and `scripts/ci/build_execution_inventory.py` (the crate joins the lab engine suite, J-04).
- Created [the internal-build page](../../../operations/internal-build.md) and its row in the operations index; corrected the coverage page's sentence about who reads the record.
- Created [the baseline evidence](../../console-baselines-20261208/README.md): twelve run files and `suggested-defaults.json`.
- Created [POAM-101](../../../poam/rrflow-1.0-alpha/poam-101.md) and [POAM-102](../../../poam/rrflow-1.0-alpha/poam-102.md).

## Commands and results

| Command | Result |
|---|---|
| `cargo test -p rrflow-lab-console` | 22 passed |
| `cargo clippy -p rrflow-lab-console --tests -- -D warnings` (debug and release) | clean |
| `cargo fmt -p rrflow-lab-console` | applied |
| `cargo build --release -p rrflow-cli -p rrflow-lab-console` | built `rrflow` (14 min 26 s) and the console |
| `rrflow-lab-console baseline --rrflow <release rrflow> --configurations shipped --smoke` | install, serve, 11 operations, stop: passed, every result checked |
| `rrflow-lab-console baseline --rrflow <release rrflow> --repeats 3` | 12 runs, about 97 s each, every result checked; suggestion: keep shipped |
| `rrflow-lab-console serve` against the evidence runs | `200` with a 61 KB page on `/`, `404` elsewhere |
| `python3 scripts/ci/check_architecture.py` | OK, 34 crates |
| `python3 scripts/ci/check_code_shape.py` | OK, none grown |
| `python3 scripts/ci/check_capability_coverage.py` | matches |
| `python3 scripts/ci/check_generated_surfaces.py` | parity, 88 operations |
| `python3 scripts/ci/check_workflow.py` | OK after the crate joined the lab suite |
| `python3 scripts/ci/check_read_closure.py` | OK |
| `python3 scripts/ci/build_execution_inventory.py --check` | OK, 3,996 records |

## Surfaced failures and corrections

- The first live run failed at binding on `n > 500` over an `integer` field: rrflowQL reads every number literal as unsigned. The workload uses an `unsigned` field; the defect is POAM-102.
- Every request costs about 3 ms. `strace` showed each request, a 404 included, writing a 6 KB audit batch and calling `fdatasync` before it answers: 217 syncs for 79 requests in one run. This is POAM-101.
- The engine reports no execution analysis for native record queries, so the console keeps an engine-side time only where one is reported (DataFusion queries); for this workload none was.
- The first suggestion rule picked `no-cold-history` on a 0.99 score because ties went to lower memory, which would have switched off a tier on a 1% difference inside run-to-run noise. The rule now keeps the shipped configuration in any tie that includes it.

- Candidate CI on `2dc57d8` failed `pipeline / repository invariants`: `rrd/engine/tests/workspace_architecture/dependencies.rs` requires every lab crate in `LAB_TIERS`, and the console was not listed. It depends only on `rrflow-lab-systems`, so it was added to the domain tier; `cargo test -p rrd-engine --test workspace_architecture` then passed, 36 of 36. That test had not been run locally before the first push.

## Checks not run

The full candidate CI, other crates' test suites, and `check_documentation.py` beyond this package's records were not run here; Windows and macOS were not measured; concurrent clients were not measured.

## Remaining known errors

POAM-101 (audit sync on every request, H-05) and POAM-102 (number literals, H-08b) are open. Queries over 2,200 records take about 100 ms and exact vector search over 2,000 vectors about 88 ms; their causes are not yet traced (POAM-080 covers part of the vector cost).

## Roadmap and POA&M status

No roadmap item changes status. POAM-101 and POAM-102 are added, open.
