# Engine refusals read as plain sentences

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/plain-service-refusals-20261209`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md), section 4; follows [rrflowQL ASSERT value checks](rrflowql-assert-value-checks-20261208.md), whose live run found the defect.

## Change brief

Baseline: `main` at `ab5c917bd`. Current behavior: `ServiceError`'s `Display` (`rrd/engine/src/engine/error.rs`) printed three variants as sentences and fell back to the Rust debug form for every other, so an HTTP refusal read `Query("record type prompt property \"score\" value -1 fails ASSERT >= 0")`.

Target: every variant prints as a plain sentence, the subject then the detail: `query: record type prompt property "score" value -1 fails ASSERT >= 0`, `storage conflict: runtime commit conflict: …`, `session not found`. The HTTP `code` already carries the error's kind; no wire shape changes.

Failure oracle: a refusal still reaches HTTP with a variant name and quoted payload; a client that classifies refusals by message no longer recognises one. Stop condition: a refusal's HTTP `code` or `retryable` would change (they do not; only `Display` changes).

Research decision: none. Trace and debugging decision: none.

## Traceability

| Was | Is |
|---|---|
| `impl Display for ServiceError`: `_ => write!(f, "{self:?}")` | a sentence for each of the 60 variants; enum payloads such as a reasoning-budget stop print as words (`step limit`) |
| `rrflow/cli/tests/support/sustained/workload.rs` classified refusals by the debug spelling (`StorageConflict("…")`) | the same closed grammar over the plain prefixes (`storage conflict: …`); every malformed-input case is kept |

## Verification (Linux, local)

- `cargo test -p rrflow-cli --no-fail-fast`: 83 passed, 0 failed.
- `cargo test -p rrd-engine --no-fail-fast`: library 534 passed, 1 failed, 11
  ignored on the first run. The failure was
  `engram_control::a_foreign_distribution_cannot_back_up_a_managed_instance`,
  which asserted the debug name `ProjectBindingMismatch`. It now asserts the
  sentence `project binding mismatch`; `cargo test -p rrd-engine --lib
  engram_control` passed 4 of 4. Every rrd-engine integration target passed.
- `cargo test -p rrd-server --no-fail-fast`: all targets passed.
- `cargo test -p rrd-client --no-fail-fast`: all targets passed, 1 ignored.
- `cargo test -p rrflow-lab-qualification-storage --no-fail-fast`: all targets
  passed.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets
  --locked -- -D warnings`: clean.
- `scripts/ci` checks `check_architecture`, `check_code_shape`,
  `check_documentation`, `check_generated_surfaces`, `check_workflow`,
  `check_capability_coverage`, `check_read_closure` and
  `check_selected_tests`: all passed.

## Live run

The ASSERT demo (seven refused writes through a live RRD over HTTP) was run
again on this branch's `rrflow` binary. Before this change each refusal's
`message` read `Query("record type prompt property ...")`. Now each reads, for
example:

```
HTTP 400: {"code": "invalid_argument", "message": "query: record type prompt property \"score\" value -1 fails ASSERT >= 0", "retryable": false}
```

Not changed: a parse refusal reads `query: query parse error at byte 56: ...`,
which repeats "query" because rrflowQL's own error text starts with it. That is
rrflowQL's message, left for its own change.

## Not run

The full workspace test suite was not run locally; candidate CI runs it.
