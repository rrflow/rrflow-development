# 2026-12-29: statements that write a record and a relation

## Asked

- A person defines a table, writes records and a relation, queries, and restarts the engine, by statements alone.

In [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), last section of 2026-12-29, item 12. This is package E-B of [the plan](../plans/engine-console-and-generated-interface.md).

## Change brief

| | |
|---|---|
| Outcome | OBJ-04 and the roadmap row at `docs/roadmap/rrflow-1.0.md:26` (one AI-oriented relational and document database). No status changes |
| Before | a transaction program held schema statements and `MUTATE $binding`; a record or a relation was written only as a typed binding the request supplied beside the text |
| After | a program also holds `PUT record`, `PUT relation` and `RETIRE record\|relation`. Each is bound to the schema and lowered into the mutation a typed binding carries, in the one list the program commits. `MUTATE $binding` stays as the parameter form and is unchanged |
| Failure oracle | a statement and its typed binding giving different runtime commit digests; any existing test changing result; a typed binding needing a grant it did not need |
| Research | none |
| Trace and debug | none added |
| Stop conditions | a public contract type having to change; a check failing for a reason outside this scope |

No public contract type changed: `ExecuteQueryTransaction` and `QueryTransactionResult` are as they were.

## Grammar

```text
PUT record <kind>:<id> AT VALID <from> [UNTIL <to>] [(<field> <value>, ...)]
PUT relation <kind>:<id> FROM <kind>:<id> TO <kind>:<id> AT VALID <from> [UNTIL <to>] [(...)]
RETIRE record|relation <kind>:<id> AT VALID <at>
```

Three statements that pass in `a_statement_and_its_binding_commit_the_same_runtime_commit`:

```text
PUT record prompt:p1 AT VALID 1100 (title "one", score 1)
PUT relation caused:c1 FROM prompt:p1 TO prompt:p2 AT VALID 1100 UNTIL 1900 (weight 0.5)
RETIRE relation caused:c1 AT VALID 1200
```

Schema statements come first; `PUT`, `RETIRE` and `MUTATE` follow in written order. A value is written as a stored parameter's value is. The canonical text prints fields in name order.

## What changed

| Where | What |
|---|---|
| `rrflow/ql/src/syntax/mutation.rs`, `syntax/mutation/{parse,tests}.rs` (new) | `WriteStatement`, `RecordWrite`, `RelationWrite`, `Retirement`, `WriteFamily`, `ProgramMutation`; reading and printing; a statement is valid when its canonical text reads back as itself |
| `rrflow/ql/src/mutation.rs`, `mutation/tests.rs` (new) | `bind_writes`, `BoundWrite` (private field), `WriteRefusal`. Compiled without the `execution` feature; uses `rrflow-core` only |
| `rrflow/ql/src/syntax/words.rs` (moved from `syntax/schema/words.rs`) | the word reader, now used by two subjects; gains `reference` and `time` |
| `rrflow/ql/src/syntax/ast.rs`, `syntax/parse.rs` | `TransactionProgram.mutation_bindings` becomes `mutations: Vec<ProgramMutation>`, with `bindings()` and `writes()`; the 256-statement limit counts every statement; the parser dispatches `PUT` and `RETIRE` |
| `rrflow/ql/src/syntax/schema.rs`, `syntax/schema/{parameter,parse,checks}.rs` | the value reader and `field_name` are visible inside `syntax`; `model_word` and `value_type_word`; the import of the moved word reader |
| `rrd/engine/src/engine/query_transaction.rs` | the intent carries the write statements of a program that commits; `bind_query_intent` binds them to the program's own revision or the schema at the read stamp and raises each with `public_data_mutation`; `program_mutations` builds the one list in written order; `mutation_count` counts statements; a committed retry returns the stored receipt |
| `rrd/engine/src/engine/transaction.rs` | `begin_transaction_with_intent` returns what was bound, and checks `TransactionCommit` before binding when the intent has write statements |
| `rrd/server/src/http/handlers/data.rs` | the comment on `execute_query_transaction` says what is authorized |
| `rrflow/ql/tests/write_statements.rs`, `rrd/engine/src/engine/tests/query_transaction/statements.rs` (new) | tests through the public surface and through the engine |
| `docs/reference/query/transactions-and-joins.md`, `docs/reference/components/rrflowql.md`, the plan's E-A and E-B rows, `docs/poam/rrflow-1.0-alpha/poam-044.md`, `docs/architecture/workspace-map.md` (generated) | the records corrected in the same change |

## Audit items and their tests

