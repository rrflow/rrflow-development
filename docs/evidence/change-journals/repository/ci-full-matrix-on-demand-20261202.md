# The full matrix runs only on demand: the nightly is removed from source, and the Java build pins its plugins

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/ci-full-matrix-on-demand-20261202`

**Owner:** the [candidate CI pipeline](../../../operations/ci.md); direction in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entries of 2026-12-02

**Starting revision:** `main` at `18892e5e6`. Open alarms: [#536](https://github.com/rrflow/rrflow-development/issues/536) (nightly, Java SDK lane) and Connectome [#130](https://github.com/rrflow/connectome-development/issues/130).

## Why

- On 2026-12-02 the owner said the nightly "was suppose to be fucking turned off" and that the failures were being cleared, not fixed. The agent's permission check refuses a change that turns CI off without the owner's explicit approval, so the owner was asked.
- The owner answered by running `gh workflow disable ci-nightly.yml` themselves. GitHub then listed `nightly full matrix` as `disabled_manually`.
- The source still said otherwise. `ci-nightly.yml` kept its schedule, `check_workflow.py` refused a full-matrix caller without one, and [CI operations](../../../operations/ci.md) said the matrix runs nightly. This package makes the source match the owner's decision.

## The last nightly alarm, #536

The nightly of 2026-12-01 (run `46774583724`, `main` at `12d5446af`) failed in `supported SDK conformance`. The log:

- `maven cache is not found`;
- `mvn -f sdks/java/pom.xml --batch-mode -Dtest=SdkConformanceTest test` under Maven 3.10.0;
- `The POM for org.apache.maven.plugins:maven-resources-plugin:jar:3.5.0 is missing`, then `Could not find artifact … maven-resources-plugin:jar:3.5.0 in central (https://repo.maven.apache.org/maven2)`, 1.4 seconds after Maven started.

What was read on 2026-12-02:

- **Central serves the plugin.** `maven-metadata.xml` lists 3.5.0, and both its POM and jar answer HTTP 200. The 404 was Central's and did not recur. Its cause is not established.
- **Why the build fetched live.** The repository's Actions cache held 10.22 GB against GitHub's 10 GB limit, almost all of it Rust caches of the nightly's own lanes, so the Maven cache had been evicted.
- **Where the plugin version came from.** `sdks/java/pom.xml` pinned only the compiler and surefire plugins. `maven-resources-plugin` 3.5.0 was the default of the Maven release the workflow installs, not a version this repository chose.

## Change

- **`.github/workflows/ci-nightly.yml` → `ci-full.yml`.** The workflow is renamed `full matrix`, has no `schedule`, and keeps `workflow_dispatch`. Its concurrency group is `ci-full-…`.
- **`scripts/ci/check_workflow.py`.** `verify_full_caller` replaces `verify_nightly_caller` and requires `workflow_dispatch` as the only trigger. A schedule or a push is refused.
- **`.github/workflows/merge-alarm.yml` and `scripts/ci/merge_alarm.py`.** The alarm watches `ci` and `full matrix`. No watched workflow has a schedule, so a `schedule` event is no longer a main-run case.
- **`sdks/java/pom.xml`.** `pluginManagement` pins every default-lifecycle plugin: clean 3.5.0, resources 3.5.0, jar 3.5.1, install 3.2.0, deploy 3.2.0. The plugins the build fetches no longer change with the Maven release that runs it.
  - A pin cannot stop a 404 from Central.
  - The changed POM selects the SDK lane on this pull request, which runs the Java build with no Maven cache. That run is the evidence for #536.
- **Tests:** `test_ci_lanes_policy.py`, `test_merge_alarm.py`, and a comment in `test_select_ci_lanes.py`.
- **Records:**
  - [CI operations](../../../operations/ci.md): the qualification matrix has no schedule, and a dependent's broken behaviour is seen only by a full-matrix run.
  - The [framework](../../../architecture/code-structure-and-conventions.md): the macOS item and the proof line.
  - `select_ci_lanes.py`'s docstring.
  - The owner direction record: the owner's answer and the order of work the owner sent back that day.

## Verification (Windows, local)

- `python scripts/ci/test_ci_lanes_policy.py`: 12 passed.
- `python scripts/ci/test_merge_alarm.py`: 10 passed.
- `python scripts/ci/test_select_ci_lanes.py`: 23 passed.
- `python scripts/ci/check_workflow.py`: `CI policy OK: 8 workflows, 16 substantive jobs, 5 cohesive engine suites, 33 default-feature packages, 9 optional-feature packages, 19 development-container pins`.
- **Not run locally:** the Java build. This machine has no JDK or Maven. The pull request's SDK lane runs it.

## Not covered, and still open

- **#536 stays open** until this pull request's SDK lane passes the Java build from an empty Maven cache. It is then closed by hand with that run cited, because the workflow that opened it no longer runs on its own.
- **The cache budget.** The nightly's caches stop being refreshed and age out within seven days; none was deleted.
- **Connectome's push-to-`main` run** (#130) and **the weekly LSM benchmark schedule** still wait for the owner's answer.
- **Without a schedule, nothing runs macOS, Windows, ARM64, crash or capacity lanes** until someone dispatches `full matrix`. The [framework](../../../architecture/code-structure-and-conventions.md)'s proof line already requires a dispatch after a structural package.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** none.
