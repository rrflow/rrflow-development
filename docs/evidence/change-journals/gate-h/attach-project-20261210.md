# A serving process takes one more project, once the operator approves it

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/attach-project-20261210`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 3; [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the [owner direction of 2026-12-10](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `2c6c51417`.

## Change brief

- **Outcome and roadmap item:** one running engine serves several projects; POAM-098 step 3. Owner, 2026-12-10: the local operator authorizes through a file in the project's own folder; "the ai can trigger the same attachment process but it requires the human operator to approve it"; "we want to be able to test and optimize this process".
- **Current behavior:** a serving process served the projects it was started with. Serving another meant stopping it, which ends every open session. Connectome starts one process for each project for that reason.
- **Target behavior:** a process that serves its projects under names takes one more while it runs, after a proposal and a separate approval that names the proposal's digest.
- **Scope:** `rrd/engine/src/engine/serving/attachment.rs` (new), `serving.rs`, `engine/mod.rs`, `lib.rs`; `rrd/server/src/http/projects.rs`, `http/server.rs`, `http/mod.rs`, `stop.rs`, `process.rs`, `lib.rs`; `rrflow/cli/src/command.rs`, `installed.rs`, `installed/attaching.rs` (new), `installed/serving.rs`; `rrflow/cli/tests/installed_lifecycle/instances.rs`; `scripts/ci/selected_tests.py`; four records.
- **Failure oracle:** against a real `rrflow serve`: a proposal attaches nothing; an approval of another digest is refused; the right approval attaches the project, which then answers a real client as itself beside the first; a name already served is refused with its reason; an unnamed process takes no attachment; one stop withdraws every record.
- **Research decision:** none.
- **Trace and debugging decision:** `serve.attached` and `serve.attach_refused` on `rrd_server::attach`, with each part's milliseconds; `attach.approve` on `rrflow::installed`.
- **Stop conditions:** attaching needed the listener or another project's sessions to restart. Not met: the project list is read under a lock every request already took by reference, and the new project's upkeep starts beside the others.

## How it works

| Step | Who | File | Effect |
|---|---|---|---|
| Propose | anyone | `NEW/.rrflow/attach-proposal.json` | none; replaces an earlier proposal |
| Approve | the operator | `NEW/.rrflow/attach-request.json`, then `SERVED/.rrflow/attach-pointer.json` | the serving process is asked |
| Attach | the serving process | `NEW/.rrflow/serving.json` | the project is served; the three files above are removed |
| Refuse | the serving process | `NEW/.rrflow/attach-refusal.json` | the approver reports the reason; the proposal stays |

The serving process checks, in order: the approval is addressed to it and names the proposal waiting; the proposal names a project it serves; the project opens with its distribution executable; the server serves its projects under names; the name and the storage directory are free; the engine suits the server. It then publishes the record and makes the project reachable. The record is dropped again if the project cannot be made reachable.

## What changed in behavior

- `serve_published_projects` takes an optional `AttachPolicy`. `rrflow serve` and `rrd-server` both give one; `serve_published` gives none.
- `RrdHttpServer` keeps its project list behind a read-write lock and has `attacher()`, whose `prepare` does everything that can fail and whose `commit` makes the project reachable and starts its upkeep.
- `PublishedProjectsEnd.closed` also holds a close for each project attached while serving.
- A process started with one named project accepted a request that named none. It still does until a second project is attached; after that every request must name its project.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrflow-cli --test installed_lifecycle` | 20 passed, with `a_proposed_project_is_attached_to_a_running_process_only_once_approved` and `a_process_that_serves_one_unnamed_project_takes_no_attachment` |
| the same test, `--nocapture` | `attach waited_ms=413 poll_interval_ms=200`, debug build, the owner's machine, one run |
| `cargo test --locked -p rrflow-cli --tests` | every target passed |
| `cargo test --locked -p rrd-server --lib --tests`; `cargo test --locked -p rrd-engine --lib -- tests::serving tests::instance_registry` | passed |
| `cargo clippy --locked --all-targets -p rrd-engine -p rrd-server -p rrflow-cli -- -D warnings`; `cargo fmt --check` | clean |
| `python scripts/ci/check_code_shape.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

Not run here: the whole `rrd-engine` suite, the SDK lanes and the crash-test feature; candidate CI runs them.

## Not proven, and not built

- The attachment files have no test of their own in `rrd-engine`; the lifecycle test exercises them through the commands. A proposal replaced while an approval is in flight, and two approvals at once for one served project, are not tested.
- A process killed between publishing the record and making the project reachable leaves a record for a project it does not serve, as any killed serving process leaves a record.
- One measurement is not a baseline: no lab workload measures attachment, on a release build or under load.
- Removing a project while the process runs is not built.
- No engine operation lets an AI propose, and Connectome offers neither step.
- An attached project's instance registry entry is not written by the serving process.

## Roadmap and POA&M

POAM-098 stays open; its progress entry is extended.
