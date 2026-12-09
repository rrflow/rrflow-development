# DEC-8: Who owns schema, and what "schema" means

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-08`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted; the log and wire form is a technical choice by an AI session, marked in the text
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

rrflowQL owns schema. A schema is the user's minimum requirements and constraints, set globally and per project, with the project superseding.

## Evidence

Owner, 2026-12-07, answering which crate owns schema: "rrflowQL" ([OD-AQ](../../../roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)). Owner, 11-16: "these schemas it's literally just global+project preferences when variant official overwrite we default to project supersede" ([OD-SD:39](../../../roadmap/storage-and-devassist-owner-direction-20261116.md)). Owner, 11-20: "our schemas are minimum parameteres, requirements the constraints that the user has defined the schemas are behavioral" ([OD-RM:21](../../../roadmap/reference-modules-and-reasoning-fabric-owner-direction-20261120.md)). Owner, 12-04: "test our dedicated contraints DB globally and then per project and how we will weave them together" ([OD-EI:300](../../../roadmap/engine-identity-owner-direction-20261130.md)). Database constraints are part of this: rrflowQL fills the role of "constraints/graphing" (DEC-10). Technical choice already made by the schema thread: schema travels as rrflowQL text in the log and on the wire, citing [SPEC.md:13](../../../../SPEC.md#canonical-authority).
