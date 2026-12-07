# DEC-5: rrflowCLD canonical or a copy

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-05`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

rrflowCLD is a cold tier of the one log, with data moving into it, not a second copy.

## Evidence

Owner, 11-16: "guided with rrflowLSM for to rrflow cld that takes the cold seek times and we move memories to accomodate the reality of the human mind" ([OD-SD:39](../../../roadmap/storage-and-devassist-owner-direction-20261116.md)). Canon: "RRFlow has one authoritative runtime change log" ([SPEC.md:11](../../../../SPEC.md#canonical-authority)). The "columnar copy first" reading came from a session that read three proposals the owner echoed back on 11-14 as acceptance; the owner rejected one of those three on 11-25 ([OD-ES:87](../../../roadmap/engine-structure-owner-direction-20261129.md#conflicts-only-the-owner-can-settle) item 5). Departure to fix: the [kernel contract](../../../roadmap/kernel-contract.md) records CLD as a copy.
