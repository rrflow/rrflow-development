# Connectome runs on its native RRFlow client; the inherited SurrealDB client is gone

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/connectome-native-client-20261208`
**Owner:** [Owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

## Change brief

**Baseline:** engine `main` at `dbe300e`, with Connectome pinned at `b194c5b0`.

**Why:**
- The owner, 2026-12-07: "GET THE FUCKING SURREAL CODE AUTHORED AS RRFLOW GET IT HTE FUCK OUT OF CONNECTOME".
- Connectome pull request 136 did that and merged as `55230dea`. This change moves the engine's pin to it, as [the checkout contract](../../../reference/client/connectome.md#repository-checkout) asks: "a bounded RRFlow change advances the pin with its integration evidence".

**Current behaviour:** the engine pins Connectome at `b194c5b0`, which still carries `src/vendor/rrflow-client.ts`, the SurrealDB JavaScript client under the name `RRFlow`, its WebAssembly engine and parser, and 39 files that import them.

**Target:** the pin is `55230dea`, Connectome `main` with pull requests 131 to 136 merged.

**Failure oracle:** the development gate fails on the new pin, or the pinned tree still lists a SurrealDB dependency or importer.

**Stop conditions:** none reached.

**Research decision:** read Connectome's `docs/native-client-requirement.json` and `package.json` at `55230dea`, and its journal `docs/evidence/change-journals/native-rrd-client-2026-12-07.md`. No engine source was read for this change.

**Trace and debugging decision:** none.

## Verified for the record

**Connectome pull request 136**, merged as `55230dea` on 2026-12-08 after every CI job passed: the three native jobs, the frontend build and render smoke (44 tests), and the RRFlow SDK and RRD process integration run against a live RRD.

*What changed in Connectome between the two pins* (`git diff --shortstat b194c5b0 55230dea`): 391 files, 13,495 lines added, 27,492 removed. Pull requests 131 to 135 merged in that range as well.

*Removed by pull request 136:*
- the inherited client `src/vendor/rrflow-client.ts`;
- the SurrealDB engine compiled to WebAssembly and SurrealQL's WebAssembly parser;
- every SurrealDB package in `package.json` (a search of it for `surreal` now finds nothing);
- every importer of the inherited client.

*Connectome's own requirement record at `55230dea`:*
- inherited dependencies: 0 (was 4);
- inherited-client importers: 0 (was 39);
- inherited capabilities, 348 in all: 158 native, 53 partial, 24 with engine support and no native UI, 5 missing, 85 the engine cannot do, 23 not applicable. 167 are not yet native.

*Fixed during CI on pull request 136:*
- The render smoke tests named the old address label and expected the page to make no address check; both were updated.
- A live subscription ended when the engine refused a poll made during a session replacement. The subscription now retries when the bearer was refreshed meanwhile (`src-tauri/src/rrd/client/live.rs`). The race was found from `rrd/engine/src/engine/session/state.rs` and was not reproduced locally.

*Engine change:* the `connectome` gitlink, `b194c5b0` to `55230dea`. No engine code changed.

## Checks not run

- The engine's own suite was not run locally for a pointer move; the development gate runs it.
- The UI screens added in pull request 136 (call log, templates) have unit tests only, with no window capture.

## Left open

- The 85 capabilities the engine cannot do wait on engine packages: user accounts and access definitions, user-defined functions, stored parameters, schema definition, GraphQL, project lifecycle, whole-database export and import, and a build revision in the handshake.
- Map step 6 is done for the client, its WebAssembly engine, its parser and their dependencies. Views whose engine capability is missing keep their layout until that engine package lands (step 5).
