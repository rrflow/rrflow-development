# The schema travels as rrflowQL text

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/schema-as-rrflowql-text-20261208`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md), section 4 (package 6); working plan [`.ai/plan-engine-restructure.md`](../../../../.ai/plan-engine-restructure.md); [owner direction of 2026-11-24 to 2026-11-29](../../../roadmap/engine-structure-owner-direction-20261129.md).

## Change brief

Baseline: branch `claude/project-thread-iuckna` at `d0017ded5`, where rrflowQL already reads and prints the whole catalogue. Current behavior there: the wire contract (`rrd/contract/src/data.rs`) holds its own structured copy of the catalogue: 16 types, among them `DataSchemaRegistry`, `DataTableSchema`, `DataRecordSchema`, `DataRelationSchema`, `DataEventSchema`, `DataSchemaMode` and `DataEngramOrganisation`, and the engine converts it to and from the core `RuntimeSchemaRegistry` in `model/lower.rs` and `model/raise.rs`. Two type sets describe one catalogue, and the organisation rules are checked twice.

Target: a client sends and reads the catalogue as rrflowQL schema statements. `DataSchema { revision, migration, statements }` is the whole wire shape; the contract only bounds the text (non-blank, at most 1 MiB, no NUL). The engine parses it with `rrflow_ql::parse_schema` and prints it with `rrflow_ql::schema_text`. The contract's structured copy and its converters are deleted.

Owner, 2026-12-07 (relayed): "rrflowQL" owns schema; rrflowQL "is the unified, multi-modal query and execution language for the rrflow engine". Owner, 2026-12-08 (relayed): build the code; move schema into rrflowQL.

Failure oracle: the workspace does not compile; a test that passed on the baseline fails; a refusal that the contract made is no longer made by rrflowQL or core. Stop condition: the durable change-log format would change (it does not in this package).

Research decision: none. Trace and debugging decision: none; no trace target changes.

## Traceability

| Was | Is |
|---|---|
| `rrd/contract/src/data.rs`: 16 structured catalogue types and their validation | `DataSchema { revision, migration, statements }` and `MAX_DATA_SCHEMA_BYTES` |
| `TransactionMutation::PutSchema { registry }` | `PutSchema { schema }` |
| `rrd/engine/src/engine/model/lower.rs` and `raise.rs` catalogue converters (about 450 lines) | `rrflow_ql::parse_schema` in, `rrflow_ql::schema_text` out |
| Organisation rules checked in the contract and in core | checked once, in core, reached through rrflowQL; `organisation_refusals_name_the_rule` covers 16 refusals |
| Memory engram catalogue built from structs | `MEMORY_ENGRAM_SCHEMA`, three `TABLE` statements |
| Tests, the runnable example, the CLI sustained workload, the lab adapter, `scripts/dev/bitemporal_proof.py`, HTTP fixtures | write rrflowQL text |
| `workspace_architecture::schema_catalogue_has_one_explicit_logical_model_authority` pinned the contract's table map | pins that the contract holds no structured catalogue |
| A schema revision that drops a table still holding current rows was refused with "Record table type prompt is not registered in the catalogue" | rrflowKV refuses it by name: "table doc cannot be dropped: it still holds 1 current row; retire them first" (`constraints.rs`, test `dropped_tables_with_rows_are_refused_and_unchanged_tables_are_not_read`) |
| An edge's `FROM`/`TO` or an event's `SUBJECT ... OF` could name a table that does not exist; neither the contract nor core checked it (found on the live run) | rrflowQL refuses it: "table points names nowhere, which is not a table". Core is at its line limit, so the check lives in rrflowQL, which owns the schema |

## Not in this package

- The core `RuntimeSchemaRegistry` stays the one type set. It cannot move into rrflowQL while rrflowKV's commit check uses it; that needs rrflowDB as the commit coordinator (package 7).
- The change log still stores the catalogue as typed structs, not text. Same dependency.
- `ASSERT` value checks: the check must hold at commit in rrflowKV, and the property type it would live on is in `rrflow-core`, which is at its line limit. It lands with the registry's move out of core (package 7), so rrflowQL never accepts a check that nothing enforces.

## Verification (Linux, local)

- `cargo check --workspace --all-targets --keep-going`: clean.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `cargo test -p rrflow-ql -p rrd-contract`: 336 passed, 0 failed; after the reference check, rrflowQL's refusal test covers 10 cases.
- After the reference check: `cargo test -p rrd-engine -p rrd-contract --no-fail-fast` 810 passed; `-p rrd-client -p rrd-server -p rrflow-core -p rrflow-kv` 490 passed; `-p rrflow-cli` 83 passed; 0 failed.
- `cargo test -p rrd-engine --no-fail-fast`: 603 passed, 0 failed, 11 ignored.
- `cargo test -p rrd-client -p rrd-server --no-fail-fast`: 77 passed, 0 failed.
- `cargo test -p rrflow-cli --no-fail-fast`: 83 passed, 0 failed, after the qualification fixture's public catalogue digest was updated.
- `cargo test -p rrflow-lab-qualification-storage`: 54 passed, 0 failed; goldens regenerated with `RRFLOW_UPDATE_STORAGE_GOLDENS=1`.
- `check_architecture`, `check_code_shape`, `check_capability_coverage`, `check_documentation`, `check_read_closure`, `check_selected_tests`, `check_workflow`, `build_execution_inventory --check`, `render_navigation --check`, and the `test_*` suites for architecture, code shape, read closure, selected tests, capability coverage, execution inventory and the standalone rrflowDB: OK.
- OpenAPI digest is now `f6ff6ee493a2d42074f2f726e08a823b8f94d35643d9ca94e4aa52a21aadb878`; the Python, Go, Java and .NET generated surfaces were regenerated. The Go generator looked for the retired path `crates/transport/rrd-contract` and could not run; it now finds `rrd/contract`.
- Correction to package 5: its commit changed the OpenAPI test's assertion from `rrflow_db` to `rrflow_kv`, and `rrflow_kv` is a real wire field, so that contract test failed. It was not run before that push. It is fixed here.
- Live RRD (fresh install, `rrflow serve`, HTTP only; script and output in the project folder `rrflow-audit/schema-20261208/`): the catalogue reads back as rrflowQL text; a wire `put_schema` adding `TABLE cites graph_relation FROM prompt TO prompt UNIQUE PAIR MAX OUT 3` commits; a model typo, an edge to a missing table and blank text are refused by name; an edge write on the new table commits and a second edge on the same pair is refused. Still wrong: `DROP TABLE prompt` with live rows is refused with "not registered in the catalogue", and `ASSERT` value checks do not parse.
- TypeScript SDK (after the owner's yes to install its locked packages, Dec 8): `pnpm install --frozen-lockfile`, `pnpm generate` regenerated `rrd-openapi.ts` and `endpoints.ts` (the old schema structs are gone from them); `pnpm generate:check`, `tsc --noEmit`, Biome and `pnpm test` (7 passed) clean; `check_generated_surfaces.py --check` passes. Node here is 22.23.5; `package.json` asks for 24.22 or later.
- On Node 24.23.0 (official nodejs.org build, checksum verified): `pnpm install --frozen-lockfile`, `generate:check`, `typecheck`, `lint`, `check` and `test` (7 passed) all pass.
- After the DROP refusal fix: `cargo test -p rrflow-kv` 129 passed, `-p rrflow-ql` 129 passed, `-p rrd-engine` 603 passed, 0 failed; clippy clean.
- Not run locally: the SDK conformance job, the installed-lifecycle and native jobs, macOS and Windows.
