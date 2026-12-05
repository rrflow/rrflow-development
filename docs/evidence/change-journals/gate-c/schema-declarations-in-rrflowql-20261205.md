# Tables are declared in rrflowQL transaction programs

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-c/schema-declarations-in-rrflowql-20261205`

**Owner:** C-03 atomic semantic commit in [Gate C](../../../roadmap/rrflow-1.0/gate-c.md); fourth increment (I4) of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `7e97ba9`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now".
- Before this step, field types, required and unique fields, closed or open tables and edge endpoint and count limits were enforced on commit (increments I1 and I3) but could only be declared by binding a typed schema registry. rrflowQL had no words for them.
- The coverage list ([capability-coverage.json](../../../reference/components/capability-coverage.json)) marked `schema.types-required`, `schema.strict` and `schema.edge-endpoints` as partial, closing in I4.

## Change brief

| | |
|---|---|
| Current behaviour | `BEGIN; MUTATE $b; COMMIT|CANCEL;` only; at least one binding required by the contract |
| Target behaviour | `TABLE <kind> <model> [FROM … TO …] [(field type [REQUIRED] [UNIQUE], …)] [UNIQUE PAIR] [MAX OUT n] [MAX IN n] [OPEN]` and `DROP TABLE <kind>` before the first `MUTATE`; the engine lowers them into one schema revision committed first in the same transaction |
| Failure oracle | a program whose own `MUTATE` breaks its declared schema commits nothing; a revision that current data breaks is refused; an exact retry of a committed schema program replays its receipt |
| Stop conditions | no new transaction authority; no SurrealDB names; no core growth |

## Implementation

- `rrflow/ql/src/syntax/schema.rs` (new): `SchemaStatement`, `TableDefinition`, `FieldDefinition`, `EdgeDefinition`, their parser and canonical form, and `schema_revision(statements, current)`, which applies the statements to the current registry at the next revision with the canonical statements as its migration text and validates the result.
- `rrflow/ql/src/syntax/{ast,parse}.rs`, `rrflow/ql/src/syntax.rs`: `TransactionProgram.schema`; schema statements must come before `MUTATE`; a program needs at least one statement of either kind.
- `rrd/contract/src/query.rs`: `ExecuteQueryTransaction` accepts zero bindings, for a program of schema statements alone; the engine still requires the supplied bindings to equal the program's.
- `rrd/engine/src/engine/query_transaction.rs`: after `begin`, a schema program lowers against the current schema and prepends one `PutSchema`. The begin intent digest binds the canonical program and the bound mutations, not the lowered registry. If the begin replays a transaction that already committed, the stored receipt is returned (`committed_receipt`, after authentication and commit authorization) instead of lowering again, because the current schema is then the revision that program produced.

The parser lowers into the existing `RuntimeSchemaRegistry`; no type moved and `rrflow-core` did not change.

## Changed paths

- `rrflow/ql/src/syntax.rs`, `rrflow/ql/src/syntax/{schema,ast,parse}.rs`, `rrflow/ql/tests/syntax_parser.rs`
- `rrd/contract/src/query.rs`, `rrd/contract/tests/public_contract/engram_and_query.rs`
- `rrd/engine/src/engine/query_transaction.rs`, `rrd/engine/src/engine/tests/query_transaction.rs`
- `docs/reference/query/transactions-and-joins.md`, `docs/reference/components/rrflowql.md`
- `docs/reference/components/capability-coverage.json`: `schema.types-required`, `schema.strict`, `schema.edge-endpoints` to built; `schema.on-delete` moved to unassigned (I4 did not add it); I2 and I4 done; I3 in progress, because only the write-time checks moved and whether the types move waits on the owner

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql --locked` | every target passes, including `schema_statements_parse_canonically_and_lower_into_one_revision` |
| `cargo test -p rrd-contract --locked` | every target passes |
| `cargo test -p rrd-engine --lib --locked` | 531 passed, 10 ignored, including `declared_schema_commits_one_revision_and_constrains_its_own_program` |
| `cargo check --workspace --all-targets --locked` | no errors or warnings |
| `cargo clippy -p rrflow-ql -p rrd-contract -p rrd-engine --tests` | no warnings |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py` | OK |

The engine test proves, in order: a declared required field missing from the program's own `MUTATE` refuses the whole program and stores no schema; a valid program commits revision 1 with the canonical migration text and two mutations; an exact retry replays the same receipt; a second record with the same unique title is refused; a schema-only program widens the table to revision 2; `DROP TABLE` of a table with rows is refused. The same `rrd-engine` run also re-ran increment I3, whose journal recorded that it had not.

## Coverage after this step

rrflowQL against SurrealQL: 19 of 56 built, 12 partial, 23 missing, 2 rejected (was 16, 15, 23, 2).

## Not covered

- No single test runs an edge table declared in rrflowQL end to end; the lowering of `FROM`, `TO`, `UNIQUE PAIR` and `MAX OUT`/`MAX IN` is proven in `rrflow-ql`, and enforcement of that registry by the commit tests in `rrflow-db`. The coverage note says so.
- Value checks (range, length, allowed values, pattern), richer types and defaults are increment I5.
- `REFERENCE ON DELETE`-style behaviour is built but not declared in rrflowQL.
- `ALTER`-style partial edits are not offered: `TABLE` replaces one table's whole declaration.
