# The engine's session module split by subject

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/engine-session-by-subject-20261204`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-answers-to-the-three-open-questions-2026-12-04) ("splitting session.rs and transaction.rs by subject"); the [framework](../../../architecture/code-structure-and-conventions.md), section 1.3

**Starting revision:** `main` at `b1e610d05`.

## Change brief

- **Outcome:** the owner asked for `session.rs` to be split by subject before the typed project scope is wired through it. A session will name the project it works in; that change lands in a file that holds one duty.
- **Current behavior:** `rrd/engine/src/engine/session.rs`, 699 lines, holds a session's life (lines 4 to 397), authorization of its caller (399 to 526), and its stored state with six free functions (528 to 699).
- **Target behavior:** the same code in three files named for their subjects. No behavior changes.
- **Scope:** `engine/session.rs`, `session/authorization.rs`, `session/state.rs` (new); `engine/mod.rs` (one import); six callers of `session_key`.
- **Failure oracle:** the crate and its tests compile, and the session tests pass unchanged.
- **Research, trace and debug decisions:** none; code is moved, not changed.
- **Stop condition (not met):** a line of logic has to change for the move.

## Traceability

| Was in `engine/session.rs` | Now | Characterized by |
|---|---|---|
| `create_session`, `create_authenticated_session`, `create_jwt_authenticated_session`, `create_verified_identity_session`, `create_session_bound`, `invocation_session_principal`, `renew_session`, `close_session` | `engine/session.rs` (402 lines) | the engine's session tests, unchanged |
| `authorize`, `authorize_resource`, `authorize_resource_without_data_policy`, `authorize_resource_with_policy_support` | `engine/session/authorization.rs` (136 lines) | the same tests and every operation test that authorizes |
| `load_authenticated`, `require_active_or_expire`, `replay_created_session`, `session_lease`, `session_token`, `keyed_id`, and the free functions `touch_session`, `decode_session`, `lease_from_state`, `termination`, `lower_hex`, `session_key` | `engine/session/state.rs` (178 lines) | the same tests |

The engine's module file imported the free functions with `use session::*;` and now names their owner, `use session::state::*;`. Six files that wrote `session::session_key` now write `session::state::session_key`. No re-export keeps the old path.

## What was read

The outline of every function with its line range; the lines at the three seams; every use of the six free functions across `rrd/engine/src`; the session lines of `engine/mod.rs`. The function bodies were moved whole and not read line by line.

## Evidence

| Command | Result |
|---|---|
| `cargo check -p rrd-engine --tests` | passed |
| `cargo clippy -p rrd-engine --all-targets -- -D warnings` | clean |
| `cargo test -p rrd-engine --lib session` | 14 passed |
| `cargo test -p rrd-engine --test workspace_architecture` | 36 passed |
| `cargo test -p rrd-engine --test direct_read_source_closure` | passed |
| `check_code_shape.py`, `check_architecture.py`, `check_selected_tests.py`, `check_documentation.py` | passed |

## Not done

- The whole `rrd-engine` suite was not run locally; the candidate gate runs it.
- `transaction.rs` (800 lines) is not split here. Its `commit_transaction` is one function of about 324 lines, so splitting it by subject means cutting inside a function, which changes code and is its own package.
- No project scope is wired into a session yet.

## Roadmap and POA&M

No status change.
