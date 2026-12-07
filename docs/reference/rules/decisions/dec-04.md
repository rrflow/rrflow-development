# DEC-4: Linux-only pull-request lanes

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-04`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

Pull-request lanes cover Linux, ARM, Windows and macOS.

## Evidence

Owner, 11-18: "connectome and rrflow which need to support linux arm win macos" ([OD-ES:77](../../../roadmap/engine-structure-owner-direction-20261129.md)). The 11-14 approval of a light gate set its weight, not its platforms. Departure to fix: [CI operations](../../../operations/ci.md) runs Linux only; this lands in the approved CI-gates PR.
