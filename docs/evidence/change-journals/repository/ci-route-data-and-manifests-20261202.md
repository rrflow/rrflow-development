# Two failures only the nightly found: the gate now tests crates that read changed data and checks changed manifests

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/ci-route-data-and-manifests-20261202`

**Owner:** the [candidate CI pipeline](../../../operations/ci.md); direction in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entry of 2026-12-02

**Starting revision:** `main` at `12d5446af`. Open alarms: [#536](https://github.com/rrflow/rrflow-development/issues/536) (nightly, Java SDK lane) and Connectome [#130](https://github.com/rrflow/connectome-development/issues/130).

## Why

On 2026-12-02 the owner said the CI failures were being cleared, not fixed, and asked for the history to be confirmed ("FIX THE ACTUAL PROBLEM LOOK AT CONFIRM THE HISTORY").

## The history, read on 2026-12-02

**Sources:** every nightly run since 2026-11-10 (32 runs, 12 failed), each failed job's annotations and log, the alarm issues and their closing comments, and the commits after each failure. Job logs were read with `gh run view --log-failed`.

| Nightly | Failed job | Decisive error | Cause | Cleared by |
|---|---|---|---|---|
| 12-01 `46774583724` | SDK conformance (Java) | `Could not find artifact org.apache.maven.plugins:maven-resources-plugin:jar:3.5.0 in central` | Maven cache evicted (below), then a live fetch from Central failed | open, #536 |
| 11-26, 11-27 | engine suite (product-operations) | `study.rs:877` `this study was configured against an older catalog` | PR 519 changed `eval/lab/tasks/rrflow-package-planning.json`; the gate compiled `rrflow-lab-evals` but did not test it | #521 restored the file; **gate gap open until this package** |
| 11-25 | engram process (Windows) | `git_inputs.rs:421` `unwrap_err() on an Ok value` | test timing exposing POAM-094 | alarm #505 closed by a run that did not yet contain the test fix (#511); product defect open |
| 11-23, 11-24 | optional feature (rrd-engine) | supervisor child `Some(139)` (segfault) | 256 MiB address limit below the 527 MB test binary | #508 raised it to 512 MiB |
| 11-23 | optional feature (rrflow-cli); 100-cycle reopen, three OS | readiness `Disconnected`; `campaign.rs:713` `FailedPrecondition` vs `Conflict` | `crash-test` feature on under `--all-features`; test expectation out of date | #506 |
| 11-20 | ARM64 lifecycle; engram process (Windows) | `a stop reported success while the project is served` | serving shutdown defect | #438 |
| 11-18 | verify | `optional-feature coverage mismatch` | PR 405 changed a crate manifest; the gate never ran `check_workflow.py` | #407; **gate gap open until this package** |
| 11-17 | engram process (macOS), cancelled | `The job was not acquired by Runner of type hosted` | no hosted runner | same-commit re-run |
| 11-16 | engram process (macOS, Windows) | ACL inspection unsupported on macOS; Windows ACL assertion | defect | `a44cc6eab`, then #408 |
| 11-14 | engram process (Windows) | `create qualification principal failed with Windows status 2245` | not established | next nightly passed; no alarm was opened |
| 11-10 | verify and two suites | `retired or split-engine identity remains` | a journal named a retired identity | `b5dbb1c3c`; no alarm was opened |

The main-branch `ci` alarms #392 to #396 and #437 were each closed by a later commit that repaired the cause. Whether each closing run executed the failed test was not verified.

**Connectome.** Five of its six main alarms (#75, #79, #122, #128, #130) were the push-to-`main` run of a commit the merge queue had already run:
- In each case the `Native macos-15` job was cancelled, with `The job was not acquired by Runner of type hosted even after multiple attempts`.
- The queue run of the same commit passed all six jobs every time: `fc0afe43`, `a25e94f2`, `c39d8888`, `fa514d89`, `b194c5b0`.
- Each was cleared by a re-run or by the next push.

**Java lane, 12-01.**
- `sdks/java/pom.xml` pins only the compiler and surefire plugins; resources 3.5.0 is the default of Maven 3.10.0.
- The same Maven built this lane on 11-28 and 11-30.
- The run logged `maven cache is not found`. The repository's Actions cache held 11.1 GB, over GitHub's 10 GB limit, almost all of it Rust caches of the nightly's own lanes (installed reopen and crash on three operating systems, engram process, ARM64), so the Maven cache had been evicted.
- Why Central answered "missing" for an artifact it serves is not established.

## Change

- **`scripts/ci/select_ci_lanes.py`.**
  - Every `Cargo.toml`, root or crate, selects the script lane, which runs `check_workflow.py`. That check derives the engine-suite and optional-feature coverage from the manifests.
  - A change under `eval/` or `fixtures/` adds to the engine lane every crate whose Rust source names the changed path or a folder above it. `data_readers` finds those crates by reading the workspace sources at selection time, skipping `target` and hidden folders; no list is kept by hand.
  - A quoted name counts only with a slash after it, so the JavaScript global `"eval"` in `rrd/engine/src/engine/function/javascript.rs` is not a path; `../eval` is one.
- **`scripts/ci/test_select_ci_lanes.py`:** three new tests and one updated:
  - a crate manifest runs the script and engine lanes;
  - a data change tests exactly the crates that name it, and ignores the JavaScript global and build output;
  - against the real tree, the task file PR 519 changed selects `rrflow-lab-evals`;
  - the root manifest now also selects the script lane.
- **`docs/operations/ci.md`:** the lane table and the rule.
- **The owner direction record:** the owner's words of 2026-12-02 and the history.

## Verification (Windows, local)

- `python scripts/ci/test_select_ci_lanes.py`: 23 passed.
- The two new tests run against the previous `select_ci_lanes.py` (`git show HEAD:`, copied to a scratch folder): both fail.
- Selection on the real tree, one path at a time:

  | Path | Lanes and packages |
  |---|---|
  | `eval/lab/tasks/rrflow-package-planning.json` | scripts and engine: `rrflow-lab-benchmarks`, `-datasets`, `-evals`, `-runner` |
  | `eval/README.md` | docs and scripts, no crate |
  | `eval/capacity-profiles-v1.json` | `rrflow-lab-qualification-storage` |
  | `fixtures/rrd-sdk-conformance-v1.json` | sdk and engine: `rrd-contract`, `rrd-engine`, `rrflow-lab-qualification-storage` |
  | `rrflow/lsm/Cargo.toml` | scripts and engine: `rrflow-lsm` |

  Each selection took under a second.
- `python scripts/ci/check_workflow.py`: `CI policy OK`.
- `python scripts/ci/test_ci_lanes_policy.py`: 12 passed.

## Not covered, and still open

- **The nightly schedule and Connectome's push-to-`main` run.** Both are changes that turn CI off, which the agent's permission check refuses without the owner's explicit approval. Asked on 2026-12-02.
  - With the nightly off, its Rust caches stop filling the 10 GB budget that evicted the Maven cache.
  - The queue run of Connectome commits still needs a hosted macOS runner. Only a runner the owner controls removes that dependency.
- **POAM-094:** a same-length rewrite inside one timestamp step is not seen as drift (`rrflow/lsm/src/filesystem/source.rs`). Only the test was made deterministic. Open.
- **Supervisor test headroom:** the 512 MiB limit (`rrd/engine/src/engine/attunement/linux_supervisor/tests.rs`) was about 9 MiB above the test binary measured on 11-24. It was not re-measured.
- **Windows status 2245 (11-14):** cause not established, and it has not recurred.
- **The prompt hook saved a subagent's report as an owner prompt** in `.ai/chats/2026-12-02.md`. Those lines are not the owner's words.
- **Readers this does not see:** a path assembled one component at a time, such as `.join("eval").join("lab")` in `lab/runner/src/cli/store.rs`. That crate is found through its tests' `../../eval/lab`.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** none.
