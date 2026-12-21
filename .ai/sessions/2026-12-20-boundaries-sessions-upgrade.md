# 2026-12-20: boundaries, plans, a recorded session, and upgrade

## Asked

- "GET MY EXISTING BOUNDARIES ALIGNED AND FILES AND FOLDERS NESTED TAXONOMY ALIGNED AND TRULY BUILT"
- "rename to DS and then create the knowledgepaths as CX"
- "get our internal UI for measurements properly planned out", then "you need to read the actual existing connectome code", and an extension so that sessions of an AI client are managed for the user.
- "Shouldnt we offer UI that gives the operator the capability to make the decision": a product choice is an operator setting, not a question for the owner.
- Workers "have their own local rrflow so they can write and then properly collapse together", learning from Turso.

## Changed

| Pull request | State | What | Files that matter |
|---|---|---|---|
| engine 628 | merged | Every `mod.rs` renamed to its module's file name | 18 files |
| engine 629 | merged | The cluster is rrflowDS, the knowledge paths rrflowCX | `rrflow/ds`, `rrflow/cx`, `architecture.toml` |
| engine 630, 631 | merged | rrflowDB is a crate again: the storage coordinator, archives and backups | `rrflow/db/src/`, `rrflow/kv/src/restore.rs` |
| engine 632, 633, 634 | merged | The measurement plan and the session plan; their open questions as operator settings | `docs/roadmap/engine-measurement-view-engineering-plan.md`, `client-session-extension-engineering-plan.md` |
| engine 635 | merged | An AI client's session is reported to the engine; the operator decides what is kept | `rrd/engine/src/engine/host_session.rs`, `rrflow/cli/src/installed/host_event.rs`, the contract and SDKs |
| engine 636 | merged | `rrflow upgrade` carries an installed project to a later executable | `rrd/engine/src/engine/installation/upgrade.rs`, `open.rs` |

## Proven

- 635 on the clone: six session events recorded during indexing (1.5 to 9.4 s each), 76 to 96 ms each when quiet; a prompt answered in 664 ms with 3,301 bytes of context.
- 636 on the clone: refused by the next build, planned, a wrong digest refused, applied; 1,595 files, three sessions and a prompt flight still there.

## Open

- Nothing of the measurement plan is built. Of the session plan, X1 and X2 are; no Sessions view exists.
- A build from before 636 still opens an upgraded project; no data migration exists.
- Framework packages 6 to 13.
