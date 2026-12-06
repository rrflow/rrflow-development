# The daemon serves several installed projects

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/daemon-serves-projects-20261204`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 3; Gate H, H-04; the [server reference](../../../reference/protocol/server.md#several-projects-in-one-process)

**Starting revision:** `main` at `bea3c2ca4`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-04: "Serve multiple projects from the shared daemon", and "please get this absolutely established". POAM-098 step 3.
- **Current behavior:** the server library can serve several projects on one listener (pull request #562). The `rrd-server` executable takes one `--project`, publishes one serving record and registers one project.
- **Target behavior:** `--project` may be given more than once, each `NAMESPACE::PROJECT=PATH`. Each project is opened from its own installed directory, gets its own serving record and registry entry, and a stop request to any one ends the process with every record withdrawn. One unnamed `--project` behaves as before.
- **Scope:** `rrd/server/src/cli.rs`, `cli/tests.rs`, `main.rs`, `process.rs`, `stop.rs`, `lib.rs`; `rrd/server/tests/served_projects.rs` (one test added); the server reference, one-engine page, POAM-098 note.
- **Failure oracle:** `cargo test -p rrd-server --test served_projects the_daemon_serves_two_installed_projects_and_one_stop_request_ends_both`.
- **Research, trace and debug decisions:** none.
- **Stop conditions (none met):** an existing process test has to change; `rrflow serve`, which shares the stop function, changes behavior.

## Decisions made here that the owner did not state

- **A stop request to one project ends the whole process.** One process serves them all; stopping one alone would need a project to be removed from a running server, which is not built.
- **A named project is plain loopback HTTP only.** The arguments refuse TLS and JWT flags with one, because only the plain listener's constructor takes several projects so far.
- **A value is `NAME=PATH` only when the part before the first `=` is a well-formed project name**; anything else is a path, so a path that holds an `=` still works.

## What was read

`rrd/server/src/cli.rs` lines 1 to 175 and its usage text; `main.rs` lines 1 to 30; `process.rs` whole; `stop.rs` lines 1 to 140; `cli/tests.rs` lines 1 to 40; `rrd/server/tests/http_process/daemon.rs` lines 20 to 62; `rrd/engine/src/engine/serving.rs` lines 186 to 200.

Not read: `rrflow/cli/src/installed/serving.rs`, the other caller of `serve_published`, whose signature and behavior are unchanged; the body of the serving record's publish and close.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrd-server --bin rrd-server` | 6 passed, one of them new: several projects each named once; a mix of named and unnamed, a repeated name, and TLS or JWT with a named project are refused |
| `cargo test -p rrd-server --test served_projects` | 4 passed. The new one installs two projects, starts the real executable with both on one port, reads each one's capabilities under its name, gets 421 for a third name, asks one project to stop, and sees the process exit successfully with no serving record left for either |
| `cargo check -p rrd-server --all-targets` | passed, no warnings |
| `cargo clippy -p rrd-server -p rrflow-cli --all-targets -- -D warnings` | clean. The first attempt, on 2026-12-04, was stopped by the host for low memory before it printed a result; it was run again on 2026-12-06 at two build jobs |
| `cargo test -p rrd-server --lib --bins --tests` | 46 passed, 0 failed, across 6 targets, the 23 daemon process tests among them |
| `cargo test -p rrd-client --lib --tests` | 31 passed, 0 failed, 1 ignored |
| `check_read_closure.py`, `check_architecture.py`, `check_code_shape.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

## Not proven, and not built

- The memory that ran short on 2026-12-04 was held by open tools, not by the build: of 63 GB, the editor held 31.8 GB, the WSL virtual machine 24.1 GB and three rust-analyzer instances 14 GB (measured 2026-12-06).
- `rrflow serve` still serves one project.
- A project cannot be added to or removed from a running process.
- TLS, JWT and the WebSocket were not exercised with more than one project.
- No operation crosses projects; the wall is still reached only by tests.
- Nothing is measured.

## Roadmap and POA&M

POAM-098 gains a progress note and stays open.
