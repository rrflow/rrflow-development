# One router, and a server that serves several projects

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/project-router-20261204`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 3; Gate H, H-04 (one catalogue on every surface) and H-11; the [public contract](../../../reference/protocol/public-contract.md#which-project-a-request-is-for)

**Starting revision:** `main` at `c7676cbeb`.

## Change brief

- **Outcome and roadmap item:** the owner, 2026-12-04: "Serve multiple projects from the shared daemon, but give each Namespace::Project its own isolated storage directory and handle", and "Route all reads, writes, and graph hops through a single ProjectRouter trait with Backend::InProcess(LocalProjectHandle) implemented now and Backend::DedicatedProcess(IpcHandle) stubbed". POAM-098 step 3.
- **Current behavior:** `RrdHttpServer` holds one `AppState` with one `RrdEngine`. Every request reaches that engine. A second project needs a second process and port.
- **Target behavior:**
  - `rrd/engine/src/project_router.rs`: `ProjectRouter` with `enter` (a caller reaching its own project) and `cross` (one project reaching into another, decided by the wall). `InProcessRouter` holds a `ProjectBackend` for each project: `InProcess(LocalProjectHandle)` with its storage directory, or `DedicatedProcess(IpcHandle)`, which it holds and refuses to route to.
  - Two projects whose storage directories are the same, or one inside the other, cannot both be served; nor can one name twice.
  - `RrdHttpServer::bind_projects` serves several engines on one loopback listener. A request names its project in the `x-rrd-project` header; a server of one project answers a request that names none.
  - Each project keeps its own maintenance worker, cold-history sweep and attunement follower.
- **Scope:** `rrd/engine/src/project_router.rs` and `project_router/tests.rs` (new); `rrd/engine/src/lib.rs` (exports); `engine/instance.rs` (`storage_directory`); `rrd/server/src/http/projects.rs` (new), `server.rs`, `router.rs`, `websocket/session.rs`, `mod.rs`; `rrd/server/src/lib.rs`; `rrd/server/tests/served_projects.rs` (new); the public contract, one-engine page, security reference, POAM-098, workspace map.
- **Failure oracle:** `cargo test -p rrd-server --test served_projects`: two engines in two directories behind one listener each answer `/v1/capabilities` with their own instance and never the other's.
- **Research decision:** none.
- **Trace and debug decision:** the deployment trace line gains the project's name. Nothing else added.
- **Stop conditions (none met):** a handler has to change to serve a second project; an existing server or client test has to change to pass.

## Decisions made here that the owner did not state

- **The project is named in a header**, `x-rrd-project`. The owner said every call is routed; how a request says which project was not said. A header leaves every catalogued path as it is.
- **A server of one project answers a request that names none**, so no existing client or test changes. With more than one project the header is required.
- **A refusal before a project is chosen is plain JSON with a status, not a response envelope**, and names no project or instance: no instance has answered and the caller has not shown it may know one.
- **The dedicated-process backend is held and refused**, with a typed refusal, where the owner said "stubbed".
- **The wall's profile lives in the router, in memory.** Storing it is step 4.
- **One JWT verification key serves every project of a listener.**

## What was read

`rrd/server/src/process.rs` whole; `http/server.rs` lines 55 to 475; `http/router.rs` lines 160 to 212 and its function list; `http/mod.rs` lines 1 to 71; `cli.rs`; `stop.rs` lines 60 to 108; `websocket/session.rs` lines 17 to 29; `rrd/engine/src/lib.rs` lines 1 to 60; `engine/instance.rs` lines 486 to 498; `architecture.toml` for the two crates; `rrflow/lsm/src/filesystem.rs`, the public function list of `AnchoredPath`.

Not read: the 116 uses of `state.service` in the handlers, which are unchanged because each handler still receives one project's state; the maintenance worker's body; the process tests.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib project_router` | 7 passed |
| `cargo test -p rrd-server --test served_projects` | 3 passed. First run: 2 passed and 1 failed inside the test's own helper (a temporary directory dropped before use, and a non-empty directory the engine rightly refuses to treat as new); the test was corrected, not the server |
| `cargo clippy -p rrd-engine -p rrd-server --all-targets -- -D warnings` | failed first on a large error value in the router's refusal and in the server's selector; both are boxed; clean |
| `cargo test -p rrd-server --lib --tests` and `cargo test -p rrd-client --lib --tests` | 75 passed, 0 failed, 1 ignored, across 18 test targets, the daemon process tests among them |
| `python scripts/ci/check_read_closure.py`, `check_architecture.py` after `workspace_map.py`, `check_code_shape.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

The first run of both suites with examples built ran no test: the linker refused `rrd-client`'s example `sdk_conformance_server` with `LNK1140: limit exceeded for program database`. The same example fails to link the same way on `main` at `c7676cbeb`, so it predates this package; it is recorded as [POAM-100](../../../poam/rrflow-1.0-alpha/poam-100.md). The suites were then run without examples.

## Not proven, and not built

- **The `rrd-server` executable still takes one `--project`.** Serving records, the stop request and the instance registry are each for one project; carrying them to several is the next package.
- **No operation crosses projects**, so no request reaches `cross`. It is proven by unit tests over the real wall, not by a call.
- **The header is not in the generated OpenAPI document or any SDK.**
- **The profile is lost at restart**, and no operation grants, blocks or revokes.
- **A process of its own** is a backend the router holds and does not reach.
- **Nothing was measured**: one project's latency while another writes, in one process, is still unknown.
- The typed scope replacing `instance:<id>` (POAM-098 step 2) is not started. Each engine still writes `instance:<id>` in its own directory.

## Roadmap and POA&M

POAM-098 gains a progress note and stays open.
