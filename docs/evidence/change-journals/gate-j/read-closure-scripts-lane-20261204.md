# The read-closure source walk moved out of the engine's tests

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-j/read-closure-scripts-lane-20261204`

**Owner:** [POAM-099](../../../poam/rrflow-1.0-alpha/poam-099.md); Gate J, J-01; [CI operations](../../../operations/ci.md)

**Starting revision:** `main` at `1132a21b3`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-04: "Move the fast structural/taxonomy source walk into the scripts lane (zero-compile), and keep type-level and contract-boundary enforcement in the build lane via Rust's type system." Gate J, J-01.
- **Current behavior:** `rrd/engine/tests/direct_read_source_closure.rs` walks every Rust file under `rrflow/`, `rrd/` and `lab/`. It runs only when the engine lane tests `rrd-engine`, so a change to another crate passes without it. Pull request #553 merged that way and left `main` failing it.
- **Target behavior:** the same walk, the same six kinds of read and the same 51 listed uses, as `scripts/ci/check_read_closure.py`, run by the `repository-invariants` job on every candidate and by `verify` in the full matrix. It compiles nothing.
- **Scope:** `scripts/ci/check_read_closure.py`, `test_read_closure.py`, `read_closure_allowances.json` (new); `.github/workflows/ci-reusable.yml` (two steps); the Rust test removed; `scripts/ci/build_execution_inventory.py` (its entry); CI operations; POAM-028's citation; POAM-099.
- **Failure oracle:** an unlisted read added to a crate other than `rrd-engine` makes the check exit 1.
- **Research, trace and debug decisions:** none.
- **Stop conditions (none met):** the port finds a different set of uses than the Rust test listed; a listed use has to be dropped to pass.

## Traceability

| Was in the Rust test | Now | Proof it carries over |
|---|---|---|
| Six needles, each built in two halves | `KINDS` in `check_read_closure.py`, built the same way | `test_read_closure.py`: a call counts, a longer identifier does not, whitespace does not hide one |
| `ALLOWED_USES`, 51 entries | `read_closure_allowances.json`, `allowed`, converted by script from the Rust source | the check passes on `main` with 51 listed uses over 1,342 files |
| `KNOWN_DEFICIENT_USES`, empty, each needing a POA&M record that is not closed | `known_deficient`, empty, the same rule | four unit tests |
| Exact equality of found and listed | `compare` | four unit tests: unlisted, gone, changed, equal |

One difference: the Rust test walked the directories; the script reads the files Git tracks or would track. An ignored file is no longer read.

## What was read

`rrd/engine/tests/direct_read_source_closure.rs` lines 1 to 46 and 330 to 494, and its list by script; `scripts/ci/check_architecture.py` (`tracked_rust`, `load_manifest`); the two workflow steps; `docs/operations/ci.md` lines 206 to 222.

Not read: the other jobs of the workflow.

## Evidence

| Command | Result |
|---|---|
| `python scripts/ci/check_read_closure.py` | `read-closure: OK: 1342 Rust files, 51 listed uses` |
| the same, after adding one unlisted `changes_since` call to `rrflow/ql/tests/query.rs` | exit 1: "unstamped_causal_log_page appears 1 time(s) and is not listed"; the probe line was then removed |
| `python scripts/ci/test_read_closure.py` | 14 passed |
| `test_execution_inventory.py`, `test_ci_lanes_policy.py`, `test_select_ci_lanes.py`, `test_selected_tests.py`, `test_architecture.py`, `test_code_shape.py` | passed |
| `python scripts/ci/check_workflow.py`, `check_selected_tests.py`, `check_documentation.py` | passed |
| `cargo check -p rrd-engine --tests` | passed after the test file was removed |

## Not proven

- The check has not yet failed a candidate in CI. The proof above is local. POAM-099 names that as its closure evidence, so it stays open.
- Type-level and contract-boundary enforcement in the build is unchanged; nothing was added there.

## Roadmap and POA&M

POAM-099 gains a progress note and stays open.
