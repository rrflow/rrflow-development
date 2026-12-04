# POAM-099 — a crate change does not run the engine test that pins every crate's sources

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-099`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2026-12-04. `rrd/engine/tests/direct_read_source_closure.rs` (removed on 2026-12-04, see the progress note) walked every Rust file under `rrflow/`, `rrd/` and `lab/` and fails when a read of the runtime log or a snapshot reducer appears that is not on its list. It is a test of `rrd-engine`, so it runs only when the engine lane tests `rrd-engine`.

The lane selector (`scripts/ci/select_ci_lanes.py`) tests the crates a change touches and only compiles the crates that depend on them. A change to `rrflow-db`, `rrflow-ql`, `rrflow-vector`, `rrflow-core`, `rrflow-cx`, `rrd-server` or a Lab crate therefore passes its gate without the test that reads its files. `PINNED_BY` exists for this kind of dependency and lists only `rrd-contract`.

Pull request #553 added a log read in `rrflow/db/tests/project_address.rs`, passed, merged, and left `main` failing the test. The next candidate that touched `rrd-engine` (#555) found it. No `Main is red` alarm opened, because the push run on `main` selected the same lanes.

## Impact

`main` can fail a guard of the read path for as long as no change touches `rrd-engine`, and the candidate that finds it is not the one that caused it.

## Remediation

One of, the owner's to choose because it changes what every engine candidate costs:

1. The source walk leaves `rrd-engine`'s tests and becomes a script in the scripts lane, which every Rust change already can select cheaply. It needs no compile.
2. The engine lane always builds and runs that one test target.
3. `PINNED_BY` lists `rrd-engine` for every crate the walk reads, which runs the whole `rrd-engine` suite on almost every engine change.

Recommended: 1.

**Chosen by the owner, 2026-12-04:** 1. "Move the fast structural/taxonomy source walk into the scripts lane (zero-compile), and keep type-level and contract-boundary enforcement in the build lane via Rust's type system."

## Owning gates

J-01 owns candidate CI.

Roadmap owner: [Gate J](../../roadmap/rrflow-1.0/gate-j.md).

## Closure evidence

**Progress, 2026-12-04** ([journal](../../evidence/change-journals/gate-j/read-closure-scripts-lane-20261204.md)): the walk is `scripts/ci/check_read_closure.py`, run by the `repository-invariants` job on every candidate with no compile; the Rust test is removed. Locally, an unlisted read added to `rrflow-ql` makes it exit 1. Not yet seen failing a candidate in CI.

Not closed. Closure needs a candidate that adds an unlisted log read in a crate other than `rrd-engine` to fail its own gate.
