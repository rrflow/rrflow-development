# Access can be read: one public operation

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/access-read-20261211`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract; package A1 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#51-accounts-and-access-22-rows); the [owner direction of 2026-12-07](../../../roadmap/access-and-query-owner-direction-20261207.md)

**Starting revision:** `main` at `bfb8e4eff` on 2026-12-11.

## Change brief

- **Outcome and roadmap item:** the public contract carries what the engine does (Gate A). Owner, 2026-12-11: "execute", after the conversion plan; package A1.
- **Current behavior:** the security authority holds principals, roles, grants, data policies, identity bindings and token issuers (`rrflow/security/src/model.rs`). `RrdEngine` had no method that returned them, and the endpoint catalogue had no operation, so no client could show who may sign in or what they may do. Connectome's ledger records 22 capabilities as blocked on this subject; four of them need only a read.
- **Target behavior:** one operation, `access-read`, served over HTTP, callable from the Rust client and listed by every SDK. It returns no credential digest and no signing-key digest.
- **Scope:** `rrd/contract/src/access.rs` (new), `catalogue/access.rs` (new), `catalogue.rs`, `audit.rs` (a new action, `SecurityRead`), `operation_reference.rs`, `openapi.rs`, `protocol.rs`, `lib.rs`; `rrd/engine/src/engine/security/access.rs` (new), `security.rs`, `invocation.rs`; `rrd/server/src/http/handlers/access.rs` (new), `handlers/mod.rs`, `router.rs`; `rrd/client/src/catalogue_call.rs`, `rrd/client/tests/access.rs` (new); three contract tests that pin the catalogue; `fixtures/rrd-sdk-conformance-v1.json`; the storage qualification fixtures; the generated SDK and signal projections; the seven records that cite the OpenAPI digest; the security reference, the capability coverage record, the workspace map and POAM-103.
- **Failure oracle:** over real HTTP against an installed engram whose authority holds two roles (one inheriting the other, one with a row and field policy), a user, an issuer and a binding: a principal with `SecurityRead` reads all of them back equal to what was written; the response contains no digest of any credential or signing key; a principal without `SecurityRead` is refused with `permission_denied`.
- **Research decision:** none.
- **Trace and debugging decision:** none added; the read is audited like every other operation.
- **Stop conditions:** reading the authority needed a change to how it is stored or checked. Not met.

## Decisions taken in the change brief

The plan proposed `access.rs` with five part files in the contract and four in the engine. This package needs about 200 lines of types and one engine method, so each is one file: `rrd/contract/src/access.rs` and `rrd/engine/src/engine/security/access.rs`. The parts are split when A2 adds the change operations. `rrflow/security` is not changed.

The read has its own action, `SecurityRead`, the sixtieth, so that a principal can be allowed to see access without being allowed to change it. `SecurityAdmin` stays the action for a change.

The operation joins the existing reference family "Identity and control"; no family is added.

## The operation

| Operation | Route | Permission | Retry |
|---|---|---|---|
| `access-read` | `POST /v1/access/read` | `SecurityRead` | read |

An instance whose security was never initialized answers `enforced: false`, revision 0 and empty lists. Lists are in ascending order of identifier.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrd-client --test access` | `access_is_read_over_http_without_any_credential_digest` passed |
| `cargo test --locked -p rrd-contract --test public_contract` | first run: 3 failed, each a pin of the old catalogue (first operation, 59 actions, 92 endpoints); after the pins were moved to `access-read`, 60 and 93, and a row added for the new operation: 46 passed |
| `cargo test --locked -p rrd-contract -p rrd-server --lib --tests` | passed, apart from the three above before their correction |
| `cargo test --locked -p rrd-client --lib --test generated_catalogue --test functions` | passed |
| `cargo test --locked -p rrd-engine --test workspace_architecture` | 36 passed, once the new files were tracked |
| `cargo test --locked -p rrd-engine --lib security`; `cargo test --locked -p rrflow-security` | 17 passed; 13 and 7 passed |
| `cargo run -p rrflow-lab-qualification-storage --example refresh_storage_contract`, then `cargo test --locked -p rrflow-lab-qualification-storage` | fixtures carry the new catalogue digest; 43 and 11 passed |
| `python scripts/ci/check_generated_surfaces.py --check` | 93 HTTP operations; OpenAPI `8ec40556…`; 7 signal projections verified |
| each SDK's generator | operation lists regenerated |
| `cargo clippy --locked --all-targets -p rrd-contract -p rrd-engine -p rrd-server -p rrd-client -- -D warnings`; `cargo fmt --check` | clean |
| `python scripts/ci/check_code_shape.py`, `check_selected_tests.py`, `check_architecture.py`, `check_capability_coverage.py`, `check_documentation.py` | passed |

Not run here: the SDK conformance lanes in the five languages, the whole `rrd-engine` suite and the whole workspace; candidate CI runs them.

## Surfaced on the way

- `check_code_shape.py` refused `rrd/contract/src/lib.rs` growing from 321 to 323 lines. The two lines for the new module are paid for by writing `pub use endpoint_generation::*;` where three lines listed the same three items, which are every public item of that module. The exported surface is unchanged.
- The build stopped once with "not enough space on the disk": the checkout's `target/debug/incremental` held 12,673 compile-cache folders. The 10,365 last written before 2026-12-01 were removed, which freed 540 GB. No source or evidence file was touched.

## Not built

- Changing access through the public contract, accounts with a password, tokens from another issuer with an asymmetric key, the calling session's own permissions, and record users: packages A2 to A7, recorded as [POAM-103](../../../poam/rrflow-1.0-alpha/poam-103.md).
- The Access screen in Connectome, which follows the engine pin.
- A typed method on the Rust client and the other SDKs; the Rust client reaches the operation through `call_operation`.

## Roadmap and POA&M

POAM-103 added, open. No gate status changes. The capability coverage record moves "Users, sign-in and access methods" from missing to partial.
