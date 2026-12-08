# DEC-1: What rrflowMX is

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-01`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

rrflowMX is the in-memory engine, at full parity with SurrealMX, durability included.

## Evidence

Owner, 2026-12-05: "we have rrflowMX in memory" ([OD-SF:12](../../../roadmap/storage-features-owner-direction-20261205.md)) and "rrflowMX is next and will ensure it has all of surrealMX" ([OD-SF:21](../../../roadmap/storage-features-owner-direction-20261205.md)). Older line, 11-25: "a memory and knowledge layer for AI agents" ([OD-ES:21](../../../roadmap/engine-structure-owner-direction-20261129.md)); the same 11-25 message named "rrflowDB Agent Memory" separately, so persistent agent memory is an rrflowDB capability that uses MX ([OD-ES:85](../../../roadmap/engine-structure-owner-direction-20261129.md#conflicts-only-the-owner-can-settle)). Follow-on: "all of surrealMX" includes its durability, so the MX durability rows in [capability-coverage.md:71](../../../reference/components/capability-coverage.md) get an owning gate instead of "unassigned", and the crate table's "volatile" wording is corrected.
