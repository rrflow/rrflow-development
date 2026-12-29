# RRFlow rules, constraints and todos

**Status:** active rules index
**Coordinate:** `rrflow://rrflow-instance/data/reference-index/rules`
**Owner:** the taxonomy and file format for the owner's rules, constraints and todos, one file per entry; the owner's quoted words in the [owner direction records](../../roadmap/README.md) govern every entry, and the [roadmap](../../roadmap/rrflow-1.0.md) keeps status authority

The owner asked on 2026-12-07 for "my constraints are properly being organized taxonomy clear provenance and separate files and folders", and for "all of my rules and constraints and todo" ([owner direction of 2026-12-07](../../roadmap/access-and-query-owner-direction-20261207.md)). This folder is that: one file per rule, each saying who wrote it, where it comes from and whether anything checks it. The root [ARCHITECTURE.md](../../../ARCHITECTURE.md) is the map that summarizes every entry and links here.

## Kinds

| Kind | Prefix | What it holds | Folder |
|---|---|---|---|
| Vision | VIS | what RRFlow is and is for | in [ARCHITECTURE.md section 1](../../../ARCHITECTURE.md#1-vision-vis) until it moves here |
| Architecture | ARC | components, their boundaries and what each may use | in [ARCHITECTURE.md section 2](../../../ARCHITECTURE.md#2-architecture-arc) until it moves here |
| Engine | ENG | engine behaviour: storage, transactions, query, security, cluster | in [ARCHITECTURE.md section 3](../../../ARCHITECTURE.md#3-engine-eng) until it moves here |
| Process | PRC | how work lands: branches, pull requests, gates, journals | in [ARCHITECTURE.md section 4](../../../ARCHITECTURE.md#4-process-prc) until it moves here |
| Answered decision | DEC | a question put to the owner, answered from the owner's own words | [decisions/](decisions/README.md) |
| Owner direction | QTE | one owner requirement with date and source, captured as [the session standard](../../operations/agent-sessions.md#owner-direction-is-recorded-not-remembered) says; an entry dated before 2026-12-29 may be verbatim | the [owner direction records](../../roadmap/README.md) until it moves here |
| Todo | POAM, gate item | open work | the [POA&M](../../poam/rrflow-1.0-alpha.md) and the [roadmap gates](../../roadmap/rrflow-1.0.md); entries here link to them and never copy their status |

## Entry format

Every entry is a Markdown file named for its identifier, such as `decisions/dec-07.md`. Its first twelve lines carry these fields, and [schema.toml](schema.toml) states each field's allowed values so a tool can parse and check them:

- **Status, Coordinate, Owner:** the fields every classified record in `docs/` carries.
- **Kind:** one of the kinds above.
- **Provenance:** `owner-quoted` (the entry rests on a recorded owner direction, linked; quoted only where the record is dated before 2026-12-29), `owner-approved` (an AI wrote it and the owner said yes to it in words that are recorded), `ai-authored` (an AI wrote it and no owner words back it), or `unknown`. A mixed entry says which part is which.
- **Enforcement:** the check that fails when code departs from the entry, or `none yet`.
- **Map entry:** the section of `ARCHITECTURE.md` that summarizes it.

The body has a **Statement**, the rule in one or two sentences, and **Evidence**, the owner's words, the code and the records it rests on, each with a link an agent can follow.

A rule that only an AI wrote is still listed, marked `ai-authored`, so it can be found and either confirmed by the owner or removed.
