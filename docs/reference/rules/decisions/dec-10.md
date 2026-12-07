# DEC-10: rrflowQL: SQL, its own language, or both

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-10`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

rrflowQL is RRFlow's own multi-model language in SurrealQL's role, compiled to native Rust over Arrow DataFusion with a fast path and a slow path; PostgreSQL SQL is the separate H-08 profile.

## Evidence

rrflowQL is RRFlow's own language in SurrealQL's role; PostgreSQL SQL is the separate H-08 profile. Owner, 2026-12-07 ([OD-AQ](../../../roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "rrflowQL is the unified, multi-modal query and execution language for the rrflow engine (rrflowDB, rrflowKV, rrflowLSM, rrflowCLS, and rrflowMX), designed to deliver every capability of SurrealQL while compiling directly into native Rust execution paths over Apache Arrow DataFusion"; and "rrflowQL must implement a Fast-Path / Slow-Path Execution Split" (ENG-20, ENG-43). Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be" (quoted in [the nearest-neighbour journal](../../../evidence/change-journals/gate-f/nearest-in-rrflowql-20261205.md)). Owner, 12-02: "work as postgres optimized for AI and sql scripts" ([OD-EI:101](../../../roadmap/engine-identity-owner-direction-20261130.md)). [README.md:41](../../../../README.md) called rrflowQL "relational, SQL-like" and was corrected on 2026-12-07.
