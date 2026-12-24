# ADR-0010: Everything first-party lives in this repository

**Status:** active accepted architecture decision
**Coordinate:** `rrflow://rrflow-instance/data/decision/0010-first-party-code-lives-in-this-repository`
**Owner:** where the engine's and its bundled adapters' source, build inputs and release contents may come from
**Decision date:** 2026-12-24, the day it was written as a decision record; the rule itself is older and was carried in `AGENTS.md`

## Context

This requirement stood only in [`AGENTS.md`](../../AGENTS.md), which is an entry point and owns no rule. The [plan for that file](../plans/agents-md.md), which the owner approved on 2026-12-21 ("Go ahead as shown"), gives it a decision record so that `AGENTS.md` can link to it. When the paragraph was first written was not looked up.

## Decision

Word for word from `AGENTS.md`:

> All first-party code that implements the RRFlow engine or a bundled RRFlow
> adapter, plus its schemas, bootstrap templates, default configuration,
> installation logic, release assembly, verification, and recovery tooling, must
> live in this repository.
> Do not add a sibling-checkout dependency, escaping local path, undeclared
> generator, or install-time/runtime fetch. Locked third-party source
> dependencies are permitted build inputs. A Git submodule is a permitted pinned
> source input for a separately versioned component such as Connectome when
> `.gitmodules` declares it once with a credential-free `https://` URL that a
> clean clone and candidate CI can fetch, its committed gitlink pins the exact
> revision, and every CI checkout fetches submodules recursively; Cargo workspace
> members stay tracked in this repository. The signed default distribution must
> contain every linked binary and runtime asset needed to install, start,
> persist, recover, and verify RRFlow after the bundle has been acquired.
> Connectome, project databases, mesh services, providers, and other external
> systems remain optional public-contract integrations and cannot be required
> for default RRFlow readiness.

## What it rules out

- A dependency on a sibling checkout, or a local path that leaves the repository.
- A generator that is not declared, and a fetch at install time or at run time.
- A submodule that supplies engine or bundled-adapter source. A submodule is allowed only for a separately versioned component, declared once with a credential-free `https://` URL and pinned by its committed revision.
- A default distribution that needs anything fetched after the bundle to install, start, persist, recover or verify.

## Consequences

- `AGENTS.md` keeps one line and a link to this record once it is reorganized.
- Nothing about the rule changes with this record. A change to it is a change to this record, with its reason.
