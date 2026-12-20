# A host's hook reports a session event, and the operator decides what is kept

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-i/host-event-submit-20261220`

**Owner:** the [client session extension plan](../../../roadmap/client-session-extension-engineering-plan.md), packages X1 and X2; Gate I, I-01 and I-04 in the [roadmap](../../../roadmap/rrflow-1.0.md), neither closed by this; [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md) items 7, 20, 21 and 22; the [owner direction of 2026-12-20](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built)

**Starting revision:** `main` at the merge of pull request 634.

## Change brief

- **Outcome:** an AI client's session reaches the engine through one operation, and the operator, not the caller, decides what is kept of it and how much the engine adds to a prompt.
- **Current behavior:** no host event existed. A prompt could be recorded only by a caller that built a prompt flight itself.
- **Target behavior:** `host-event-submit` takes one event of one session; two settings govern it; `rrflow host-event` is the stateless translator a hook runs.
- **Scope:** `rrd/contract/src/host_event.rs` (new), `scoped_configuration.rs`, `audit.rs`, the catalogue, OpenAPI and operation reference; `rrd/engine/src/engine/host_session.rs` (new), `flight/launch.rs`, `scoped_configuration/resolution.rs`, `invocation.rs`; `rrd/server` route and handler; `rrd/client` call; `rrflow/cli/src/installed/host_event.rs` (new) and the command; the generated surfaces.
- **Failure oracle:** text kept under the default; an event written twice by a retried hook; context larger than the budget; a call that fails while the project is indexed.
- **Research decision:** the client's hook inputs and limits were read from its documentation on 2026-12-20 by a delegated reader ([plan, section 3](../../../roadmap/client-session-extension-engineering-plan.md#3-what-the-client-allows)). The field names the translator reads (`hook_event_name`, `session_id`, `prompt`, `source`, `tool_name`, `last_assistant_message`, `trigger`, `reason`) were not confirmed against a live client.
- **Trace and debugging decision:** none added.
- **Stop conditions:** a hook that would need logic of its own. None does: the translator maps fields and prints the answer.

## What it does

1. **One operation, keyed.** `host-event-submit` (`POST /v1/host-events`, its own permission `host_event_submit`) takes a session started, a prompt submitted, a tool used, a turn ended, a compaction requested or a session ended. The caller names each attempt with an idempotency key; a repeat is answered from what the first call recorded.
2. **Two settings, the operator's.** `host_session_recording` is 0 nothing, 1 that the event happened with the size and digest of any text, 2 the text too. `host_session_context_bytes` is the most the engine may add to one prompt, up to 65,536. Both are scoped configuration: previewed, applied as a revision, and dated. With no preference the engine keeps 1 and allows 4,096 bytes.
3. **Records.** A session is one `rrflow-host-session` record; each event one `rrflow-host-event` record naming it. A prompt whose text may be kept becomes a prompt flight, so Connectome's Flights and Traces views show it.
4. **The answer.** For a submitted prompt, the context the engine assembled for it as text, whole lines only, inside the budget. Reading the prompt to answer it keeps nothing. The engine's own session records are never part of it.
5. **The translator.** `rrflow host-event --project . --host claude-code` reads the host's event from standard input, calls the operation on the engine serving the project with the installed operator credential, and prints `hookSpecificOutput.additionalContext` when there is context. One attempt of up to 25 seconds.

## Faults found while building it

| Found by | Fault | Repair |
|---|---|---|
| reviewing every changed file, as the owner asked | a doc comment on the two new setting variants changed the generated schema of the settings map from named keys to any key in every SDK; one generated file lost 3,700 lines | the variants carry no doc comment; the regenerated files are additive |
| a test | the session's own records came back as context for the next prompt | the answer leaves them out |
| a test | a retried hook was refused: its flight was launched again at the later time | a retry is looked for before anything is launched |
| the installed build on a clone of this repository, while indexing | three of six events and a prompt flight lost the cursor race in all attempts; one call was retried by the client after 5 seconds and met itself | the writer slot is taken before the state is read, in the host event and in the flight launch; the translator makes one long attempt |
| the same run | a new build cannot serve what an earlier build installed | not repaired: POAM-105 item 20 |

## Evidence

| What | Result |
|---|---|
| `cargo test -p rrd-engine --lib host_session` | 4 passed: metadata by default and a retried hook; the setting turning content on and recording off; context inside the budget and equal to the flight's; a budget of zero |
| The release build serving a clone of this repository, while it was indexed | all six events recorded; 1.5 to 9.4 seconds each; the prompt answered with 3,295 bytes of context |
| The same, indexed (1,595 files) and quiet | 76 to 96 ms an event; the prompt 664 ms, answered with 3,301 bytes naming `rrd/engine/src/engine/attunement/follow.rs` for a question about the follower |
| The same, after the operator's setting was applied as revision 1 | the prompt's text kept, and its flight named on the event |
| `cargo test -p rrd-engine --lib --tests` | 11 test programs. The library suite passed 561 of 561 twice. In one earlier run of the same code `persisted_legacy_inventory_reopens_and_eligible_replan_publishes_source_file` failed once; it passed three times alone and in both later full runs, and its message was not captured |
| `cargo test -p rrd-contract`, `-p rrd-server -p rrflow-cli`, `-p rrd-client --tests`, `-p rrflow-kv -p rrflow-db` | passed |
| clippy `-D warnings`, the seven repository checks and the CI policy check | clean |

## Not done

- The plugin: `hooks/hooks.json`, `.mcp.json` and a marketplace entry. The framework's repository layout has no place for it; that is extended first.
- A host binding record that the stubs are generated from (ADR-0004), and install or removal of stubs by `rrflow` (I-06).
- A title for the session, compaction instructions, and context at session start: the answer carries context for a prompt only.
- A turn becoming memory (X3); the turn's last message is recorded when content is on and nothing is derived from it.
- Controls for the two settings and a Sessions view in Connectome; they need this engine change merged and pinned.
- Linux and macOS were not run locally.
- The one intermittent failure above is not explained. It is a test of reopening a source inventory and replanning, which this change does not touch; whether it failed before this change is not known.
