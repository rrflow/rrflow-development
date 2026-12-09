# rrflowQL ASSERT pattern checks, held at commit

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflowql-assert-pattern-checks-20261209`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md), section 4 (package 6); [owner direction of 2026-11-24 to 2026-11-29](../../../roadmap/engine-structure-owner-direction-20261129.md); follows [rrflowQL ASSERT value checks](rrflowql-assert-value-checks-20261208.md).

## Change brief

Baseline: `main` at `ab5c917bd` (PR #578 merged). Current behavior: a field takes `ASSERT` range, allowed-value and length checks; it cannot require a string to fit a pattern, so `code string ASSERT code MATCHES "^[A-Z]{3}-\\d+$"` does not parse.

Target: `name MATCHES "pattern"` on string and digest fields, joined with the other checks by `AND`. The pattern is a regular expression found anywhere in the value; `^` and `$` anchor it. rrflowQL refuses a pattern that does not compile when the schema is written; rrflowKV refuses a commit whose value does not match, naming the pattern; a revision that tightens a pattern is checked against current rows.

Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be". Owner, 2026-12-07: "STOP FUCKING PROMISINMG AND BUILD THE FUCKING CODE".

Failure oracle: a non-matching value commits, or a matching one is refused; a pattern that does not compile is accepted; a catalogue with a pattern does not read back as itself. Stop condition: the encoding of catalogues without patterns changes (it does not; the new check is tag 7, written only when present).

Research decision: the `regex` crate, already locked in `Cargo.lock` at 1.13.1, now a direct dependency of `rrflow-kv`. It matches in linear time, so a pattern cannot make a commit run for exponential time. Each pattern is limited to 1024 bytes and 1 MiB of compiled program (`rrflow/kv/src/value_pattern.rs`). Trace and debugging decision: none; no trace target changes.

## Traceability

| Was | Is |
|---|---|
| `RuntimeValueCheck` order, set and length checks | adds `Matches(String)` (`rrflow/core/src/schema/types.rs`), encoded as tag 7 (`runtime/encoding.rs`) |
| No pattern in rrflowQL | `rrflow/ql/src/syntax/schema/checks.rs` parses and prints `MATCHES "..."` and refuses a pattern on other field types or one that does not compile |
| No pattern at commit | `rrflow/kv/src/access/semantic_commit/value_check.rs` checks it through `rrflow/kv/src/value_pattern.rs`, the one owner of pattern compilation and its limits |

## Verification (Linux, local)

- `cargo test -p rrflow-core -p rrflow-kv -p rrflow-ql -p rrflow-vector --no-fail-fast`: 650 passed, 0 failed. After the pattern error became a type: `cargo test -p rrflow-kv --lib value_pattern` 2 passed and `cargo test -p rrflow-ql --lib schema` 5 passed.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets --locked -- -D warnings`: clean.
- `scripts/ci` checks `check_architecture`, `check_code_shape`, `check_documentation`, `check_generated_surfaces`, `check_workflow`, `check_capability_coverage`, `check_read_closure`, `check_selected_tests`: all passed, after regenerating the workspace map and replacing a `Result<_, String>` with `PatternError`.

## Live run

A fresh install served by RRD, driven only over HTTP (`/v1/query/transactions`). The table declared `code string ASSERT code MATCHES "^[A-Z]{3}-\\d+$"` and `email string ASSERT email MATCHES "@" AND email LENGTH <= 40`.

- Committed: `ABC-123` with `ada@example.org`; `XYZ-9` with `b@c.io`.
- Refused, naming the pattern: `abc-123`, `ABC-12x`, `ada.example.org`.
- Refused: tightening the pattern to `\d{4}$` while rows hold `ABC-123`.
- Refused when written: the pattern `(` ("unclosed group") and `MATCHES` on an integer field.
- The catalogue reads back as rrflowQL text with both patterns.

The refusals on this branch still print as `Query("...")`; PR #579 makes them plain sentences.

## Not run

The full workspace suite, SDK conformance, macOS and Windows were not run locally; candidate CI runs them.

Not built: a check that compares one field with another, or any other expression. ASSERT in SurrealQL takes any expression, so the `schema.value-checks` row stays partial.
