# DEC-9: Isolation and durability defaults

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-09`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted; durable acknowledgement and the isolation levels are a technical choice by an AI session, marked in the text, and the latest-wins default awaits a repository quote
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

Properly ACID: concurrent writers, sequential as a configurable mode, time-transaction conflicts settled by a UI-configurable policy that defaults to latest-wins, and every PostgreSQL isolation level in the PostgreSQL profile.

## Evidence

Owner, 11-30: "This means concurrent writes, sequential configurable" ([OD-EI:13](../../../roadmap/engine-identity-owner-direction-20261130.md)). Owner, 12-02: "work as postgres optimized for AI and sql scripts while having it properly ACID" ([OD-EI:101](../../../roadmap/engine-identity-owner-direction-20261130.md)). The default for time-transaction conflicts, latest-wins with the policy configurable in the UI, comes from the owner's chat and is not yet quoted in a repository record; the next owner-direction record quotes it. Technical choice inside the answer: commits are durable before they are acknowledged, and the PostgreSQL profile offers every isolation level PostgreSQL does, SERIALIZABLE included. Departures to fix: one writer at a time ([OD-SD:59](../../../roadmap/storage-and-devassist-owner-direction-20261116.md)); [gate-h.md:155](../../../roadmap/rrflow-1.0/gate-h.md) H-08c rejects SERIALIZABLE, an AI-written limit ([OD-EI:108](../../../roadmap/engine-identity-owner-direction-20261130.md)).
