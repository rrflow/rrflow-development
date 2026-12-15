# One project of a serving process is stopped alone

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/stop-one-project-20261215`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 3; [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the [owner direction of 2026-12-15](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `621046f67`.

## Change brief

- **Outcome and roadmap item:** one running engine serves the owner's projects; POAM-098 step 3. Owner, 2026-12-15: "HAVING THE MAIN SYSTEM RUNNING SO I CAN HAVE DIFFERENT INSTANCES".
- **Current behavior:** a project could join a running process and could not leave it: a stop request addressed to any one project ended the process and every project in it.
- **Target behavior:** a stop request stops the project it names. The process ends with its last project, on an interrupt, or when asked for every project.
- **Scope:** `rrd/engine/src/engine/serving.rs`, `rrd/engine/src/project_router.rs`; `rrd/server/src/http/projects.rs`, `http/server.rs`, `http/websocket/session.rs`, `stop.rs`; `rrflow/cli/src/command.rs`, `installed.rs`, `installed/instances.rs`; the two process tests and `scripts/ci/selected_tests.py`; four records.
- **Failure oracle:** against real processes serving two projects: after one is stopped its record is gone, its name is refused, its neighbour still answers on the same address and process, the stopped project can be attached again under another namespace, and stopping the last one ends the process.
- **Research decision:** none; the behavior extends the existing stop file.
- **Trace and debugging decision:** `serve.project_stopped` on `rrd_server::stop` with the name, the instance, whether the record was withdrawn and the milliseconds.
- **Stop conditions:** stopping one project needed its neighbours' requests or sockets to end. Not met.

## How it works

1. The project is taken out of the router, so a new request for it is refused.
2. Its live sockets close with "going away" at their next look.
3. Its upkeep ends on a blocking thread, because ending it joins worker threads.
4. When the last request it had admitted has ended, its engine is dropped, which closes its storage.
5. Its serving record is withdrawn. As before, the withdrawn record is what tells a requester that the stop has finished.

`rrflow stop --every-project` ends the whole process. A process with one project, named or not, behaves as it did.

## Traceability

The old behavior, any stop ends the process, is replaced, not kept beside the new one. Its tests are carried: `the_daemon_serves_two_installed_projects_and_stops_each_on_its_own_request` and `one_serve_process_serves_two_named_projects_and_stops_each_alone` are the earlier two-project tests with the new expectations, and the attachment test ends its process with `--every-project`.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrd-server --test served_projects` | 4 passed |
| `cargo test -p rrflow-cli --test installed_lifecycle instances::` | 7 passed |
| `cargo test -p rrd-engine --lib` | 548 passed, 12 ignored |
| `cargo test -p rrd-server -p rrd-client --lib --tests`; `cargo test -p rrflow-cli` | every target passed |
| `cargo clippy -p rrd-engine -p rrd-server -p rrflow-cli --all-targets -- -D warnings`; `cargo fmt --all --check` | clean |
| Connectome's `named_projects_share_one_engine_across_namespaces_and_stop_alone`, against this build | passed: four projects, three in one process across two namespaces; one stopped alone while its neighbour's session went on, then attached again under another namespace with its data |

## Failures met

- The attachment lifecycle test waited for a process that now rightly goes on after one project stops, and hung for over ten minutes until its two processes were stopped by hand. It asks for every project now.

## Not proven, and not built

- A request that never ends holds its project's stop open; nothing cuts it off. The requester's own wait limit still applies.
- A stop and an attachment of the same project at the same moment are not tested.
- POAM-098 steps 2, 4, 5, 6 and 7.
