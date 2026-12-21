# Three decision records and the Turso research

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/decision-records-and-turso-20261221`

**Owner:** [the development framework](../../../architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary), section 4, package 18; the [owner direction of 2026-12-21](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)

**Starting revision:** the branch of pull request 643.

## Change brief

- **Outcome:** the owner, 2026-12-21: "my requirements that discussed architecture, that should be linking to clear named ADRs"; "we should have it clear that rrflowDB should have postgres compatibility"; "we clearly need to research how to gleam from turso"; "make it clear and obvious this is for building the project the postgres whatever is for serving the project".
- **Current behavior:** six decision records; the owner's architecture statements since 2026-11-30 only in one direction record; no research on Turso.
- **Target behavior:** a decision record, named for its subject, for each of the three requirements of that message, and a research record with a source for each statement.
- **Scope:** `docs/decisions/0007` to `0009` and their index; `docs/research/turso-capability-inventory.md` and its index row; four rows of the direction record; one sentence of the PostgreSQL contract; the framework's package 18.
- **Failure oracle:** a decision that states as accepted what the owner did not say. Each record separates the owner's words from what it proposes.
- **Research decision:** Turso's own pages, read by a delegated reader through a summarising fetcher on 2026-12-21. No source code read. The record's last section lists what was not verified.
- **Trace and debugging decision:** not applicable.
- **Stop conditions:** changing a status of the roadmap, a gate or the profile. None changed.

## What each record says is the owner's, and what is proposed

| Record | The owner's | Proposed by this record |
|---|---|---|
| ADR-0007 | rrflowDB is PostgreSQL-compatible; no other product's code | SQL as a second language in front of the one planner and execution; refusal of what the profile does not list; embedded as well as served |
| ADR-0008 | memories and notes are for building the project, the PostgreSQL surface for serving it, and the two are told apart | the names "building store" and "serving database"; separate access, backup and removal; two stores under one project |
| ADR-0009 | workers with stores of their own that collapse together; parallel sessions not restricted | nothing new: it records the rule and limits of pull requests 639 and 640 |

## Evidence

`check_documentation.py`, `render_navigation.py`: OK. `cargo test -p rrd-engine --test workspace_architecture`: see the pull request.

## Not done

- The owner has not read these records. ADR-0008's mechanism in particular is a proposal.
- The other architecture statements since 2026-11-30 (the component roles, the cold formats, the namespaces, the second brain) have no decision record.
- The research was not checked against Turso's source, and one page was read in part.
- No boundary links these decisions yet: no boundary has an entry point (package 15).
