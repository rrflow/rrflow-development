# DEC-7: Auth inside RRFlow, or upstream only

**Status:** active rule; answered from the owner's own words
**Coordinate:** `rrflow://rrflow-instance/data/reference/rules/decisions/dec-07`
**Owner:** this one answered decision; the owner's quoted words in the linked records govern it, and the [roadmap](../../../roadmap/rrflow-1.0.md) keeps status authority
**Kind:** decision
**Provenance:** owner-quoted
**Enforcement:** none yet; no check fails when code departs from it
**Map entry:** [ARCHITECTURE.md section 5](../../../../ARCHITECTURE.md#5-decisions-dec-each-answered-from-the-owners-own-words)

## Statement

RRFlow has its own logins, passwords and accounts, with record users, JWT access, system access with RBAC, and bearer access.

## Evidence

RRFlow has its own logins, passwords and accounts, with record users, JWT access, system access with RBAC, and bearer access. Owner, 2026-12-07 ([OD-AQ](../../../roadmap/access-and-query-owner-direction-20261207.md#the-owners-words)): "record users, JWT access, and  system access, RBAC, bearer access," and "RRFLOW HAS FUCKING LOGIN AND PASSSOWRD/ACCOUNTS LIKE ANY OTHER AI ENGINE/PLATFORM WOULD I SPECIFICALLY SAID THIS AND GOT THE OPPOSITE DOCUMENTED". An earlier, unpublished draft of the architecture map said "upstream only"; the owner says that recorded the opposite of what they said, and it is withdrawn. The engine's existing JWT, API keys, roles and sessions are audited against the model, not deleted (ENG-31). Nomen as shippin.cloud's shared login (`README.md:191-199`) is a separate product identity and does not replace RRFlow's accounts.
