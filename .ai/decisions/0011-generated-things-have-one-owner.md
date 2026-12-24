# ADR-0011: Generated things have one owner

**Status:** active accepted architecture decision
**Coordinate:** `rrflow://rrflow-instance/data/decision/0011-generated-things-have-one-owner`
**Owner:** which record or catalogue is the source of a generated surface, and what a generated file may never become
**Decision date:** 2026-12-24, the day it was written as a decision record; the rule itself is older and was carried in `AGENTS.md`

## Context

This requirement stood only in [`AGENTS.md`](../../AGENTS.md), which is an entry point and owns no rule. The [plan for that file](../plans/agents-md.md), which the owner approved on 2026-12-21 ("Go ahead as shown"), gives it a decision record so that `AGENTS.md` can link to it. When the paragraph was first written was not looked up.

## Decision

Word for word from `AGENTS.md`:

> The framework must generate mechanical projections from one owner. Executable
> operation and capability catalogues drive dispatch, OpenAPI, internal client
> bindings, language SDK operations/models, reference projections, and shared
> conformance. Coordinated documentation and its ordinary links drive indexes,
> warp discovery, and relationship projections. Git drives file/digest
> inventory. Generated output is replaceable discovery or acceleration; it cannot
> become another semantic, planning, lifecycle, or status authority.

## What it rules out

- A generated file edited by hand, or kept when its owner no longer produces it.
- A generated index, client, model or map used as the source of meaning, of a plan, of lifecycle state or of status.
- Two owners for one generated surface.

## Consequences

- `AGENTS.md` keeps one line and a link to this record once it is reorganized.
- Nothing about the rule changes with this record. A change to it is a change to this record, with its reason.
