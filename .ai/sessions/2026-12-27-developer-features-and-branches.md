# 2026-12-27: developer features held by the engine, and a project's Git branches

## Asked

- "we need the dev UI/staff/feature flags for our UI so we can have measurements, and truly get this moving where I can start to truly have this load rrflow-development and have it see its branches and have it tailored for development. ..."
- "this is what i am talking about so much time and zero progress with all this bullshit CI and testing"

Both are whole in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), with what the code held.

## Read first

Two read-only passes, by delegated agents, whose reports name file and line: Connectome at `54f9d78a` (routes, menu, its local flags, every measuring view, how a project is added, settings, the folder rules) and the engine at `4034ed63b` (capabilities, settings, roles, measurements, Git reading, worker stores, functions, the decisions). Read by me: the two plans of 2026-12-20, `installation/apply.rs` (grants), `inventory/git_inputs.rs`, `host_session.rs`, `rrflow/lsm/src/filesystem.rs` (method list only).

## Change brief

| | |
|---|---|
| Outcome | the owner's staff, flag and branch request; the engine half of it |
| Before | no flag in the engine; no read of any branch |
| After | three operations; a feature is one engine record, enforced by permission, with two counts |
| Failure oracle | a feature that is off can be used; a change is lost on restart; a read leaves the project folder |
| Stop conditions | a new dependency (none added); a Git program run by the engine (none) |

## What changed

| Where | What |
|---|---|
| `rrd/contract/src/feature.rs` | the feature catalogue (one feature: `project-branches`, experimental, off), the wire types, limits |
| `rrd/contract` catalogue, OpenAPI arms, operation reference, two `SecurityAction`s | `developer-feature-list`, `developer-feature-set`, `project-branches-read`; 64 actions, 105 HTTP operations |
| `rrd/engine/src/engine/developer_feature.rs` | list, set with a revision guard, `require_developer_feature`, counts per feature; error `DeveloperFeatureOff` |
| `rrd/engine/src/engine/project_branches.rs` | the reader, on the contained path type, with its tests |
| `rrd/server`, `rrd/client` | handlers, routes, client methods |
| generated | OpenAPI, five SDK endpoint files, conformance and storage fixtures, workspace map |

Mine, not the owner's words: the names of the operations and actions; that a feature not yet general is off; that the two counts live in the process and not in the store; that a linked worktree is refused and not followed.

## Proof run

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib e::tests::developer_feature` | 2 passed: off at baseline, refused and counted; turned on, seen by the next call, guarded by revision, counted, durable across a restart while the counts reset |
| `cargo test -p rrd-engine --lib project_branches::tests` | 5 passed: no repository; loose over packed refs, what each follows, remote branches, worktrees; detached and unborn; a pointer out of the project refused; and this repository itself |
| the last of those, on this checkout | current branch `repo/developer-features-and-branches-20261227` and its commit, 4 local and 13 remote branches, each local branch with the remote branch it follows |
| `refresh_contract.py`; documentation, architecture, code-shape, workflow, selected-tests, generated-surfaces, read-closure | pass |
| `cargo test -p rrd-contract -p rrd-client -p rrd-server --lib --tests` | 300 passed, 0 failed |
| `cargo clippy` on the four changed crates, all targets, warnings as errors | clean |
| `cargo test -p rrd-engine --lib` (the whole suite) | not run for this package |

## Surfaced

- **The candidate failed its gate once (alarm 692).** `this_repository_has_a_checkout_and_names_its_commit` reached the repository with a `../..` path. The contained path type refuses a path that is not made of ordinary parts; on Linux that is an error, and on Windows, where the test had been run, the path was accepted. The fault was the test's. It now names the folder with `parent()` twice. Every other test of the engine's unit suite passed in that run (571 passed, 11 ignored). Lesson kept: a path handed to the contained type is built without `..`.

## Not done, and not claimed

- No screen shows any of this yet. The Connectome side is the next package.
- Not called over HTTP against a served, installed project; the proof is engine tests and the reader run on this repository's `.git`.
- No role named staff is created by installation; the operator holds the two actions directly.
- The owner's installed projects were made before these actions existed and will be refused until the operator grants them.
- No metric beyond the two counts. The measurement plan's packages are still unbuilt.
- No plugin mechanism, for the app or for an AI.
- A linked worktree's own project folder cannot be read (its `.git` is a file), which is how many of this repository's side checkouts are made.
