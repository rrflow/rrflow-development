# PostgreSQL is what RRFlow deconstructs; only SurrealDB and Qdrant stay out by name

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/postgres-profile-owner-direction-20261202`

**Owner:** the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entries of 2026-12-02; [Gate H, H-08](../../../roadmap/rrflow-1.0/gate-h.md#h-08-postgresql-compatibility-packages) keeps the PostgreSQL profile's order and acceptance

**Starting revision:** `main` at `97bc9f9d7`.

## Why

Late on 2026-12-02 the owner wrote:

> but you understand we are suppose to have postgres deconstructed where we can even have it work as postgres optimized for AI and sql scripts while having it properly ACID, and the connectome needs to have no regression the engine needs to support the capabilities that need to be authored as rrflow and rewritten since surrealdb should only be compared and competitor

Earlier that night, about the Connectome packages still on local branches, the owner wrote:

> you have to get this pushed and merged that has to stop we are getting no where

`AGENTS.md` requires a durable direction to be written into the current owner-direction record, and every record it contradicts to be corrected in the same pull request.

## What was read

- The owner-direction record of 2026-11-30, whole.
- `AGENTS.md`: the paragraph on SurrealDB, Qdrant and PostgreSQL.
- The agent bootstrap, `docs/reference/agent-bootstrap.md`: the same paragraph.
- The framework, `docs/architecture/code-structure-and-conventions.md`: line 145.
- The [rrflowDB PostgreSQL core profile](../../../reference/protocol/postgresql.md): the product decision and the table of existing foundations.
- Gate H, H-08 to H-08c.
- POAM-011: its opening only.
- `architecture.toml` (`reference_products`) and `check_reference_products` in `scripts/ci/check_architecture.py`.

## Finding

- "Work as postgres optimized for AI and sql scripts" is already a written target: the PostgreSQL core profile (PostgreSQL 18 behaviour for the listed SQL over protocol 3.0), owned by H-08. None of H-08 is done.
- The three instruction records said of all three products, PostgreSQL included, that none of "their code, dependencies or names" enters RRFlow's code.
  - The owner's words of 2026-11-30 named only SurrealDB and Qdrant ("surrealdb, qdrant, these are not to be inside the codebase").
  - The check bans only those two names.
  - The PostgreSQL profile cannot be implemented without naming the protocol it serves.
  - The broader sentence was the agent's wording, and it contradicted H-08.
- H-08c's acceptance says "SERIALIZABLE requests are explicitly rejected". That is an agent-written scope limit, beside the owner's "its fully capabilities" (2026-11-30) and "properly ACID" (2026-12-02). It is asked, not changed.

## Change

- **The owner-direction record:**
  - the owner's two messages, quoted;
  - a table of each part against the records and `main`;
  - the record correction;
  - two open questions: where H-08 goes in the order of work, and whether H-08c implements SERIALIZABLE;
  - its product table's PostgreSQL row now names the profile;
  - its list of changed records gains a seventh change.
- **`AGENTS.md`, the agent bootstrap and the framework:**
  - SurrealDB and Qdrant: neither is a model, and none of their code, dependencies or names enters RRFlow's or Connectome's code.
  - PostgreSQL is what RRFlow deconstructs. Its capabilities are the transaction bar, and the PostgreSQL core profile (H-08) lets RRFlow work as PostgreSQL, optimized for AI and SQL scripts, properly ACID.
  - RRFlow authors that profile itself: no PostgreSQL code or dependency enters.
- This journal, and its line in the repository journal index.
- No code changes.

## Verification

- `python scripts/knowledge/render_navigation.py`
- `python scripts/ci/check_documentation.py`
- `python scripts/ci/check_architecture.py`
- `python scripts/ci/build_execution_inventory.py`, then the same with `--check`

Results are in the pull request.

## Not covered, and still open

- **Order.** Where H-08 goes against the order of work of 2026-12-02 (retire-by-kind next, then line and polygon geometry) is the owner's decision, and was asked.
- **SERIALIZABLE.** Whether H-08c implements it is the owner's decision, and was asked.
- **The profile's file table names crate paths from before the restructure** (`rrflow-core/src/runtime.rs` and others). It is corrected when H-08a starts, not here.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** none; H-08 keeps its scope and status.
