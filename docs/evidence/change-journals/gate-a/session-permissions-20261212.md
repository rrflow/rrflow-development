# A session can read what it may do

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/session-permissions-20261212`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract; package A5 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#51-accounts-and-access-22-rows)

**Starting revision:** `main` at `a426dda26` on 2026-12-12.

## Change brief

- **Outcome and roadmap item:** Gate A. Owner, 2026-12-12: continue the conversion to native RRFlow. Package A5.
- **Current behavior:** a client learns that its principal may not do something only by trying and being refused. Reading everyone's access needs `SecurityRead`, which most principals do not hold.
- **Target behavior:** `session-permissions-read` returns the calling principal's own grants and its roles', with what each is narrowed to, at the current policy revision.
- **Scope:** `rrflow/security/src/permission.rs` (new: `SecurityState::effective_grants`), `lib.rs`; `rrd/contract/src/access.rs` (`ReadSessionPermissions`, `SessionPermissions`), `catalogue/access.rs`, `openapi.rs`, `operation_reference.rs`; `rrd/engine/src/engine/security/access.rs` (`read_session_permissions`), `invocation.rs`; `rrd/server/src/http/handlers/access.rs`, `router.rs`; `rrd/client/src/catalogue_call.rs`, `rrd/client/tests/session_permissions.rs` (new); the derived files `scripts/dev/refresh_contract.py` rewrites; the security reference and POAM-103.
- **Failure oracle:** over real HTTP against an installed engram: a member holding a role that inherits another reads its own grant first, then the role's with its row restriction, then the inherited role's; an administrator reads their own grants and not the member's; after the administrator takes the member's roles away, the member's same open session reads one grant at the next revision.
- **Research decision:** none.
- **Trace and debugging decision:** none added.
- **Stop conditions:** answering needed another principal's grants to be shown. Not met.

## Decisions taken in the change brief

- **Who may ask.** The read is authorized under `SessionCreate`, the action every principal that can hold a session has. A separate action would have to be granted to everyone to be useful.
- **What it does not say.** It lists grants. It does not evaluate one action on one resource; a client matches the list against what it is about to do, as the engine will.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrd-client --test session_permissions` | `a_session_reads_what_it_may_do_and_sees_a_role_change` passed |
| `python scripts/dev/refresh_contract.py` | 96 HTTP operations; OpenAPI `6126f1ea…` |
| `cargo test --locked -p rrd-contract -p rrd-server --lib --tests`; `-p rrd-client --lib --tests`; `-p rrflow-security` | passed |
| `cargo test --locked -p rrd-engine --lib security`; `--test workspace_architecture` | 17 passed; 36 passed |
| `cargo clippy --locked --all-targets` on the five crates with `-D warnings`; `cargo fmt --check` | clean |
| `check_code_shape.py`, `check_architecture.py`, `check_generated_surfaces.py`, `check_documentation.py` | passed |

Not run here: the SDK conformance lanes, the whole `rrd-engine` suite and the whole workspace; candidate CI runs them.

## Not built

The Connectome use of it: offering only the actions the signed-in principal may take.

## Roadmap and POA&M

POAM-103 stays open, narrowed. No gate status changes.
