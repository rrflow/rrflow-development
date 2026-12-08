# The write-time schema checks leave rrflow-core for the semantic commit

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/schema-checks-leave-core-20261205`

**Owner:** C-03 atomic semantic commit in [Gate C](../../../roadmap/rrflow-1.0/gate-c.md); third increment of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `a9c64ca`.

## Why

- `rrflow-core` was at its recorded limit, 12,318 lines, and "core does not grow" (`check_architecture.py`). Value checks need room for their logic.
- Owner, 2026-12-05, choosing between raising the limit and moving schema out first: "Move schema out of core first: cleaner, but a much bigger job before any value checks land."
- Reading the code before moving it: the schema types are used by rrflowQL, rrflowCX, rrflowCLD, vector, inference and the daemon's engine, server and client. `architecture.toml` lists `rrflow-db` as a dependency to remove from rrflowQL and rrflowCX, and rrflowCLD also depends on it. Moving the types into `rrflow-db` would deepen those dependencies; a schema crate of its own would be a framework change in its own pull request. Only `rrflow-db` calls the write-time verdict, `validate_objects`.
- So this step moves the verdict only, which either answer needs. Whether the types also move is put to the owner; until they answer, the types stay.

## Implementation traceability

| | |
|---|---|
| Current behaviour | `RuntimeSchemaRegistry::validate_objects` in `rrflow/core/src/schema/registry.rs` with `validate_structural_table`, `validate_properties`, `max_overlap`, `windows_overlap` in `rrflow/core/src/schema/validation.rs` |
| Characterisation tests | `required_properties_and_endpoint_types_fail_closed`, `cardinality_is_measured_across_temporal_overlap` (core schema tests); the semantic-commit and constraint tests of `rrflow-db` |
| Canonical destination | `rrflow/db/src/access/semantic_commit/schema_check.rs`, `validate_objects(schema, mutations, records, relations)` |
| Replacement evidence | same error variant (`Error::Core(InvalidRuntime)`) and messages; the two tests moved to `constraint_tests.rs`; the first now also proves the endpoint rejection its name promises |

`rrflow-core` keeps the types, the schema's own structural validation, `catalogue_tables` and `logical_model`, and now exports `RuntimeMutationFamily` and `require_table`, which the verdict shares with the registry's own checks rather than duplicating.

## Changed paths

- `rrflow/core/src/schema/{registry,validation,tests}.rs`, `rrflow/core/src/schema.rs`, `rrflow/core/src/lib.rs`
- `rrflow/db/src/access/semantic_commit.rs`, `.../semantic_commit/{schema_check,plan,constraint_tests}.rs`
- `architecture.toml`: `check_architecture.py --tighten` recorded 11,834 (484 fewer)
- `docs/reference/components/capability-coverage.json`: the two proving tests' new file
- `docs/poam/rrflow-1.0-alpha/poam-034.md`: names the verdict's new place

## Verification

| Command | Result |
|---|---|
| `cargo check --workspace --all-targets --locked` | no errors or warnings |
| `cargo test -p rrflow-core --lib --locked` | 73 passed, 1 ignored |
| `cargo test -p rrflow-db --locked` | every target passes; lib 126 passed, 3 ignored |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py` | OK |

## Not covered

- `rrd-engine` tests were not re-run for this step; the move changes no behaviour and the engine does not call the verdict.
- The limit was tightened to 11,834, as the repository does after a shrink. Value-check fields on the shared schema types in `rrflow-core` must therefore be offset there, unless the owner decides the types move.
