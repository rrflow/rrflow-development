# A client can learn which function runtimes the engine runs

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/function-runtimes-20261210`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract; the [owner direction of 2026-12-10](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `33857353c`.

## Change brief

- **Outcome and roadmap item:** the public contract carries what a client needs to use what the engine does (Gate A). It follows the [function operations](function-operations-20261210.md) of the same day and is needed before Connectome's Functions screen can create a function.
- **Current behavior:** a function definition is accepted only when it names the engine's exact `runtime_profile` and `runtime_build_sha256`. Both were constants inside `rrd/engine/src/engine/function/runtime_profile.rs`. No operation told a client what they are, so a client could list and run functions and could not write one without copying the constants.
- **Target behavior:** `function-runtime-read` lists each runtime with its profile, build digest, artifact media type and largest artifact, and the bounds on the number of functions and on an input and an output.
- **Scope:** `rrd/contract/src/function/catalogue.rs` (`ListFunctionRuntimes`, `FunctionRuntimeDescriptor`, `FunctionRuntimeCatalogue`), `catalogue/function.rs`, `operation_reference.rs`, `openapi.rs`, `protocol.rs`, `lib.rs`; `rrd/engine/src/engine/function/catalogue.rs` (`function_runtimes`), `engine/mod.rs`; `rrd/server/src/http/handlers/function.rs`, `router.rs`; `rrd/client/src/catalogue_call.rs`, `tests/functions.rs`; the conformance fixture's count (91 to 92); the generated SDK and signal projections; the records that cite the OpenAPI digest; the storage qualification fixture and its goldens.
- **Failure oracle:** over real HTTP, the runtimes the engine lists hold exactly the profile and build digest that the conformance fixture's accepted function carries, and the artifact's media type and size fit what is listed; a caller without `FunctionCatalogueRead` is refused.
- **Stop conditions:** none met.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrd-client --test functions` | passed, with the runtime read and its cross-check added |
| `cargo test --locked -p rrd-contract -p rrd-server --lib --tests`; `cargo test --locked -p rrd-client --lib --test generated_catalogue` | passed |
| `cargo test --locked -p rrflow-lab-qualification-storage` | 43 and 11 passed, after the fixture took the catalogue's new digest `9e159446…` and its goldens were rewritten with `RRFLOW_UPDATE_STORAGE_GOLDENS`. Run before the push this time; the earlier package was caught by candidate CI for not doing so |
| `python scripts/ci/check_generated_surfaces.py --check` | 92 HTTP operations; OpenAPI `c63ede1f…`; 7 signal projections verified |
| the five SDK generators | operation lists regenerated |
| `cargo clippy --locked --all-targets -p rrd-contract -p rrd-engine -p rrd-server -p rrd-client -- -D warnings`; `cargo fmt --check` | clean |
| `python scripts/ci/check_code_shape.py`, `check_selected_tests.py`, `check_capability_coverage.py`, `check_documentation.py` | passed |

Not run here: the SDK conformance lanes and the whole `rrd-engine` suite; candidate CI runs them.

## Not built

- The Functions screen in Connectome.
- Typed client methods; the Rust client reaches the operation through `call_operation`.

## Roadmap and POA&M

No status change.
