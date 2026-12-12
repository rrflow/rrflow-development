# A principal signs in with its name and a password

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/password-sign-in-20261212`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract; package A3 of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#51-accounts-and-access-22-rows); the [owner direction of 2026-12-07](../../../roadmap/access-and-query-owner-direction-20261207.md) and of [2026-12-12](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-direction-of-2026-12-12-a-package-is-the-whole-subject-planned-first-with-no-regression)

**Starting revision:** `main` at `da6986223` on 2026-12-12.

## Change brief

- **Outcome and roadmap item:** Gate A. The owner, 2026-12-07: RRFlow has logins, passwords and accounts like any other engine or platform. Package A3.
- **Current behavior:** a session is opened with a key the engine issued, or a token it signed. Nobody can sign in with a name and a password.
- **Target behavior:** a principal can be given a password and signs in with its name and that password; guessing is throttled; changing or clearing the password ends its open sessions.
- **Stop conditions:** a password, or anything it can be guessed from cheaply, would be stored, logged or digested. Checked for each place below; not met.

## The plan, made before any change

Every place a credential is checked or carried, read on 2026-12-12:

| Place | Before | Change |
|---|---|---|
| `rrflow/security/src/repository.rs`, `authenticate_principal` | a key's SHA-256 compared | unchanged; `authenticate_password` beside it |
| `rrflow/security/src/model.rs`, the authority | principals with a key digest | unchanged: verifiers go in a record of their own (`password.rs`), so the 40 places that build an authority, and everything that exports one, are untouched |
| `rrflow/security/src/change.rs` | roles, principals, keys | `EndSessions`: advancing the credential revision ends a principal's sessions |
| `rrd/contract/src/access.rs` | snapshot and changes | `access/password.rs`: `PasswordVerifier` and its derivation; `set_password`, `clear_password`; `has_password` on a principal |
| `rrd/engine/src/engine/invocation.rs`, where every request's credential is authenticated and audited | key, token, session | a `Password` credential, admitted only to open a session |
| `rrd/engine/src/engine/session.rs` | sessions from a key or a token | `security/sign_in.rs`: the password is proven once at admission and the session is opened only by the request that proved it |
| `rrd/server/src/http/auth.rs` | `ApiKey`, `Bearer` | `Password` |
| `rrd/client/src/session.rs` | `create_session` | `create_session_with_password` |
| The command line and the MCP adapter | a key | not changed: machines keep keys |
| Connectome | a credential file | the package that follows this one |

## Decisions

- **PBKDF2 over HMAC-SHA-256, 600,000 iterations or more.** It needs no new dependency (`hmac` and `sha2` were already locked) and is authored here, checked against the published vectors. Argon2 would have been a new dependency.
- **The password is never in a request body.** Bodies are digested into the audit journal, and a digest of a human password can be guessed offline. So a password is set by sending its verifier, which the caller derives, and is sent to sign in only in the `Authorization` header.
- **One derivation per sign-in.** The request's credential is authenticated when it is admitted. Checking again when the session is opened would double the cost and count a wrong password twice, so the admission records which request proved the password and only that request may open the session.
- **Throttling is per principal and in memory.** Five free wrong guesses, then a hold that doubles from 30 seconds to 15 minutes. It resets when the engine restarts; a persisted count is not built.
- **A principal with no password costs the same to refuse** as one with a wrong password, and an unknown name is the same refusal.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrd-contract --lib password` | the derivation matches the published PBKDF2-HMAC-SHA-256 vectors for 1, 2 and 4096 iterations; a verifier checks its own password and no other; weak inputs are refused |
| `cargo test -p rrd-client --test access_password` | passed (28 s): no password signs in before one is set; a verifier of 1,000 iterations is refused; after `set_password` the access shows `has_password` and no read contains the password, the verifier's salt or its key; the session opened with a key before the change is dead; the name and password open a session; a wrong password and an unknown name are `unauthenticated`; a new password ends the old one and the session opened with it; six wrong guesses in a row, then the right password is refused with `resource_exhausted` and "try again in"; another principal is not held; clearing ends sign-in and cannot be done twice; a removed principal's password goes with it |
| `cargo test -p rrd-engine --lib sign_in` | the hold is free five times, then 30 s, doubling, capped at 15 minutes |
| `cargo test --locked -p rrd-contract -p rrd-server -p rrflow-security --lib --tests`; `-p rrd-client --lib --tests` | passed |
| `cargo test --locked -p rrd-engine --lib` | 545 passed, 1 failed, 12 ignored (305 s). The failure is described below |
| `cargo test --locked -p rrd-engine --test workspace_architecture` | 36 passed |
| `python scripts/dev/refresh_contract.py` | 96 HTTP operations; OpenAPI `886469e7…` |
| `cargo clippy --locked --all-targets` on the five crates with `-D warnings`; `cargo fmt --check`; `check_code_shape.py`, `check_architecture.py`, `check_generated_surfaces.py`, `check_documentation.py` | clean |

## Surfaced on the way

- The first test run expected the server to refuse a weak verifier; the client refuses to send it first. The test asserts that refusal. The engine applies the same check (`ChangeAccess::validate`), which no HTTP test reaches because the client stops it.
- `check_code_shape.py` refused a new `sha2::` path in `rrd-contract` and a new allowed long argument list in `rrflow-security`. The password module uses the hasher the contract's validation module already imports, and the repository's new method takes the authority and its passwords as one argument.

## Seen once, not explained

In the one run of the whole `rrd-engine` library suite, `engine::tests::serving::a_requester_waiting_on_a_stale_record_never_sees_the_project_unserved` failed. Its message was not kept, because the run's output was filtered to totals. The test replaces a project's serving record 300 times while another thread reads it, and fails if a read ever finds no record. Run again it passed 5 of 5 alone and 40 of 40 with the other serving tests, and it passed in the whole-suite run made for pull request 613 earlier the same day. This package changes nothing under `serving`. Whether the record can briefly be absent on Windows under load is not known; it is not recorded as a deficiency because it was not reproduced.

## Not proven

- The throttle's times over HTTP: the test shows the hold begins, not that it ends after 30 seconds.
- A password is not zeroed in memory after it is checked.
- No test sends a password longer than 1,024 bytes or text that is not UTF-8.

## Not built

A persisted throttle, a password a person changes for themself (only someone who administers access sets one), password rules beyond length, and Connectome's sign-in and password controls, which are the next package.

## Roadmap and POA&M

POAM-103 stays open, narrowed. No gate status changes.
