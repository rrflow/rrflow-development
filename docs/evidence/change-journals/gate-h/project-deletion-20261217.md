# A project's data can be deleted

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/project-deletion-20261217`

**Owner:** [POAM-098](../../../poam/rrflow-1.0-alpha/poam-098.md), step 4; [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); package P1 of the [conversion plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md), which the owner ordered carried out on 2026-12-11

**Starting revision:** `main` at `92212b71d`.

## Change brief

- **Outcome and roadmap item:** a person ends a project they no longer want; POAM-098 step 4, dropping a project's data.
- **Current behavior:** nothing deleted a project. Its data stayed in its folder, its registry entry stayed for ever, and the only way was to delete `.rrflow` by hand, notes and backups with it. The installation plan named a removal rule for every path and nothing carried one out.
- **Target behavior:** `rrflow delete plan` says exactly what goes and what stays and changes nothing; `rrflow delete apply` does exactly that, given the plan's digest and the project's whole name, for a project nobody has open.
- **Scope:** `rrflow/lsm/src/filesystem.rs`, `manifest/open.rs`; `rrd/engine/src/engine/installation/deletion.rs` and its folder (new), `installation.rs`, `project_map.rs`, `serving.rs`, `serving/attachment.rs`, `instance_registry.rs`, `instance_registry/namespaces.rs`; `rrd/server/src/stop.rs`; `rrflow/cli/src/command.rs`, `installed.rs`, `installed/serving.rs`, `installed/deleting.rs` (new); their tests and `scripts/ci/selected_tests.py`; three records.
- **Failure oracle:** the tests below: a person's file that goes, a running project that is deleted, a plan that is accepted after the project was used, or an interrupted deletion that opens or cannot be finished.
- **Research decision:** none. The removal rules are the installation plan's own.
- **Trace and debugging decision:** `project.delete` on `rrflow::installed` with the plan, the instance, the files, the bytes, whether it was resumed and the milliseconds.
- **Stop conditions:** deleting needed a neighbour to stop. It did at first; see the second failure.

## How it works

The [contract](../../../reference/deployment/installed-lifecycle.md#deleting-a-project) says what holds for target, retention, backups, holds, authorization, change and recovery, which the record asked for before any command might delete data.

1. The plan counts every file RRFlow wrote, from the locator, and binds their paths, lengths, times and identities in one digest.
2. Applying takes the installation lease, makes the plan again and refuses any difference.
3. The plan is kept in the project, then the locator is taken aside. If a process had opened the database in between, both are undone.
4. The data, the keys and RRFlow's own files go; then the locator, the kept plan, and the folders as far as they are empty.
5. The project leaves its namespace and the instance registry.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib project_deletion` | 7 passed: nothing but the person's files left and a new project installed in the same folder; notes, unknown files and an unproven instructions file kept; backups kept unless asked for; refusals for a wrong digest, a wrong name, a forged path, a running and a changed project; a damaged database; an interruption after every named path |
| `cargo test -p rrflow-cli --test installed_lifecycle a_stopped_project_is_deleted` | passed: two projects in one real `rrflow serve`; one refused while it runs, stopped, refused under half its name, deleted; its neighbour answers from the same process; the namespace list and the registry no longer name it |
| `cargo test -p rrflow-lsm -p rrflow-kv`; `cargo test -p rrd-engine --lib` | every target passed; 555 passed, 12 ignored |
| `cargo test -p rrd-server -p rrflow-cli --lib --tests --bins` | every target passed |
| `cargo clippy` over the five crates, all targets, `-D warnings`; `cargo fmt --all --check` | clean |

## Failures met

- On Windows a running engine's lock file refuses even to be opened, so the plan failed with a system error where it should have said that the project is running. Only the test with a real process showed it.
- After a project was stopped alone, the process went on holding its folders open: the server kept the stopped project's record in its list and `rrflow serve` kept a second copy until it ended. The data was deleted and the empty folders could not be. Both let go now. This was a defect of the 2026-12-15 change.

## Not proven, and not built

- Restoring a deleted project from a backup that was kept. The first version of the contract said it could be done. Reading `backup.rs` and `restore_publication/` showed that nothing does it, and the contract now says so.
- A link inside the engine's own folders stops the deletion; that is tested on Unix only.
- A power loss was not simulated: the interruption test makes each state an interruption can leave and finishes from it.
- The bytes are unlinked, not overwritten. A disk tool may still find them.
- `rrd-client`'s examples do not link on this Windows machine with debug information ([POAM-100](../../../poam/rrflow-1.0-alpha/poam-100.md)), so its suite was left to CI.
- `rrflow uninstall`, which keeps the data, is still D-11's.
- Scratch projects, package P2.
