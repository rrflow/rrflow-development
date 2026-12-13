# Author and correct a schema in one session

**Status:** active package evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/schema-admission-journey`
**Owner:** [schema ownership, S0](../../../roadmap/connectome-conversion-engine-packages-engineering-plan.md#54-schema-9-rows)

Start at `0201e068f6524dcf271fedf29d29cc59d6450ece`, with Connectome
`d66a9446`. A user checks an invalid schema, corrects it in the same session,
saves it, and reads back the saved definition. At this revision the daemon opens a
transaction before binding schema statements. A rejected binding can consume
the session's last transaction slot. The schema authoring and rendering code
lives together inside the syntax parser's folder.

Give rrflowQL's schema authoring and catalogue rendering their own named
boundary. Bind the revision at the authorized transaction snapshot before
publishing a new lease. Preserve terminal replay and actual commit-time
data validation. Extend the owning query-transaction journey and exercise
Connectome against an installed engine. Stop for a changed wire format, a
storage-to-planner dependency or a change that weakens authorization.
S0's wider persisted model and commit ownership remain separate work.

## Implementation and traceability

[Engine PR 617](https://github.com/rrflow/rrflow-development/pull/617) continues the schema ownership package after engine PR 616 and Connectome PR 173. The engine gitlink advances from `630d1419` to `d66a9446` because the installed journey uses the Query Lab transaction control and the Parameters screen shipped across those revisions.

| Prior owner or failure | Implementation and evidence |
|---|---|
| `rrflow/ql/src/syntax/schema/apply.rs` constructed and printed the registry inside the parser | Moved its revision and reference rules into `rrflow/ql/src/schema.rs`, definitions into `schema/definition.rs`, and rendering into `schema/description.rs`. The existing round-trip cases still use the public QL operations. Schema query rows use the same renderer. |
| RRD persisted a lease before lowering schema edits and then read the latest schema | `rrd/engine/src/engine/query_transaction.rs` supplies the canonical intent to `transaction.rs`. RRD binds at the captured read stamp after authorization and before writing the lease. An open retry uses its original stamp. A terminal retry uses the stored outcome. The administrative and binding paths share the bounded schema read in `data.rs`. Existing begin diagnostics moved to `transaction/timing.rs`. |
| The existing transaction journey did not expose a leaked slot | In `rrd/engine/src/engine/tests/query_transaction.rs` the existing declaration journey now uses a one-slot session. An absent parameter must be refused, a conflicting data mutation must still be refused, and a corrected write must succeed and replay. No additional Rust test case. |
| Connectome's Parameters smoke suite supplied native replies in the browser | `scripts/dev/schema_journey.mjs` exercises the preview desktop and installed daemon together. Browser assertions inspect the engine's refusal, commit result and reloaded value. The engine-only case isolates the one-slot failure. The desktop uses its normal operator session and limits. |

The [review checklist](../../../roadmap/rrflow-1.0-execution/change-authoring.md#test-admission-checklist) is part of the existing change brief. The existing Rust lane owns the admission invariant. The native desktop journey runs on demand on Windows and adds zero candidate jobs. The public schema and persisted registry keep their representations. No storage library or external research was needed for this move. The generated workspace map, component and client references, owner direction, engineering plan and PR template were updated alongside the code.

## Verification

- The original admission order failed `cargo test --locked -p rrd-engine --lib declared_schema_commits_one_revision_and_constrains_its_own_program` at the corrected write with `Err(TransactionQuota)`. With the new order the same case passed. No existing assertion or grant was removed.
- `python scripts/dev/connectome_dev.py --check` built and staged the debug engine. The executable used in the final live run had SHA-256 `af5f0a78ee642b847389598deec00a3f70445c1853aa74fdb2ae0edf6211af65`.
- With `VITE_CONNECTOME_PREVIEW=true`, `pnpm exec tauri build --debug --no-bundle` built the preview in the Connectome checkout. From the engine root, `node scripts/dev/schema_journey.mjs connectome/src-tauri/target/debug/connectome.exe target/dev-loop/rrflow.exe` added and installed a fresh project. Query Lab refused `DROP PARAM absent`, committed `PARAM focus_limit VALUE 42`, and Parameters read 42 after a webview reload. The run reached readback in 19 seconds. Its three screenshots are in the local temporary directory printed by the driver. The first teardown expected a stopped row to offer Start within five seconds. That extra expectation failed after readback. The final driver uses the UI's Remove project action, which stops and forgets the owned scratch instance, and verifies the row disappears.
- `cargo fmt --all -- --check`, `python scripts/ci/check_code_shape.py`, `python scripts/ci/check_architecture.py` and `python scripts/knowledge/render_navigation.py --check` passed. The file-size and argument-count ratchets initially rejected the change. Moving begin diagnostics into their transaction subject and passing a typed query intent resolved both.
- The complete authoring and rendering functions, transaction program, administrative schema read, owning test and desktop driver were reviewed. The transaction coordinator was traced at begin, replay and commit. No whole-repository review, full product parity, crash-after-power-loss or performance qualification is claimed.

The first candidate documentation job rejected a journal status missing the required active or historical designation. The same error reproduced with `python scripts/ci/check_documentation.py`. The journal now declares active package evidence.

Gate F and S0 remain open. The persisted schema model still lives in core and the stored-data validation runs in KV. The remaining dependency work is owned by the S0 engineering plan. This package closes the reproduced admission defect. CI and the eventual landing revision are recorded by the pull request.
