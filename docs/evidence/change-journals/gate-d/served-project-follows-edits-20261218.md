# A served project is learned while it is edited

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-d/served-project-follows-edits-20261218`

**Owner:** [POAM-105](../../../poam/rrflow-1.0-alpha/poam-105.md); [Gate D](../../../roadmap/rrflow-1.0/gate-d.md), D-02 to D-04; the [owner direction of 2026-12-17](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `fb19b938e`.

## Change brief

- **Outcome and roadmap item:** the installed product, serving this whole repository while it is edited, keeps what it knows of the code current; POAM-105 items 3, 4, 5 and 8.
- **Current behavior:** one edit while the project was parsed left its job paused for good, with nothing on the server's output. The installation's inventory gave up after 30 seconds on a first read of 3,911 files. Every look at the project read every file, 14 seconds here, and several looks in a row had to find nothing changed.
- **Target behavior:** an edit under a job replaces the job by its successor in the same pass; a look reads only what changed; the limits fit a real project; a project that is not being learned is said without being asked.
- **Scope:** `rrd/engine/src/engine/attunement/follow.rs`; `installation/inventory/digests.rs` (new), `scan.rs`, `proposal.rs`; the two install profiles and the default configuration; `rrd/server/src/http/server.rs`; `rrflow/cli/src/main.rs`; their tests.
- **Failure oracle:** an edit at some moment of a pass that is never learned; a remembered digest that differs from a full read.
- **Research decision:** none; the rule for trusting an unchanged file is the store's own `SourceObservation::predates`.
- **Trace and debugging decision:** `rrd_server::attunement_follow` is written at `warn` without `RRFLOW_TRACE`.
- **Stop conditions:** the fix needed the rule that a job accepts work only over the source its plan names to be loosened. It did not.

## What changed

1. The follower replaces a job the project was edited under, pending, running or abandoned, by its successor over the files as they are, and drives that. What was parsed is addressed by content, so only edited files are parsed again. The follower no longer pauses a job: a paused job is one a person paused.
2. A served engine remembers each file's digest beside its observation on disk and reads a file again only when that changed. A file modified within two seconds of being read is not remembered. The memory lives with the process.
3. A file that changes under a scan of a served project is a changed project, which is asked about again, not a project that is not the installed one.
4. The inventory may take 10 minutes (it was 30 seconds); a query may read 1,000,000 keys, the contract's own ceiling (it was 100,000).

## Evidence

| What | Result |
|---|---|
| `cargo test -p rrd-engine --lib edits_at_any_moment_of_a_pass_are_learned` | passes; fails on the code before at the first reading. Twelve edits in a row begin at every reading of the clock a pass makes |
| `a_served_project_is_read_again_only_where_it_changed` | the remembered answer equals a full read after an edit of the same size and a removal |
| The release build on a clone of this repository, no edits | all 1,595 files the grammars cover parsed; job succeeded |
| The same, one file edited each minute throughout | parsed all 1,595; of 24 edits, the 23 older than two minutes were found by name |
| The same, one file edited every 15 seconds | **never passes the inventory.** It no longer stops; it starts again each time |
| `cargo test -p rrd-engine --lib` | see the pull request |

## Not done

- A project edited more often than its inventory takes is still not learned. A step accepts its work only if nothing in the whole project changed since its plan; that has to hold for each file instead.
- POAM-105 items 1, 2, 7, 9 and 10.
- A power loss or a second engine process was not tried. Windows only.
