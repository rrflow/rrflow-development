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
