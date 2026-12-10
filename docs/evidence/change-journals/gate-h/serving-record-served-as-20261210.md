# A serving record says the name its project is served under

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/serving-record-served-as-20261210`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 3; [Gate H](../../../roadmap/rrflow-1.0/gate-h.md)

**Starting revision:** `main` at `e2042ca1c`.

## Change brief

- **Outcome and roadmap item:** one running engine serves several projects; POAM-098 step 3. It closes one item the [earlier package of the day](serve-many-projects-20261210.md) left not built.
- **Current behavior:** a project served by a process of several had a serving record that named the address and the process but not the name the project was served under. `rrflow ready --project PATH` then sent a request that named no project and was refused; a person had to pass `--served-as`. `rrflow instances` could not show the name.
- **Target behavior:** the record carries `served_as`. `rrflow ready` uses it when no name is given and the record is the process being proved. `rrflow instances` shows it.
- **Scope:** `rrd/engine/src/engine/serving.rs` (`ServingRecord.served_as`, `ServingPublisher::publish_as`), `instance_registry.rs` (`InstanceStatus.served_as`); `rrd/server/src/process.rs`; `rrflow/cli/src/installed.rs`, `installed/serving.rs`; tests in `rrd/engine/src/engine/tests/serving.rs` and `rrflow/cli/tests/installed_lifecycle/instances.rs`; two records.
- **Failure oracle:** in the two-project lifecycle test, `rrflow ready --project PATH` with no name proves each project, with and without `--address`; each record and each listing entry holds its name; a raw request that names no project is still refused with `project_required` and names no instance.
- **Stop conditions:** the record needed a new format version. Not met: the member is optional and left out when a process gives its project no name, so a record written before this reads as before and the format stays 1.

## What changed in behavior

- `ServingPublisher::publish` is unchanged; `publish_as` takes the name. A record whose `served_as` is not `namespace::project` under the address rule is refused as a serving record.
- `rrflow ready --project PATH --address ADDRESS` uses the recorded name only when the record names that same address. A name given with `--served-as` always wins.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrflow-cli --test installed_lifecycle` | 18 passed, with the two-project test extended |
| `cargo test --locked -p rrd-engine --lib -- tests::serving tests::instance_registry` | 27 passed, with `a_record_names_its_project_as_served_and_refuses_a_name_that_is_not_one` |
| `cargo clippy --locked --all-targets -p rrd-engine -p rrd-server -p rrflow-cli -- -D warnings`; `cargo fmt --check` | clean |
| `python scripts/ci/check_code_shape.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

Not run here: the rest of `rrd-engine`'s suite, `rrd-server`'s process tests and the SDK lanes; candidate CI runs them.

## Not built

- Adding or removing a project while the process runs.
- The other-language SDKs naming a project.
- Operations that list projects or namespaces, or grant and block between them.

## Roadmap and POA&M

POAM-098 stays open; its progress entry is extended.
