# A namespace is a record the engine keeps

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/namespace-record-20261216`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 4; [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the [owner direction of 2026-12-16](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `6cd85101c`.

## Change brief

- **Outcome and roadmap item:** the owner's projects are managed in namespaces; POAM-098 step 4, the create, list and drop part.
- **Current behavior:** a namespace was only the text before `::` in a served name. None could be empty, listed or dropped, and a mistyped one silently made another group.
- **Target behavior:** a namespace exists because the operator created it; projects are kept in it, served in it and moved out of it before it is dropped.
- **Scope:** `rrd/engine/src/engine/instance_registry.rs` and its new `instance_registry/namespaces.rs`, `engine/mod.rs`, `lib.rs`; `rrflow/cli/src/command.rs`, `installed.rs`, `installed/attaching.rs`, `installed/serving.rs`, `installed/namespaces.rs` (new); the instance process tests and `scripts/ci/selected_tests.py`; three records.
- **Failure oracle:** against the real executable: an unknown namespace is refused by `place`, `serve` and `attach approve`; a served project is not moved; a namespace holding a project is not dropped; a project whose folder is gone is released; a damaged record is an error and is not written over.
- **Research decision:** none. Authority is the operator's filesystem, as the owner settled on 2026-12-10.
- **Trace and debugging decision:** none added; each command reports its result.
- **Stop conditions:** a project file had to change to move a project. Not met.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrflow-cli` | every target passed, with `a_namespace_is_created_listed_served_and_dropped_only_when_empty` |
| `cargo test -p rrd-engine --lib` | passed |
| `cargo clippy -p rrd-engine -p rrd-server -p rrflow-cli --all-targets -- -D warnings`; `cargo fmt --all --check` | clean |
| Connectome's `named_projects_share_one_engine_across_namespaces_and_stop_alone`, against this build | passed |
| Connectome's desktop preview, against a release build | three new projects in two namespaces in one engine; an empty namespace created and deleted |

## Failures met

- The approval's refusal of a taken name came back as a bare command error instead of the `refused` report a client reads. It is a report again.
- `a_process_that_serves_one_unnamed_project_takes_no_attachment` failed until its namespace existed: the namespace is checked before the serving process is asked.

## Not proven, and not built

- An approval the serving process then refuses leaves the project placed under the proposed name, though it is not served.
- The serving process's own refusal of a name it already serves is now reached only when the operator's record and the process disagree; no process test covers that path.
- The internal `rrd-server` executable serves names without reading the record.
- Grants to a namespace, and the other open parts of POAM-098.
