# An installed project goes on with a later executable

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-d/upgrade-path-20261220`

**Owner:** [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md) item 20; the [installed lifecycle](../../../reference/deployment/installed-lifecycle.md#upgrading-a-project-to-a-later-executable); the [owner direction of 2026-12-20](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built)

**Starting revision:** `main` at the merge of pull request 635.

## Change brief

- **Outcome:** what a project holds survives an update of the engine. Sessions, notes and claims recorded in a project are worth recording only if they do.
- **Current behavior:** an installation sealed the digest of its executable and install profile; a later build refused it ("project binding mismatch"). The record said to keep the installing executable "until its qualified upgrade path exists".
- **Target behavior:** one deliberate step, a plan and an apply by digest, binds a stopped project to the executable that runs it. No data moves.
- **Scope:** `rrd/engine/src/engine/installation/upgrade.rs` (new), `open.rs`, `records.rs`; the five places in `attunement/`, two in `endpoint_worker/`, `restore_publication/support.rs`, `tail_repair.rs` and their callers that compared a digest with the installation's own; `rrflow/cli/src/installed/upgrading.rs` (new) and the command.
- **Failure oracle:** a later executable accepted without an upgrade; data changed by one; a wrong digest applied; a running project upgraded.
- **Research decision:** none.
- **Trace and debugging decision:** the apply logs `project.upgrade` with the binding's revision.
- **Stop conditions:** rewriting the installation's plan, locator or credential. Not done: the locator's publication proof and the credential are sealed to the installation plan, so the binding is a record beside them.

## Traceability

| Was | Is |
|---|---|
| `open.rs`: the executable and profile compared with the locator before anything is read | compared with what the installation accepts, known once the store's binding is read through the read-only inspector. Nothing is written before the comparison |
| seven checks inside an open engine: `profile digest != installed.installation.profile_sha256` | `!= bound_profile_sha256(&installed)`, which reads the binding in the store |
| `require_distribution_binding(locator, executable)` and tail repair: compared with the locator | compared through `Accepted::without_store`, which reads the binding's copy beside the locator, because a repair cannot open the store |

## What it does

1. **One rule.** `Accepted` is what an installation accepts: what installed it, or its last binding.
2. **`rrflow upgrade plan`** makes every check an opening makes, with another executable allowed, and says what would change.
3. **`rrflow upgrade apply`** needs the plan's digest, refuses a running or changed project, commits the binding as a control transition, and writes its copy.
4. **A gate, not a migration.** The installed bootstrap must equal what this executable would build: the same storage formats, template and specialization.

## Evidence

| What | Result |
|---|---|
| `an_installed_project_goes_on_with_a_later_executable_only_by_an_upgrade` | refused before; a wrong digest refused; bound; reopened at the same runtime cursor; the left executable refused; the same plan again resumes; a second upgrade names the first |
| `a_running_project_is_not_upgraded` | refused with the project open; the installing executable still opens it |
| The clone of this repository installed and indexed by the build of pull request 635 (1,595 files, three host sessions, one prompt flight), then this build | refused; plan; a wrong digest refused; applied as binding 1; served, with the same files, sessions and flight |
| The same, the earlier build after the upgrade | **it still opened the project.** A build from before this change has no code that reads a binding |
| The suites | see the pull request |

## Not done

- A migration: a build whose storage or bootstrap differs is refused.
- A build from before this change cannot be made to refuse an upgraded project.
- Connectome does not offer the upgrade; a project installed by an earlier engine is still refused there.
- The repair and restore paths read the binding's copy; neither was run after an upgrade.
- Linux and macOS were not run locally.
