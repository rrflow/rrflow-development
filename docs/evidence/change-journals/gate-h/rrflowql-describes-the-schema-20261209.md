# rrflowQL describes the schema from inside the language

**Status:** active immutable change-journal evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/rrflowql-describes-the-schema-20261209`
**Owner:** evidence for the `schema:` source family of rrflowQL

Since #570 the schema travels as rrflowQL text. A client that shows tables,
fields and relations had to parse that text with `rrflow_ql::parse_schema`,
which links rrflow-ql, rrflow-core and, through rrflow-kv, the storage crates.
Connectome's dependency rule (`scripts/dependency-authority.mjs` in
rrflow/connectome-development) lets it link only `rrd-client` and
`rrd-contract`, and a second parser in the client is not allowed. The
capability list had the matching gap: `lang.introspection`, "Describe the
schema from inside the language" (SurrealQL `INFO`), was missing.

## Evidence record

```text
gate/package and alpha outcome or prerequisite advanced: Gate H, H-04 (outward bindings): a client reads the schema's tables, domains and categories as query rows through the public query operation, with no parser of its own; rrflowQL capability lang.introspection moves from missing to partial. No checkbox or gate exit changes.
starting revision/tree and pull request: development/main 3474d5b6bc782e74c9ca1c224fbcc1e243cb6199 (after #586); branch claude/project-thread-icfle4; pull request recorded below
change brief (current -> target behavior, owner, exact scope, unchanged behavior, stop conditions): no query could describe the schema -> `FROM schema:table|domain|category AT VALID t KNOWN c` returns one row per table, domain or category of the newest schema at cursor c, through the stamped pipeline (binding, plan, budgets, WHERE, ORDER BY, PROJECT). Owner: rrflow-ql. Scope: Source::Schema and SchemaSection (syntax/ast.rs, syntax/parser.rs, syntax/schema.rs), the schema source's watermark and versioned read (catalog.rs), its typed columns (plan/fields.rs), its rows (execute/rows.rs, execute/rows/schema.rs), each part's own statement text (syntax/schema/apply.rs described_statements), GraphQL does not lower it (graphql/lowering.rs), it is not an index source (index/types.rs), ResultIdentityFamily::Schema (rrflow-core result_identity.rs), its trace attribute (rrd-engine runtime/query/attributes.rs). Unchanged: every other source, the contract and OpenAPI (rows already carry maps and lists), the schema's wire form (rrflowQL text). Stop if describing the schema needs a new contract type or a second parser.
files and symbols read in full: rrflow/ql/src/pipeline.rs, rrflow/ql/src/syntax/parse.rs (parse_transaction_program, parse), rrflow/ql/src/syntax/schema/apply.rs (schema_revision, parse_schema, schema_text, statements); sections read: rrflow/ql/src/syntax/ast.rs (Query, Source, canonical), syntax/parser.rs (query, source), catalog.rs (SourceWatermarks, for_source_at, version sources), plan/binding.rs (prepare_binding: every read needs a visible schema), plan/fields.rs (fields_for_source), execute/run.rs, execute/rows.rs (rows_for_source), index/types.rs (IndexDefinition::validate), graphql/lowering.rs (source_coordinate), rrflow/core/src/result_identity.rs, rrflow/core/src/schema/organisation.rs (domain_of_kind), schema/types.rs (table and model definitions), rrd/engine/src/engine/query.rs (execute_query), rrd/contract/src/query.rs (QueryValue, QueryRowSnapshot), docs/reference/query/multi-model.md, docs/reference/components/capability-coverage.json and .md, ARCHITECTURE.md DEC-8.
implementation/evidence paths created, changed, moved, or deleted: created rrflow/ql/src/execute/rows/schema.rs, rrflow/ql/tests/query/schema_description.rs, this journal; changed the files named in scope, rrflow/ql/tests/query.rs (module), docs/reference/query/multi-model.md (Describing the schema), docs/reference/components/capability-coverage.json (lang.introspection partial with proof) and .md (counts: 21 built, 18 partial, 16 missing, 1 rejected); regenerated navigation indexes.
research decision and primary-source/adaptation record: SurrealQL's INFO statement is the reference capability named by the coverage row; no code or syntax adapted. rrflowQL's own form is a source family, so the description is read, filtered and projected like any other rows.
trace/resource/debug decision (add/preserve/not applicable, with reason): add: the query trace names the source as ("schema", section); the read uses the existing schema versioned source and query budgets.
first-failure or characterization oracle and result: tests in rrflow/ql/tests/query/schema_description.rs. First run: 1 of 3 passed. `properties` came back empty because a record table's fields live in its record definition, not the table entry; `properties` now holds every declared field whichever model holds it. An empty engram is refused with "no schema was visible", as every read of it is; the test now asserts that refusal.
acceptance commands and exact results: `cargo test -p rrflow-ql` — every target passes (query: 49 passed, syntax_golden 1, syntax_parser 22, the rest unchanged); `cargo test -p rrflow-ql --test query schema_description` — 4 passed; `cargo clippy -p rrflow-ql -p rrflow-core -p rrd-engine --all-targets --locked -- -D warnings` — clean; `cargo fmt --all -- --check` — clean; `python3 scripts/ci/check_capability_coverage.py` — OK; `check_code_shape.py` — OK; `check_architecture.py` — OK; `check_generated_surfaces.py` — 88 operations, OpenAPI unchanged. Over a live RRD: Connectome's live tests read the designer's tables through this query (recorded in Connectome's journal).
surfaced failures and corrections: the empty `properties` above; syntax/ast.rs went over the 800-line limit, so SchemaSection lives in syntax/schema.rs.
checks not run and reason: the full workspace suite (candidate CI runs it); `check_documentation.py` needs a non-shallow checkout for its POA&M history step.
remaining known errors and owner: `SHOW CHANGES` (a change feed) is not built, so lang.introspection stays partial. The `execution` feature added in #584 for a syntax-only client build has no consumer once Connectome reads the schema through this query.
full-file reread and diff review: complete.
change checklist: complete — source family, rows, fields, identity, index refusal, tests, reference docs, coverage list and journal
roadmap/POA&M status change, or explicit none: none
pull request, CI run, and merge evidence: recorded on the pull request for branch claude/project-thread-icfle4
```

## Links

- [Multi-model query reference](../../../reference/query/multi-model.md#describing-the-schema)
- [Capability coverage](../../../reference/components/capability-coverage.md)
- [RRFlow 1.0 roadmap](../../../roadmap/rrflow-1.0.md)
