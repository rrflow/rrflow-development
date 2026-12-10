# The owner's direction of 2026-12-10 recorded

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/owner-direction-real-data-20261210`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-10-the-internal-build-real-data-results-people-can-share)

**Starting revision:** `main` at `72147f6d8`.

## Why

The owner ordered the internal build's four steps started, and directed that tests use real data with answers that can be checked and that the harness produce results people can share. A durable direction is recorded in the owner's words. This package changes records only.

## What was read

`docs/operations/internal-build.md`; `lab/console/src/command.rs`, `baseline.rs` (first 110 lines), `server.rs`, `run.rs` (first 60 lines); the names in `lab/console/src/measure/records.rs` by search; the module comments of `lab/datasets/src`; `eval/README.md` (first 40 lines); `docs/reference/agent-bootstrap.md` host hooks; the bundled configuration's keys.

Not read: `lab/evals`, `lab/runner`, `lab/benchmarks` and the rest of `lab/datasets`.

## Changed paths

- `docs/roadmap/engine-identity-owner-direction-20261130.md`: the four messages, each against `main`, and the seventeenth entry.
- this record and its index.

## Evidence

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python scripts/ci/check_documentation.py` | passed |

## Not proven

Nothing was built or run for this record. Whether the console runs end to end on the owner's machine is not yet known.

## Follow-up the same day

Three more owner messages were recorded: load the whole repository, the widened field of competitors and components working as one system, and third-party systems joining the lab by configuration. Read for it: `lab/systems/src/adapters/custom.rs`, the first 50 lines of `binding.rs`, the adapter file list. Run for it: `cargo build --release --locked -p rrflow-cli -p rrflow-lab-console` finished; `rrflow-lab-console baseline --configurations shipped --smoke` against a copy of that engine installed, served, measured and saved one run. The SWAG bridge's health check answered and its engine read failed.

## Second follow-up the same day

The owner's statement that the upstream client's code is still inside Connectome was recorded with a count. Run in Connectome at `5b46c2ac`: `python scripts/ci/inherited_lines.py` printed 17,137 of 110,619 lines in 203 of 695 files; after Connectome #161's removal, 16,496. `git blame -w -M` attributes each line; a line whose last commit is at or before `e48f53b1` counts as upstream.

## Roadmap and POA&M

No status change.
