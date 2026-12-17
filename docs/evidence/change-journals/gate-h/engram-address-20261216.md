# An engram is addressed under its instance

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/engram-address-20261216`

**Owner:** [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); the address is owned by [local engram authorization](../../../reference/security/local-engram-authorization.md) and [engram control](../../../reference/operations/engram-control.md)

**Starting revision:** `main` at `aad3d3495`.

## Change brief

- **Outcome and roadmap item:** the installed operator can read the engram's own record, which Connectome shows as System > Cluster history; Gate H, one contract for every client.
- **Current behavior:** all six clients addressed `engram-read` as engram, then instance. Grants cover the addresses that begin with theirs, and an installation grants its operator the instance, so every installed project answered 403. With access control off the same request was answered.
- **Target behavior:** one address, instance then engram, as the two owning records and the engine's own audit already have it. The server refuses any other.
- **Scope:** `rrd/client/src/operation/operations.rs`; the TypeScript, Python, Go, Java and .NET clients' default resource; `rrd/server/src/http/handlers/data.rs`; the client conformance harness and the HTTP process tests.
- **Failure oracle:** the shared client conformance, whose principal now holds only what an installation grants.
- **Research decision:** none. **Trace and debugging decision:** none added.
- **Stop conditions:** a grant or the comparison of grants had to change. Not met.

## Why no test saw it

The conformance harness gave its principal a second grant that began with the engram, which no installation gives. The server's own test ran without access control. The extra grant is removed and the test now runs with one principal who holds the instance.

## Evidence

| Command | Result |
|---|---|
| the Rust client's conformance, harness changed and client not | failed: `403 PermissionDenied` at `read_engram` |
| the same, client changed | passed |
| conformance, TypeScript, Python, Go and .NET | passed, each in its own run |
| `cargo test -p rrd-server --test http_process --locked` | 24 passed, `an_engram_has_one_address_also_without_access_control` among them |
| `cargo clippy -p rrd-server -p rrd-client --all-targets --locked -- -D warnings`; `cargo fmt --all --check` | clean |

The conformance was run from `scripts/ci/run_sdk_conformance.py` with debug information off, because of [POAM-100](../../../poam/rrflow-1.0-alpha/poam-100.md), and TypeScript without its install step, because the installed pnpm is older than the one the package names.

## Not run

- The Java client's conformance: Java is not installed on this machine.
- Cluster history in the desktop application: Connectome takes the corrected client when its engine pin moves.
