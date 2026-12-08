# Benchmark dashboard in the internal build: first increment design

**Status:** active proposed design; changes no gate or POA&M status. Waits for the owner's decision D11 in the [feature plan](agent-branches-time-travel-filtered-vectors-engineering-plan.md#8-decisions-the-owner-makes)
**Coordinate:** `rrflow://rrflow-instance/data/work-package/benchmark-dashboard`
**Owner:** increments B1 and B2 of the [agent branches, time travel and filtered vectors plan](agent-branches-time-travel-filtered-vectors-engineering-plan.md); the Connectome Lab routes of kernel package K12 ([kernel contract](kernel-contract.md)). The [roadmap](rrflow-1.0.md) keeps status authority
**Verified against:** `main` at `bea3c2c` on 2026-12-05. The `connectome/` submodule was not checked out in this session, so no Connectome file was read

## 1. Why it comes first

The owner asked for "an internal build that has quality visuals that make it easy to identify performance and optimizations, so we can get a real baseline". Every increment in the feature plan has a gate, and a gate is only as good as what makes its result visible and comparable across revisions. Today:

- LabReport v1 (`lab/core/src/report.rs`) already describes any run without knowing the test: systems, dimensions, metrics with a better direction, observations with samples and a low-to-high range, verdicts, and three view kinds (`Curve`, `Bars`, `Table`).
- `eval/results/` holds 61 result files from several older harnesses, in more than one shape, with no index.
- Nothing stores a run against the revision that produced it, nothing compares a run with the last accepted one, and nothing draws a report.

## 2. What the first increment delivers

Two pull requests. B1 lands in this repository; B2 lands in `rrflow/connectome-development` through its own pull request, as `AGENTS.md` requires for Connectome work.

### B1: the run store and gate verdicts (this repository)

1. **Run store.** The Lab writes every LabReport v1 to `eval/lab/runs/<benchmark-id>/<revision>-<unix-ms>.json`, and updates one index file per benchmark listing each run's revision, time, host and configuration digest. Nothing is overwritten. Large raw artifacts stay outside Git and are referenced from the report's `artifacts`.
2. **Gate definitions.** One file per increment gate under `lab/definitions/assets/gates/`, holding: gate id, the increment it guards (for example `L1`), metric id, the case it applies to, baseline (`system:<id>` for a reference run in the same report, or `accepted:<revision>` for RRFlow's own last accepted run), comparison (`at-least`, `at-most`, `ratio-at-least`, `ratio-at-most`), the bar, and minimum trials.
3. **Verdicts.** A new runner command evaluates a report against its gates and writes the outcomes into the report's existing `verdicts` (pass, fail, or inconclusive when the low-to-high ranges overlap and the bar asks for a win). No new report schema version: gates use fields LabReport v1 already has.
4. **Accepting a baseline.** A gate's `accepted` baseline moves only when a person accepts a run; the runner records who and when beside the index entry. A run never promotes itself.

### B2: the first views (Connectome, dev-only)

A dev-only Lab route in Connectome, built only in the development build (`python scripts/dev/connectome_dev.py`), reading the run store from disk. It does not talk to the engine and needs none of Connectome's inherited client code. Four views, drawn only from the reports' own `views`, metrics and verdicts:

| View | What it shows | Answers |
|---|---|---|
| **Gate scorecard** | One row per increment gate: metric, baseline, bar, current median with its range, and pass, fail or inconclusive | "Did this change meet its bar?" |
| **RRFlow beside the reference** | Bars per metric, RRFlow and the reference system side by side with low-to-high whiskers, each metric's better direction marked | "Where are we ahead of fjall or Qdrant, and where behind?" |
| **Trend over revisions** | A curve per metric across accepted and candidate revisions, with the accepted baseline as a line and the noise band shaded | "When did this get slower, and which change did it?" |
| **Case matrix** | A table of every case (selectivity, dataset, client count) by metric, each cell coloured by its gate outcome | "Which filters or sizes still fail?" |

Rules for the views: every number comes from a report; a missing observation shows as missing, never as zero; every view links back to the report file and revision it came from; the views follow Connectome's code structure and conventions ([framework](../architecture/code-structure-and-conventions.md)).

## 3. First data it shows

B3's fjall workload 1 run (rrflowLSM against Fjall, five trials each) is the first report the dashboard draws, then B4's filtered vector matrix (RRFlow against Qdrant). Both are recorded baselines with no pass bar yet; Phase 1 and Phase 5 gates are the first ones scored.

## 4. Gate for the dashboard itself

- B1: the same report evaluated twice gives the same verdicts; a report with every RRFlow observation slowed by 20% turns each passing speed gate into a fail; the run store refuses to overwrite a run.
- B2: every view of B1's sample reports renders from the files alone; a report with a missing observation shows it as missing; the route is absent from a production Connectome build.

## 5. Later increments, not designed here

- Per-layer time of one request (kernel K1) drawn as a stacked bar or flame view; LabReport v1 has no stacked view, so that is a schema increment of its own.
- Latency distributions (percentile curves) from raw samples kept as artifacts.
- Running a benchmark from the dashboard. B1 and B2 only read finished runs.

## 6. Open points for the owner

- D11 in the feature plan: render first in Connectome's development build (proposed), or a static page the Lab writes. A static page would be a second renderer to remove later, so it is not proposed.
- Whether runs from CI's shared runners may be shown beside runs from a fixed host. Proposed: shown, but never used as a baseline, and marked by host.
