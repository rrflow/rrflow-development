# rrflowQL's syntax builds without its executor

**Status:** active immutable change-journal evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/rrflowql-syntax-without-execution-20261209`
**Owner:** evidence for the `execution` feature of `rrflow-ql`

Since #570 the schema travels as rrflowQL text: a client reads
`DataSchema { revision, migration, statements }` and has to parse the
statements to show tables, fields and relations. The parser is
`rrflow_ql::parse_schema`, but the crate also carried the planner and
DataFusion, so a client such as Connectome could only use the grammar by
building the whole executor, or by writing a second parser.

## Evidence record

```text
gate/package and alpha outcome or prerequisite advanced: Gate H, H-04 (outward bindings): a client reads and writes the schema with the engine's own rrflowQL grammar; no checkbox or gate exit changes
starting revision/tree and pull request: development/main after pull request #583; branch claude/project-thread-icfle4; pull request recorded below
change brief (current -> target behavior, owner, exact scope, unchanged behavior, stop conditions): rrflow-ql always built its planner, executor, GraphQL adapter, index catalogue and DataFusion -> a default feature `execution` holds them; with `default-features = false` the crate is the syntax (parse, parse_schema, schema_text, the AST and the schema checks), bm25 analysis and the error type, over rrflow-core and rrflow-kv. Scope: rrflow/ql/Cargo.toml (feature and optional dependencies), rrflow/ql/src/lib.rs (cfg on the execution modules and their re-exports), rrflow/ql/src/error.rs (cfg on the rrflow-arrow conversion). Unchanged: every default build, the engine, the contract, every behavior. Stop if the syntax module needs DataFusion or the planner.
files and symbols read in full: rrflow/ql/Cargo.toml, rrflow/ql/src/lib.rs, rrflow/ql/src/error.rs; sections read: rrflow/ql/src/syntax.rs (imports), rrflow/ql/src/syntax/schema.rs and schema/checks.rs (imports; checks.rs uses rrflow_kv::value_pattern and value_order), rrflow/ql/src/bm25.rs (imports; rrflow_kv::lexical), rrflow/kv/Cargo.toml (no DataFusion), docs evidence for #570 (schema-as-rrflowql-text-20261208).
implementation/evidence paths created, changed, moved, or deleted: changed rrflow/ql/Cargo.toml, rrflow/ql/src/lib.rs, rrflow/ql/src/error.rs; created this journal; regenerated navigation indexes.
research decision and primary-source/adaptation record: none needed.
trace/resource/debug decision (add/preserve/not applicable, with reason): not applicable; no runtime path changes.
first-failure or characterization oracle and result: `cargo check -p rrflow-ql --no-default-features` first failed with four errors: syntax and bm25 use rrflow-kv. rrflow-kv stays a required dependency (it has no DataFusion); the check then passed. `cargo tree -p rrflow-ql --no-default-features -e normal --depth 1` lists rrflow-core, rrflow-kv, serde, serde_json, unicode-normalization.
acceptance commands and exact results: `cargo check -p rrflow-ql --no-default-features` — finished, no warnings; `cargo clippy -p rrflow-ql --no-default-features -- -D warnings` — clean; `cargo check -p rrflow-ql` — finished; `python3 scripts/ci/check_architecture.py` — OK.
surfaced failures and corrections: the rrflow-kv errors above.
checks not run and reason: the full workspace suite; candidate CI runs it with default features. No CI lane builds rrflow-ql without default features (the workflows are locked); Connectome's build, which uses the syntax-only crate, is its consumer check.
remaining known errors and owner: a syntax-only build still compiles rrflow-kv, and through it rrflow-lsm, rrflow-mx and rrflow-tx, for two value checks and the lexical analyzer.
full-file reread and diff review: complete.
change checklist: complete — default builds unchanged; syntax-only build checked and linted; journal and indexes updated
roadmap/POA&M status change, or explicit none: none
pull request, CI run, and merge evidence: recorded on the pull request for branch claude/project-thread-icfle4
```

## Links

- [RRFlow 1.0 roadmap](../../../roadmap/rrflow-1.0.md)
- [Connectome client contract](../../../reference/client/connectome.md)
