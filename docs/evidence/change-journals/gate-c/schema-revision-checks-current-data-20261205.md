# A schema revision is checked against every current version it constrains

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/schema-revision-checks-current-data-20261205`

**Owner:** C-03 atomic semantic commit in [Gate C](../../../roadmap/rrflow-1.0/gate-c.md); first increment of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `bea3c2c`.

## Why

- On 2026-12-05 the owner said SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now".
- Reading the write path before adding any language showed that the commit already enforces field types, required fields, closed property sets, unique fields, edge endpoint types, unique pairs and edge cardinality (`rrflow/core/src/schema/registry.rs`, `validate_objects`). Before more constraints are added, the existing ones must hold when the schema changes.
- They did not. A new schema revision was checked only against the versions committed with it; uniqueness and cardinality were the only rules re-checked against stored data (`constraints::load`). A revision that made a field required, or changed its type, was published over current rows that broke it.

## Files read

- **Kernel:** `rrflow/core/src/schema/{types,validation,registry}.rs`, `rrflow/core/src/runtime/model.rs` (`RuntimeMutation`, `RuntimeValue`).
- **Commit path:** `rrflow/db/src/access/semantic_commit.rs`, `semantic_commit/{plan,constraints,effects,constraint_tests}.rs`, `rrflow/db/src/access/vector.rs` (`RuntimeVectorHead`), `rrflow/db/src/keyspaces/runtime.rs`.
- **Language:** `rrflow/ql/src/lib.rs`, `src/syntax.rs`, `src/syntax/ast.rs`; `rrd/engine/src/engine/query_transaction.rs`.
- **Records:** `architecture.toml` (`[core]`), the framework, the 2026-11-29 and 2026-11-30 owner direction records, [POAM-066](../../../poam/rrflow-1.0-alpha/poam-066.md), and the 2026-12-02 journal [ql-order-offset-count](../gate-f/ql-order-offset-count-20261202.md).

## Change brief

- **Current behavior.** `validate_schema_and_objects` validates the commit's own mutations against the effective schema. With a proposed revision it loads stored records only when some table declares unique fields, and stored relations only when some relation declares a pair or cardinality rule; those are used for uniqueness and cardinality alone.
- **Target behavior.** A proposed revision is checked against every current head (records, relations, vectors, series, geo values, objects) of each table whose contract it changes or removes, except heads the same commit replaces or retires. The kernel (`RuntimeSchemaRegistry::validate_objects`) stays the only verdict authority: the heads are passed to it as mutations beside the commit's own. A refused revision publishes nothing.
- **Bi-temporal semantics.** Version history is not re-checked. A version that was valid under the revision in effect when it was committed stays readable at that coordinate; the new revision governs current knowledge from its cursor on.
- **Not re-checked:** events, which have no current head; claims, which no table schema governs.
- **Failure oracle.** `tightened_schema_revisions_are_checked_against_current_data` fails on `main` with "required: a revision that current data violates was published".
- **Stop conditions.** An existing constraint, temporal or commit test changes its result; an unchanged table is read during a schema change.

## Change

- `rrflow/db/src/access/semantic_commit/constraints.rs`: `constrained_heads` loads, by kind prefix, the current heads of each table whose table entry, record schema or relation schema differs between the stored and the proposed revision, verifies each key against its identity, and drops heads the commit touches. Where a model keeps its heads is one match (`FamilySpace`).
- `rrflow/db/src/access/semantic_commit/plan.rs`: a schema change validates the commit's mutations and those heads in one kernel call.
- `rrflow/db/src/access/vector.rs`, `access/mod.rs`: `RuntimeVectorHead::vector` reads the vector a head publishes.
- `rrflow/db/src/keyspaces/runtime.rs`: `runtime_kind_prefix` accepts every current-head space; their identity keys already share the scope, kind, id layout.
- Tests in `constraint_tests.rs`:
  - `tightened_schema_revisions_are_checked_against_current_data`: a required field and a changed type are each refused with the cursor unchanged; fixing the row and the schema in one commit is accepted. Run on rrflowMX and rrflowKV.
  - `dropped_tables_with_rows_are_refused_and_unchanged_tables_are_not_read`: removing a table that has current rows is refused; a revision that changes only its migration note reads zero rows.

## Verification (Linux, cloud session)

- `cargo test -p rrflow-db --lib tightened_schema` on `main` with only the test added: fails as stated above.
- `cargo test -p rrflow-db`: every target passes (library 126 passed, 3 ignored, the same ignored set).
- `cargo test -p rrd-engine --lib --locked`: see the pull request; recorded there when the run finishes.
- `cargo fmt`, `check_architecture.py`, `check_code_shape.py`: see the pull request.

## Surfaced in candidate CI (2026-12-07)

- `rrd/engine/tests/engine_authority.rs::one_authority_coordinates_security_data_catalogues_audit_and_reopen` failed with "Record table type rrflow-seat is not registered in the catalogue". Its fixture committed revision 2 without the memory engram tables that installation puts in revision 1, while the installed seat row was current. That is the case this change refuses. The fixture now carries the installed memory engram tables into revision 2; the engine behavior is unchanged. I had run the `rrd-engine` library suite, not its integration tests, before this branch left draft.

## Not covered, and still open

- **Cost.** A schema change that alters a table's contract scans that table's current heads. Unchanged tables are not read. No budget bounds the scan yet.
- **Value checks** (ranges, lengths, allowed values) need the property schema to grow. The owner decided on 2026-12-05 to move the schema subject out of `rrflow-core` first rather than raise the core line limit; that is the next structural increment.
- **Declaring a schema in rrflowQL** is not built; a schema still enters as a JSON registry binding.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** none; the defect was found and fixed in this package.
