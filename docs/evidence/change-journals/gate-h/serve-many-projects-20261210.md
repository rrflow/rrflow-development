# `rrflow serve` serves several projects, and the client names the one it wants

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/serve-many-projects-20261210`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 3; [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the [owner direction of 2026-12-10](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `e045f4b3e`.

## Change brief

- **Outcome and roadmap item:** one running engine serves several projects (owner, 2026-12-03); the engine gets what a Connectome view needs before the view is re-authored (owner, 2026-12-10). POAM-098 step 3.
- **Current behavior:** `rrd-server` served several named projects. `rrflow serve`, the command Connectome and a person start, served one. `RrdClient` could not send the `x-rrd-project` header, so nothing but hand-written HTTP could reach a named project, and `rrflow ready` could not prove one.
- **Target behavior:** `rrflow serve --project NAMESPACE::PROJECT=PATH`, once for each project, under the daemon's rules. The client names its project. `rrflow ready --served-as` proves one.
- **Scope:** `rrd/contract/src/identity.rs` (`RRD_PROJECT_HEADER`, `ServedProjectName`); `rrd/client/src/client.rs`, `endpoint.rs`, `transport.rs`, `subscription.rs`; `rrd/server/src/http/projects.rs` (`ServedProjectArgument`, shared by both commands), `http/mod.rs`, `lib.rs`, `cli.rs`, `main.rs`, `cli/tests.rs`; `rrflow/cli/src/command.rs`, `installed.rs`, `installed/serving.rs`; `rrflow/cli/tests/support/running_engine.rs`, `installed_lifecycle/instances.rs`, `installed_reopen.rs`; `scripts/dev/bitemporal_proof.py`; three records.
- **Failure oracle:** two installed projects in one real `rrflow serve`: each proven under its name by a real client with its own credential; a request naming no project, one project's credential under the other's name, and a name not served are each refused; stopping one ends the process and withdraws both records.
- **Research decision:** none.
- **Trace and debugging decision:** the `serve.listening` and `serve.closed` events are written once for each project, with `served_as`.
- **Stop conditions:** the change needed a new serving-record format. Not met; see what is not built.

## Implementation traceability

| Moved | From | To | Evidence |
|---|---|---|---|
| Reading one `--project` value, and the rule that several must each have a distinct name | `rrd/server/src/cli.rs`, `main.rs` (the daemon's binary) | `ServedProjectArgument` in `rrd/server/src/http/projects.rs`, used by `rrd-server` and `rrflow serve` | `a_serving_process_takes_one_project_or_several_named_ones`; the daemon's six argument tests pass unchanged in what they assert |
| The header's name | `rrd-server` | `rrd-contract`, re-exported by the server | `the_client_and_the_server_accept_the_same_project_names` |

## What changed in behavior

- `rrflow serve`'s one-line `--json` announcement no longer has `project_root`, `instance_id` and `instance_registry` at its top. It has `projects`, one entry for each project served, each with those three and `served_as` when it has a name. There is one shape for one project and for several; the readers in this repository are changed with it. Connectome reads this line and is not changed here.
- Without `--project`, `rrflow serve` serves the current directory, as before.
- The crash-test feature's stdin configuration applies only when one project is served.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrflow-cli --test installed_lifecycle one_serve_process` | `one_serve_process_serves_two_named_projects_and_one_stop_ends_both` passed against a real process |
| `cargo test --locked -p rrflow-cli --tests` | every target passed: lifecycle 18, reopen 39 (14 ignored), process 11 (1 ignored), and the others |
| `cargo test --locked -p rrd-server -p rrd-contract --lib --tests` | passed |
| `cargo clippy --locked --all-targets -p rrd-contract -p rrd-client -p rrd-server -p rrflow-cli -- -D warnings`; `cargo fmt --check` | clean |
| `python scripts/ci/check_documentation.py` | passed |

Not run here: `rrd-client`'s own test targets, the SDK conformance lanes and the crash-test feature's tests; candidate CI runs them.

## Not built

- Connectome does not start one process for several projects and does not call `for_project`.
- A serving record does not say the name its project is served under, so `rrflow ready` without `--served-as` cannot prove a project of a process that serves several, and `rrflow instances` does not show the name.
- The TypeScript, Python, Go, Java and .NET clients cannot name a project.
- No operation lists projects or namespaces, or grants and blocks between them.

## Roadmap and POA&M

POAM-098 stays open; a progress entry is added.
