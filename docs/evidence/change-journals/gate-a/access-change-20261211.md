# Access can be changed: roles and what a principal holds, by preview and apply

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/access-change-20261211`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract; package A2 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#51-accounts-and-access-22-rows); the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-11-the-conversion-first-and-the-gate-is-in-the-way)

**Starting revision:** `main` at `68151188a` on 2026-12-11.

## Change brief

- **Outcome and roadmap item:** Gate A. Owner, 2026-12-11: "focus on surreal code … get to work". Package A2, first part.
- **Current behavior:** access can be read (`access-read`). It can be changed only by `RrdEngine::replace_security_authority`, which no operation reaches, so no client can give a principal a role or stop one from signing in.
- **Target behavior:** `access-preview` and `access-apply`: one request of up to 64 changes made from a named revision. A change is a role put or removed, the roles a principal holds, or whether a principal may sign in. Preview stores nothing; apply stores all of the changes or none.
- **Scope:** `rrflow/security/src/change.rs` (new: `AuthorityChange`, `SecurityState::changed`), `lib.rs`; `rrd/contract/src/access.rs` (`AccessChange`, `ChangeAccess`, `AccessChangeResult`), `catalogue/access.rs`, `openapi.rs`, `operation_reference.rs`, `protocol.rs`; `rrd/engine/src/engine/security/access.rs` (`preview_access_change`, `apply_access_change`), `invocation.rs`; `rrd/server/src/http/handlers/access.rs`, `router.rs`; `rrd/client/src/catalogue_call.rs`, `rrd/client/tests/access_change.rs` (new); the catalogue pins, fixtures and generated projections; the security reference, POAM-103, the capability coverage record, the workspace map, the owner direction record.
- **Failure oracle:** over real HTTP against an installed engram: an analyst who may not read access is given, by an administrator's preview and then apply, a role that allows it; the preview stores nothing; after the apply the analyst's own open session reads access and still may not change it; a stale revision is refused with `conflict`; disabling oneself, removing a held role, an unknown principal, an unknown role, and a request whose second change fails are each refused with `invalid_argument` and leave the stored access equal; a principal with read only is refused both operations; disabling the analyst ends what its session may do.
- **Research decision:** none.
- **Trace and debugging decision:** none added; the repository writes its administrative audit record with the change, as it did for a replacement.
- **Stop conditions:** a change needed a credential to be read or written. Not met: no change in this package touches one.

## Decisions taken in the change brief

- The plan's A2 also adds, removes and re-keys a principal and changes issuers and bindings. Those create or carry secrets, and how a new key is delivered once is not designed. This package is the part with no secret in it; the rest stays open in POAM-103.
- The rule that keeps an authority administrable is one check: after the changes, the caller must still be authorized for `SecurityAdmin`. That refuses locking oneself out, and so there is always at least one administrator.
- A stale revision answers the engine's existing conflict error, whose label reads "configuration conflict". The message names access and both revisions. A label of its own was not added.
- The engine has two methods, not one with a flag, because one more argument would have raised the crate's count of functions allowed more than seven arguments, which may only fall.

## The operations

| Operation | Route | Permission | Retry |
|---|---|---|---|
| `access-preview` | `POST /v1/access/preview` | `SecurityAdmin` | read |
| `access-apply` | `POST /v1/access/apply` | `SecurityAdmin` | keyed mutation, compare-and-swap on the revision |

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrd-client --test access_change` | `a_role_is_given_over_http_and_changes_what_its_holder_may_do` passed |
| `cargo test --locked -p rrd-client --test access` | passed |
| `cargo test --locked -p rrd-contract --test public_contract` | first run: 1 failed, the pin of the first operation; after it moved to `access-apply` and rows were added for both operations: 46 passed |
| `cargo test --locked -p rrd-engine --lib security`; `--test workspace_architecture`; `-p rrflow-security` | 17 passed; 36 passed; passed |
| `cargo test --locked -p rrflow-lab-qualification-storage`, after refreshing its fixtures | 43 and 11 passed |
| `python scripts/ci/check_generated_surfaces.py` | 95 HTTP operations; OpenAPI `124cf97f…` |
| `cargo clippy --locked --all-targets` on the five crates with `-D warnings`; `cargo fmt --check` | clean |
| `check_code_shape.py`, `check_selected_tests.py`, `check_architecture.py`, `check_capability_coverage.py`, `check_documentation.py` | passed |

Not run here: the SDK conformance lanes, the whole `rrd-engine` suite and the whole workspace; candidate CI runs them.

## Not proven

- Repeating an applied request with the same idempotency key was not tested. The second attempt names a revision that is no longer current, so it is expected to answer `conflict`, not the stored result.
- `SecurityState::changed` has no unit test of its own; it is exercised only through the HTTP test.

## Not built

Adding or removing a principal, rotating a credential, changing an issuer or a binding, built owner, editor and viewer roles, a description and a session lifetime on a principal, and the Connectome screens that use these two operations.

## Roadmap and POA&M

POAM-103 stays open, narrowed. No gate status changes.
