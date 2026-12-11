# The OpenAPI document shares the function shape, so generated clients can follow it

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-a/openapi-function-shape-20261210`

**Owner:** [Gate A](../../../roadmap/rrflow-1.0/gate-a.md), the public contract

**Starting revision:** `main` at `74ba7afb4`.

## Change brief

- **Outcome and roadmap item:** generated projections come from one owner and are usable (Gate A). It repairs a defect the [function operations](function-operations-20261210.md) put on `main`.
- **Current behavior:** `FunctionValueShape` refers to itself (a list of shapes, an object of shapes). The OpenAPI export published two self-referring types, `QueryValue` and `VectorPayloadFilter`, under `components/schemas`, and left any other inside the route that used it, as a reference into that route. The generated TypeScript client could not follow those: `pnpm typecheck` in `sdks/typescript` failed with 30 errors on `main`, and so did any application that type-checks that client, which is how it was found, in Connectome at the new pin.
- **Target behavior:** every self-referring type is published once under `components/schemas`, and no reference in the document points anywhere else.
- **Scope:** `rrd/contract/src/openapi.rs` (`SHARED_RECURSIVE_SCHEMAS`, `openapi_function_value_shape_schema`, the rebase rule), `protocol.rs` (the digest), `rrd/contract/tests/public_contract/catalogue.rs`; the generated SDK and signal projections; the records that cite the digest.
- **Failure oracle:** `every_openapi_reference_points_at_a_shared_schema`: every `$ref` in the document is `#/components/schemas/NAME` for a name the document holds. `pnpm typecheck` in `sdks/typescript` passes.
- **Stop conditions:** the change altered a route's request or response. Not met: the endpoint catalogue is unchanged, so its pinned digest in the storage qualification fixture stands; only where a schema is written in the document moved.

## Evidence

| Command | Result |
|---|---|
| `pnpm typecheck` in `sdks/typescript`, before | 30 errors, all `Property 'schema' does not exist` on a route's `["schema"]["$defs"]["FunctionValueShape"]` |
| the same, after `pnpm generate` | 0 errors |
| `cargo test --locked -p rrd-contract -p rrflow-lab-qualification-storage` | passed, with the new test |
| `python scripts/ci/check_generated_surfaces.py --check` | 92 HTTP operations; OpenAPI `9ad70dd2…`; 7 signal projections verified |
| the five SDK generators | regenerated |
| `cargo clippy --locked --all-targets -p rrd-contract -- -D warnings`; `cargo fmt --check`; `check_code_shape.py`; `check_documentation.py` | clean |

## Why candidate CI did not catch it

No lane runs the TypeScript client's own type check; the SDK conformance lane runs its behavior. The new contract test fails for the cause in every language's generator, in the lane that already runs when `rrd-contract` changes. Adding the type check to a lane is not part of this package.

## Roadmap and POA&M

No status change.
