# DEC-6: One RRD per project, or one engine for many

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-06`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

One running RRD serves many projects: Global Catalog, then Namespace, then Project Keyspace, each project with its own isolated storage and handle, and access across projects blocked by default.

## Evidence

Owner, 2026-12-03: "we should have a namespace system where we have different project able to work off the running engine" ([OD-EI:170](../../../roadmap/engine-identity-owner-direction-20261130.md)). Older lines: 2026-10-17, one project, one engram, one RRD; 2026-11-14, two projects means "two instances of rrflowDB running 2 pure instances of rrflowDB rrflowKV etc", with the noise of one silenced for the other ([OD-EI:182-188](../../../roadmap/engine-identity-owner-direction-20261130.md)). The owner's answers of 12-03 and 12-04 settle the form, and the owner said of them on 12-04 "it truly has been stated in various forms as detailed as this" ([OD-EI:292](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-message-after-the-answers-2026-12-04-by-the-prompt-logs-clock)): "Global Catalog → Namespace → Project Keyspace" ([OD-EI:201](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-two-answers-2026-12-03)); "Serve multiple projects from the shared daemon, but give each Namespace::Project its own isolated storage directory and handle", with a dedicated process per project kept as a later option and cross-project access blocked by default ([OD-EI:317-321](../../../roadmap/engine-identity-owner-direction-20261130.md#the-owners-answers-to-the-three-open-questions-2026-12-04)). That keeps the isolation the 11-14 words ask for. The text of both answers was pasted, not typed, and is recorded as the owner's answer. Departures to fix: [README.md:24-25](../../../../README.md) and [README.md:258](../../../../README.md); [OD-EI:191](../../../roadmap/engine-identity-owner-direction-20261130.md) "asked, not decided" becomes answered; #563 marked namespaces rejected.
