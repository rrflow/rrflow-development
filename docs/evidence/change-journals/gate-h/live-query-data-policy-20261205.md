# Live queries and live subscriptions apply the grant's data policy

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-h/live-query-data-policy-20261205`

**Owner:** H-03 live-query delivery and the query authorization boundary in [Gate H](../../../roadmap/rrflow-1.0/gate-h.md); repair of [POAM-097](../../../poam/rrflow-1.0-alpha/poam-097.md); increment I9 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `781f77b`.

## Why

- Owner, 2026-12-05: rrflowQL is to be "fully established to compete"; the coverage list named policy-aware live queries as increment I9, and the owner-direction record of 2026-11-30 lists a live query that applies the caller's data policy among the capabilities Connectome's converted views need.
- POAM-097 recorded that a live query ignores the grant's data policy and returns every row and field.

## Finding: the recorded impact was wrong

`poll_live_query` called `authorize`, which goes through `authorize_resource_without_data_policy`. That function refuses any grant that carries a data policy (`rrd/engine/src/engine/session/authorization.rs`, since `40a668243`, 2026-09-04, before POAM-097 was written). Subscriptions did the same through `authorize_session_policy`. Running the new closure test with the old call restored fails at the first poll with `PermissionDenied`. So a policy-restricted caller could not use live queries at all; nothing leaked. POAM-097 now carries a correction, and the owner-direction record's description of it is corrected.

## Files read

- `rrd/engine/src/engine/query.rs` (`execute_query_scoped`, `poll_live_query`, `poll_live_query_page`, `apply_query_policy`).
- `rrd/engine/src/engine/session/authorization.rs`, `rrd/engine/src/engine/security.rs` (`authorize_session_policy`, `compile_session_authorization`).
- `rrd/engine/src/engine/subscription.rs` (open, connect, delivery, acknowledgement, renewal, close; `stream_action`).
- `rrflow/ql/src/live.rs` (deltas compare whole projected rows, so a narrowed projection hides a change to a hidden field).
- `rrd/engine/src/engine/tests/subscription.rs`, `rrd/engine/src/engine/tests/security/policy.rs` (fixture patterns).

## Change brief

| | |
|---|---|
| Current behaviour | a live poll or live subscription whose grant has a data policy is refused |
| Target behaviour | the policy rewrites the live query exactly as a one-shot query: tenant and row predicates appended, projection narrowed to allowed fields, a filter, sort key or projection on a hidden field refused; a changefeed with a policy is still refused |
| Failure oracle | first page, later deltas, a hidden-field change, a row leaving the policy and a subscription delivery hold only admitted rows and fields; with the rewrite removed the tests fail with rows outside the policy |
| Stop conditions | no change for callers without a policy; no new authorization path beside `apply_query_policy` |

## Implementation

- `poll_live_query` authorizes with `authorize_resource`, which keeps the compiled authorization, and passes its data policy to `poll_live_query_page`.
- `poll_live_query_page` takes the policy and applies `apply_query_policy` after parsing, before the query reaches `rrflow_ql::poll_live_query`. Both the cursor snapshot and the head snapshot run the rewritten query, so a delta can never compare a policy-filtered row with an unfiltered one.
- `RrdEngine::session_data_policy` (`security.rs`) returns the policy a session's grant attaches to an action.
- Subscriptions call one `authorize_stream`: a changefeed keeps the refusal; a live query returns its policy and is checked against it at once, so a refused query fails at open. Delivery passes the policy to the page.

## Changed paths

- `rrd/engine/src/engine/query.rs`, `rrd/engine/src/engine/security.rs`, `rrd/engine/src/engine/subscription.rs`
- `rrd/engine/src/engine/tests/security.rs`, `rrd/engine/src/engine/tests/security/live_policy.rs`
- `docs/poam/rrflow-1.0-alpha/poam-097.md`, `docs/roadmap/engine-identity-owner-direction-20261130.md`
- `docs/reference/protocol/subscriptions.md`, `docs/reference/security/authority.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.json`

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib live_policy` | `a_live_poll_holds_only_the_rows_and_fields_its_policy_admits` and `a_live_subscription_takes_its_policy_and_a_changefeed_still_refuses_one` passed |
| Same, with the policy rewrite removed from `poll_live_query_page` | both failed: the first page held 3 rows, not 1 |
| `a_live_poll_holds_only_…` with the old `authorize` call restored | failed at the first poll with `PermissionDenied`: the finding above |
| `cargo test -p rrd-engine --lib` | 535 passed, 10 ignored |
| `cargo clippy -p rrd-engine --all-targets -- -D warnings` | no warnings |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py`, `cargo fmt --check` | all OK; `workspace_map.py` and `render_navigation.py` regenerated their outputs |

## Coverage after this step

Unchanged counts: 21 built, 15 partial, 18 missing, 2 rejected. `live.subscribe` and `security.row-field` stay partial with new proofs: there is no live statement in rrflowQL, and permissions cover reads only, with equality predicates.

## Not covered

- POAM-097 stays open in the ledger until this merges through a green gate.
- Write permissions and predicate expressions in a policy; a policy change mid-subscription re-evaluates both snapshots under the new policy, which is tested only implicitly.
