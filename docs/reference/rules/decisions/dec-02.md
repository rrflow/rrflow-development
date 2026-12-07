# DEC-2: Parquet and Vortex in the product

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-02`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

Parquet and Vortex sit behind one rrflowCLD adapter, are managed from the UI and benchmarked; the winner is made native and the other stays a test reference.

## Evidence

Owner, 2026-12-03: "We want paraquet to be managed by the UI where we have vortex and paraquet we can test with so they should be using the same adapter" ([OD-EI:120](../../../roadmap/engine-identity-owner-direction-20261130.md)). Owner, 2026-12-05: "rrflowCLD paraquet/vortex interchangeable so we can determine the best one to absorb and make native" ([OD-SF:12](../../../roadmap/storage-features-owner-direction-20261205.md)). Older lines: "paraquet was only suppose to be used to test and compare" (11-19, [OD-EB:16](../../../roadmap/engine-baselines-owner-direction-20261119.md)) and "paraquet, vorttex, fjall need to be plugnplay modules for testing" (11-20, [OD-RM:21](../../../roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md)); they still govern the losing format. This also closes [OD-SF:33](../../../roadmap/storage-features-owner-direction-20261205.md) item 2. Departure to fix: the product build writes Parquet by default ([POAM-090](../../../poam/rrflow-1.0-alpha/poam-090.md)).