| Item | Where | Test |
|---|---|---|
| W1 binding outside `plan/` | `rrflow/ql/src/mutation.rs` | `cargo clippy -p rrflow-ql --lib --no-default-features` |
| W2 word reader moved | `rrflow/ql/src/syntax/words.rs` | the schema tests, unchanged |
| W3 files under 800 lines | `ProgramMutation` is in `syntax/mutation.rs`; `ast.rs` is 699 lines | `check_code_shape.py` |
| W4 records corrected | the records above; the doc comment on `TransactionProgram` | `check_documentation.py` |
| W5 outcome and roadmap row | the change brief | no status changed |
| S1 engine-owned tables refused | `project_owned` in `mutation.rs`: a name beginning `rrflow-`, a reasoning or lifecycle model | `engine_owned_tables_are_refused_by_model_and_by_name` |
| S1 for a relation's ends (added after the security audit) | the same `project_owned`, called for `FROM` and `TO` | `a_relation_refuses_an_engine_owned_end_by_model_and_by_name`, `a_relation_statement_refuses_an_engine_owned_endpoint` |
| S2 commit permission before binding | `begin_transaction_with_intent` | `a_begin_only_principal_learns_nothing_from_a_statement` (fails with the check removed) |
| S2 leaves typed bindings as they were | no check added for an intent without write statements | `a_program_of_bindings_alone_needs_the_grants_it_needed_before` |
| S3 statements counted | `TransactionProgram::validate`, `mutation_count` | `write_statements_count_toward_the_statement_limit`, `a_program_admits_256_statements_of_any_form_and_refuses_one_more`; `mutation_count` asserted in the engine tests |
| S4 lowered at the stored read stamp; a committed retry binds nothing | `begin_transaction_with_intent`, `execute_query_transaction` | `statements_define_write_relate_query_and_survive_reopen` |
| One write path | `program_mutations` | `a_statement_and_its_binding_commit_the_same_runtime_commit` |
| Relation rules kept | the commit path, unchanged | `statement_writes_meet_relation_rules_and_grants` |

What the two tests added after the security audit found:

- A relation statement whose end was an engine-owned record was not refused: it committed. The ends were left to the commit, which checks the kinds a relation joins and not who owns them. Binding now refuses such an end.
- A program of typed bindings alone is unchanged. With begin and commit it commits. With begin alone it is refused at commit with a lease left open, which is what the code at `HEAD` does: `transaction.rs` there checks `TransactionBegin` at line 61 and `TransactionCommit` at line 183.

## Checks (debug build, two build jobs)

| Command | Result |
|---|---|
| `cargo test -p rrflow-ql` | 170 passed, 0 failed |
| `cargo test -p rrd-engine --lib query_transaction` | 9 passed, 0 failed |
| `cargo test -p rrd-engine --lib` | 601 passed, 0 failed, 12 ignored; run before the two tests and the end refusal were added, not rerun after |
| `cargo test -p rrd-server --test http_process query_transaction` | 2 passed; run before the two tests and the end refusal were added, not rerun after |
| `cargo clippy -p rrflow-ql -p rrd-engine --lib --tests -- -D warnings` | clean |
| `cargo clippy -p rrflow-ql --lib --no-default-features --locked -- -D warnings` | clean |
| `cargo fmt -p rrflow-ql -p rrd-engine --check` | clean |
| `check_code_shape.py`, `check_architecture.py`, `check_selected_tests.py`, `check_generated_surfaces.py`, `check_documentation.py` | OK; no selector changed |

## How it differs from the design

- `bind_writes` takes `Option<&RuntimeSchemaRegistry>`, so that no schema is its own refusal, and returns `WriteRefusal` and not the crate's `Error`: a new variant of that enum broke an exhaustive match in `rrd/engine/src/runtime/query/attributes.rs`, which this package does not own.
- A program that ends in `CANCEL` lowers no write statement, so cancelling one needs no commit permission and reports no binding refusal.
- An id is never quoted: the canonical id grammar holds no character that needs it.
- `-0` in a field's value is read as `0`, so that a statement prints as it reads.
- Two refusal texts changed: a value's nesting limit no longer says "a parameter's", and the order refusal names `PUT`, `RETIRE` and `MUTATE`.
- The permission test for S2 is a test of its own, and two tests were added after the security audit.
- A relation's ends pass the allow-list, which the design left to the commit.

## Not done

- Connectome's keyword list, `connectome/src/rrflow/ql/keywords.ts`, does not hold `PUT`, `RETIRE` or `UNTIL`. It belongs to a Connectome pull request.
- Authorization by mutation kind does not exist for any write, by statement or by binding, and is unchanged: a transaction is authorized once at the instance resource.
- A typed binding has no refusal for an engine-owned table and is unchanged. Only statements have it.
- A statement that changes some fields of a record, writes many records from a query, or writes any other mutation family.
- A binding refusal reaches a client as text ([POAM-044](../../docs/poam/rrflow-1.0-alpha/poam-044.md) stands).
- Not read by the agent that made the change: `docs/roadmap/rrflow-1.0.md` beyond row 26; the framework record outside sections 1.1 to 1.4 and 3; `rrflow/ql/src/syntax/parser.rs` lines 1 to 599; `syntax/ast.rs` lines 121 to 519; `rrflow/ql/tests/syntax_parser.rs` lines 1 to 559.
