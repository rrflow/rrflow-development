# A principal can be added, re-keyed and removed through the public contract

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/access-principals-20261212`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract; package A2 (second part) of the [conversion engine-packages plan](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#51-accounts-and-access-22-rows)

**Starting revision:** `main` at `fe22cb8ee` on 2026-12-12.

## Change brief

- **Outcome and roadmap item:** Gate A. Owner, 2026-12-12: continue the conversion to native RRFlow. Package A2, second part.
- **Current behavior:** `access-preview` and `access-apply` change roles, the roles a principal holds and whether it may sign in. A principal cannot be added or removed and its key cannot be replaced, so the only people who can ever sign in are the ones the installation made.
- **Target behavior:** three more changes in the same two operations: add a principal, remove one, replace one's key. The engine generates the key and returns it once in the apply's answer.
- **Scope:** `rrflow/security/src/change.rs` (three `AuthorityChange` variants); `rrd/contract/src/access.rs` (`NewAccessPrincipal`, three `AccessChange` variants, `IssuedCredential`, `AccessChangeResult::issued`), `operation_reference.rs`; `rrd/engine/src/engine/security/access.rs`; `rrd/client/tests/access_principals.rs` (new); the derived files `scripts/dev/refresh_contract.py` rewrites; the security reference, POAM-103, the capability coverage record.
- **Failure oracle:** over real HTTP against an installed engram: a preview of an added principal issues no key and stores nothing; the apply returns one 64-character key; no read returns the key or its digest; the key opens a session that does what the principal was granted, and a guess does not; adding it again is refused; a re-key returns a different key at credential revision 2, and the old key and the session opened with it are refused; the administrator cannot remove themself; removing the principal ends its session and its key.
- **Research decision:** none.
- **Trace and debugging decision:** none added. The audit record of the apply holds the digest of the answer, not the answer.
- **Stop conditions:** the server keeps a mutation's answer anywhere, which would keep the key. Checked: `rrd/server/src/http/envelope.rs` requires an idempotency key for a mutation but stores no answer. Not met.

## Decisions taken in the change brief

- **The engine makes the key, not the caller.** A caller-chosen key would be a password by another name, and passwords are their own package (A3). The key is 32 random bytes as 64 hexadecimal characters, the form the installation's own operator key has.
- **Returned once, kept nowhere.** Only the digest is stored. `IssuedCredential` prints `<redacted>` when formatted for a log. If the answer is lost, the principal is re-keyed.
- **A preview issues nothing.** It runs the same rules with keys that are thrown away, so what it shows is what the apply stores, except the moment a new principal becomes valid: that is when it is stored. The test first assumed the two were equal and was corrected to compare everything else exactly and that moment by order.
- **No new operation.** The catalogue still has 95.
- The key's length is a constant beside the code that uses it, not a `config` entry; the crate has no `config` module yet.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrd-client --test access_principals` | first run failed on the preview-equals-apply assumption above; after the correction, `a_principal_is_added_rekeyed_and_removed_and_only_its_current_key_signs_in` passed |
| `python scripts/dev/refresh_contract.py` | 95 HTTP operations; OpenAPI `d67bb4a8…`; one command, no hand steps |
| `cargo test --locked -p rrd-contract -p rrd-server --lib --tests`; `-p rrd-client --lib --tests`; `-p rrflow-security` | passed |
| `cargo test --locked -p rrd-engine --lib security`; `--test workspace_architecture` | 17 passed; 36 passed |
| `cargo clippy --locked --all-targets` on the five crates with `-D warnings`; `cargo fmt --check` | clean |
| `check_code_shape.py`, `check_architecture.py`, `check_capability_coverage.py`, `check_generated_surfaces.py`, `check_documentation.py` | passed |

Not run here: the SDK conformance lanes, the whole `rrd-engine` suite and the whole workspace; candidate CI runs them.

## Not proven

- The first catalogue description written for `access-apply` was 731 bytes and the catalogue's own limit of 600 refused it at build time; it was shortened. No test reads the description for accuracy.
- `SecurityState::changed` still has no unit test of its own.
- A key is not zeroed in memory after it is returned.

## Not built

Changing a token issuer or a bound identity, a validity window or description on a principal, built owner, editor and viewer roles, accounts with a password, and the Connectome controls for these three changes.

## Roadmap and POA&M

POAM-103 stays open, narrowed again. No gate status changes.
