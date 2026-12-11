# Functions are reachable: three public operations

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/function-operations-20261210`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract; the [owner direction of 2026-12-10](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `d72677517`.

## Change brief

- **Outcome and roadmap item:** the public contract carries what the engine does (Gate A). Owner, 2026-12-10: a feature that must drive RRFlow is authored in the engine first.
- **Current behavior:** `RrdEngine` had `function_catalogue`, `replace_function_catalogue` and `execute_function`, each with its own security action and audit operation, and the contract had their request and response types. The endpoint catalogue had no row for any of them, so no HTTP route, no client and no SDK could reach a function. Connectome's ledger recorded 32 function capabilities as "engine cannot do it", and the capability coverage record said user-defined functions were missing.
- **Target behavior:** three operations in the catalogue, served over HTTP, callable from the Rust client and listed by every SDK.
- **Scope:** `rrd/contract/src/catalogue/function.rs` (new), `catalogue.rs`, `operation_reference.rs`, `openapi.rs`, `protocol.rs` (the OpenAPI digest); `rrd/server/src/http/handlers/function.rs` (new), `handlers/mod.rs`, `router.rs`; `rrd/client/src/catalogue_call.rs`, `rrd/client/tests/functions.rs` (new); `fixtures/rrd-sdk-conformance-v1.json` (operation count 88 to 91); the generated SDK and signal projections; the six records that cite the OpenAPI digest; the capability coverage record.
- **Failure oracle:** over real HTTP against an installed engram: a function is published, read back equal, and run with the conformance fixture's expected output; each operation refuses a caller without its permission; a stale replacement is refused; a repeat returns the stored receipt; the function survives a restart.
- **Research decision:** none. The engine behavior is unchanged; only its reach is.
- **Trace and debugging decision:** none added; the operations use the audit operations the engine already had.
- **Stop conditions:** exposing an operation needed a change to what the engine method does. Not met.

## The operations

| Operation | Route | Permission | Retry |
|---|---|---|---|
| `function-catalogue-read` | `POST /v1/functions/catalogue/read` | `FunctionCatalogueRead` | read |
| `function-catalogue-replace` | `POST /v1/functions/catalogue/replace` | `FunctionCatalogueWrite` | keyed mutation, compare-and-swap on the revision |
| `function-execute` | `POST /v1/functions/execute` | `FunctionExecute` | keyed mutation; a repeat returns the stored receipt |

They are a new reference family, Functions, the eleventh.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrd-client --test functions` | `a_function_is_published_read_and_run_through_the_public_operations` passed |
| `cargo test --locked -p rrd-contract -p rrd-server --lib --tests` | passed, after the fixture's operation count moved to 91 |
| `cargo test --locked -p rrd-client --lib --test generated_catalogue` | passed |
| `python scripts/ci/check_generated_surfaces.py --check` | 91 HTTP operations; OpenAPI `afeab600…`; 7 signal projections verified |
| each SDK's generator (`sdks/python`, `java`, `dotnet` `scripts/generate.py`; `go run ./cmd/generate`; `pnpm generate`) | operation lists regenerated |
| `cargo clippy --locked --all-targets -p rrd-contract -p rrd-server -p rrd-client -- -D warnings`; `cargo fmt --check` | clean |
| `python scripts/ci/check_code_shape.py`, `check_selected_tests.py`, `check_architecture.py`, `check_capability_coverage.py`, `check_documentation.py` | passed |

Not run here: the SDK conformance lanes in the five languages and the whole `rrd-engine` suite; candidate CI runs them.

## What was learned on the way

Publishing the identical catalogue a second time is accepted and answers the stored catalogue; the test first assumed a refusal. A replacement that expects a revision that is not current is refused with `conflict`.

## Surfaced by candidate CI

The first candidate run failed in the engine fast lane (alarm #598): 34 tests of `rrflow-lab-qualification-storage` refused with "public catalogue identity differs from validator". That crate's fixture pins the digest of the endpoint catalogue, and three new operations change it. The lane selector runs that crate for exactly this reason whenever `rrd-contract` changes; it was not run locally before the push. Fixed on the branch: the fixture's `public_catalogue_sha256` is the catalogue's new digest, `0caabf47…`, and the two goldens derived from it were rewritten with the test's own `RRFLOW_UPDATE_STORAGE_GOLDENS` switch. `cargo test --locked -p rrflow-lab-qualification-storage` then passed: 43 and 11.

## Not built

- The Functions screen in Connectome, which is the reason for this package.
- A statement in rrflowQL that defines a function, and calling one from a query. The coverage record says partial for that reason.
- Typed methods on the Rust client and the other SDKs; the Rust client reaches the operations through `call_operation`.

## Roadmap and POA&M

No status change.
