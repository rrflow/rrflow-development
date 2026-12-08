# Rules taxonomy, the root architecture map and the accounts correction

**Status:** active change evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rules-taxonomy-and-architecture-map-20261207`
**Owner:** first increment of the rules rewrite the owner asked for on 2026-12-07, recorded in the [owner direction of 2026-12-07](../../../roadmap/access-and-query-owner-direction-20261207.md); the [rules index](../../../reference/rules/README.md) owns the format
**Starting revision:** branch `claude/project-thread-ta6k53` at `main` `a724c89b5`

## Why

- Owner, 2026-12-07: "I need all of my rules and constraints and todo" organized by "taxonomy clear provenance and separate files and folders", and `ARCHITECTURE.md` "organized by taxonomy" with "direct links the AI can warp to".
- Owner, 2026-12-07: "RRFLOW HAS FUCKING LOGIN AND PASSSOWRD/ACCOUNTS LIKE ANY OTHER AI ENGINE/PLATFORM WOULD I SPECIFICALLY SAID THIS AND GOT THE OPPOSITE DOCUMENTED". Three records said RRFlow does no auth.
- Owner, 2026-12-07: rrflowQL "is the unified, multi-modal query and execution language for the rrflow engine"; README line 41 called it "SQL-like".

## Change brief

- **Owning outcome and roadmap item:** repository knowledge; no gate item changes status. The accounts model has no gate item yet (see below).
- **Current behaviour:** no file maps each area of RRFlow to the owner's words and to the code; the owner's rules sit in long records mixed with AI prose; the owner's 2026-12-07 words are not in the repository; three AI-written lines say RRFlow does no auth.
- **Target behaviour:** a root `ARCHITECTURE.md` by taxonomy with a `path:line` and a link for every claim; a rules folder with a documented format and the ten answered decisions as one file each; a 2026-12-07 owner direction record with the owner's words verbatim; the three lines corrected; README line 41 corrected.
- **Scope:** documentation only. No engine crate, script, workflow or Connectome file changes.
- **Failure oracle:** `python3 scripts/ci/check_documentation.py` fails a record without Status, Coordinate or Owner, a record missing from its parent index, or a broken local link; `python3 scripts/knowledge/render_navigation.py --check` fails a stale generated index; `python3 scripts/ci/check_capability_coverage.py` fails a `missing` row without `closes_in`.
- **Placement:** the rules sit under `docs/reference/rules/`, inside the existing `reference` classification, so no new top-level documentation class is needed and the [development framework](../../../architecture/code-structure-and-conventions.md) is not extended. `ARCHITECTURE.md` sits at the repository root as the owner asked.
- **Research decision:** none outside the repository. The audit read the canon files, the owner direction records and the code at `a724c89b5`; each claim in `ARCHITECTURE.md` names its file and line.
- **Trace and debugging decision:** none; documentation.
- **Stop conditions:** a claim that cannot be tied to a file and line is left out; owner words known only outside the repository are not quoted as the owner's.

## Files read

`README.md`, `SPEC.md`, `AGENTS.md`, `architecture.toml`, every `docs/roadmap/*-owner-direction-*.md` record, `docs/architecture/code-structure-and-conventions.md` sections 1 and 3, `docs/operations/ci.md` (presubmit and gate sections), `scripts/ci/check_documentation.py`, `scripts/knowledge/render_navigation.py`, `scripts/knowledge/export.py` (classification table), `scripts/ci/check_capability_coverage.py`, `docs/reference/components/capability-coverage.json` and `.md`, and for the accounts audit `rrd/server/src/http/auth.rs`, `rrd/engine/src/engine/token_key.rs`, `rrd/engine/src/engine/security.rs`, `rrflow/security/src/model.rs` and `rrflow/security/src/repository.rs`. Not read: every other engine source file outside the areas `ARCHITECTURE.md` names.

## Changed paths

| Path | Change |
|---|---|
| `ARCHITECTURE.md` | new: the map, 107 areas plus ENG-43, each marked built to canon, departs, or AI-filled |
| `docs/reference/rules/README.md`, `schema.toml` | new: the taxonomy and the entry format |
| `docs/reference/rules/decisions/` | new: index and DEC-1 to DEC-10 |
| `docs/reference/README.md` | index row for the rules |
| `docs/roadmap/access-and-query-owner-direction-20261207.md` | new: the owner's 2026-12-07 words, mapped to records and to `main` |
| `docs/roadmap/README.md` | index row for it |
| `docs/reference/components/capability-coverage.json`, `.md` | `security.users` from `rejected` to `missing`; counts updated |
| `docs/evidence/change-journals/gate-c/capability-coverage-list-20261205.md` | its "RRFlow does no auth" line corrected, with a dated note |
| `docs/roadmap/agent-branches-time-travel-filtered-vectors-engineering-plan.md` | "the engine does no authentication" replaced |
| `README.md` | line 41: rrflowQL defined in the owner's words |

## Where "RRFlow does no auth" came from

| Line | Commit | Date | Author marker |
|---|---|---|---|
| `capability-coverage.json`, row `security.users` | `a9c64ca79`, pull request #563 | 2026-12-05 | Claude Opus 5.5 |
| `capability-coverage-list-20261205.md`, summary | `a9c64ca79`, pull request #563 | 2026-12-05 | Claude Opus 5.5 |
| `agent-branches-time-travel-filtered-vectors-engineering-plan.md`, binding rules | `ec9ce6481`, pull request #565 | 2026-12-05 | Claude Opus 5.5 |

None quotes the owner. `README.md` lines 103, 120 and 267 and `SPEC.md` line 94 have RRFlow authenticate and agree with the owner.

## Verification

| Command | Result |
|---|---|
| `python3 scripts/knowledge/render_navigation.py` | indexes regenerated |
| `python3 scripts/ci/check_documentation.py` | see the pull request's verification note |
| `python3 scripts/ci/check_capability_coverage.py` | the list matches its format and the code |

## Not done in this increment

- Vision, architecture, engine, process and quote entries are still summarized in `ARCHITECTURE.md`, not one file each.
- README line 24, its topology invariant and `docs/architecture/instance-topology.md` still say one RRD for each project, against the owner's answer of 2026-12-03; the `scope.namespaces` row is still `rejected`.
- No check fails when code departs from a rule; every entry says `Enforcement: none yet`.
- The accounts model (accounts with passwords and record users) has no POA&M entry or gate item yet.
