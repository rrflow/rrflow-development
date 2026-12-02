# The LSM benchmark runs only on demand, and no workflow runs on a schedule

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/lsm-benchmark-on-demand-20261202`

**Owner:** the [candidate CI pipeline](../../../operations/ci.md); direction in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entries of 2026-12-02

**Starting revision:** `main` at `8b0238385`. Open alarms: [#542](https://github.com/rrflow/rrflow-development/issues/542) (#540 removed from the merge queue) and Connectome [#130](https://github.com/rrflow/connectome-development/issues/130).

## Why

- On 2026-12-02 the agent asked whether the weekly LSM benchmark's schedule should go, as the nightly had. The owner answered: "should that schedule go too yes this was suppose to properly included in a full harness and workbench test that we can run our software and then have outside AI tools to test".
- `.github/workflows/rrflow-lsm-benchmark.yml` was the last workflow with a schedule (`17 6 * * 1`, Monday 06:17 UTC). Its last scheduled run, `46495128233` on 2026-11-30, passed.
- Nothing stopped a schedule from coming back. `verify_full_caller` covers only the full-matrix caller.

## Change

- **`.github/workflows/rrflow-lsm-benchmark.yml`.** The `schedule` trigger is removed and `workflow_dispatch` kept. A comment says why.
- **`scripts/ci/check_workflow.py`.** The new `verify_no_schedule` reads every workflow's `on:` block and refuses a `schedule` trigger. `main` runs it over all eight workflows.
- **`scripts/ci/test_ci_lanes_policy.py`.** `test_no_workflow_runs_on_a_schedule` admits the checked-in workflows, then adds a schedule to each in turn and expects the refusal.
- **Records:**
  - [CI operations](../../../operations/ci.md): "Scheduled storage diagnostics" becomes "Storage diagnostics", and the benchmark runs only when dispatched. The qualification section says no workflow runs on a schedule.
  - The [rrflowKV benchmark reference](../../../reference/storage/rrflowkv-benchmark-harness.md): "On-demand diagnostics", and two sentences no longer say "scheduled" or "weekly".
  - The owner direction record: the owner's answer, the pasted continuation kept as context, and what is still open.

## Connectome, in its own repository

Connectome pull request [131](https://github.com/rrflow/connectome-development/pull/131) removes Connectome CI's push-to-`main` run, as the owner approved in the same answer. The merge queue already runs every job on the commit `main` receives. Twice on 2026-12-01, the push run's macOS job got no hosted runner, so GitHub cancelled it and `ci-gate` failed (runs `46733392904` and `46770304077`). The merge-queue runs of those commits had passed. The second failure opened #130, which the pull request closes.

## Alarm #542

Pull request #540 entered the merge queue at 17:30:06 UTC and was removed at 18:32:16 UTC with `CI_TIMEOUT`. No `merge_group` run exists for it: the runs created from 17:00 UTC are for pr-538 and pr-541 only, and the window falls inside GitHub's Actions outage that day. Its pull-request run had passed `ci-gate`. The cause and the evidence are on the issue, and #540 was queued again at 22:32:49 UTC to get its first merge-group run.

## Verification (Windows, local)

- `python scripts/ci/test_ci_lanes_policy.py`: 13 passed.
- `python scripts/ci/check_workflow.py`: `CI policy OK: 8 workflows, 16 substantive jobs, 5 cohesive engine suites, 33 default-feature packages, 9 optional-feature packages, 19 development-container pins`.
- **Failure oracle:** `verify_no_schedule` over `main`'s `rrflow-lsm-benchmark.yml` refuses it: `rrflow-lsm-benchmark.yml: a workflow must not run on a schedule`.

## Not covered, and still open

- **No roadmap item owns the full harness and workbench test** that the owner says the benchmark belongs in. J-04's evaluation harness owns fixed-hardware benchmarks. Nothing yet runs the software for outside AI tools to test, or for nested projects (a frontend and a backend), each behind its own security boundary. That boundary depends on [POAM-097](../../../poam/rrflow-1.0-alpha/poam-097.md).
- **The engine's own `ci` still runs on push to `main`.** The owner's answer covered Connectome's push run only, so this package leaves the engine's unchanged.
- **The benchmark is not run here.** Dispatching it is a person's decision.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** none.
