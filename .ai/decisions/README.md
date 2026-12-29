# RRFlow architecture decisions

**Status:** active architecture-decision index
**Coordinate:** `rrflow://rrflow-instance/data/decision-index/rrflow-decisions`
**Owner:** accepted and superseded architecture-decision discovery; linked from `docs/README.md`

Decision records explain why one architecture choice was accepted. They do not
replace the [system overview](../../docs/architecture/system-overview.md), redefine
current implementation status, or reorder the
[release roadmap](../../docs/roadmap/rrflow-1.0.md).

| Decision | Durable warp | Checkout record | State |
|---|---|---|---|
| One engine authority with explicit execution profiles | [`rrflow://rrflow-instance/data/decision/0001-single-engine-authority`](rrflow://rrflow-instance/data/decision/0001-single-engine-authority) | [`0001-single-engine-authority.md`](0001-single-engine-authority.md) | accepted |
| Adaptive reasoning with governed durable effects | [`rrflow://rrflow-instance/data/decision/0002-adaptive-reasoning-governed-effects`](rrflow://rrflow-instance/data/decision/0002-adaptive-reasoning-governed-effects) | [`0002-adaptive-reasoning-governed-effects.md`](0002-adaptive-reasoning-governed-effects.md) | accepted |
| Configurable engram organisation | [`rrflow://rrflow-instance/data/decision/0003-configurable-engram-organisation`](rrflow://rrflow-instance/data/decision/0003-configurable-engram-organisation) | [`0003-configurable-engram-organisation.md`](0003-configurable-engram-organisation.md) | accepted |
| Host hooks as alias stubs | [`rrflow://rrflow-instance/data/decision/0004-host-hooks-as-alias-stubs`](rrflow://rrflow-instance/data/decision/0004-host-hooks-as-alias-stubs) | [`0004-host-hooks-as-alias-stubs.md`](0004-host-hooks-as-alias-stubs.md) | accepted |
| The second brain lives in personal and org engrams | [`rrflow://rrflow-instance/data/decision/0005-second-brain-personal-and-org-engrams`](rrflow://rrflow-instance/data/decision/0005-second-brain-personal-and-org-engrams) | [`0005-second-brain-personal-and-org-engrams.md`](0005-second-brain-personal-and-org-engrams.md) | historical; superseded by ADR-0006 |
| Scoped policies and preferences | [`rrflow://rrflow-instance/data/decision/0006-scoped-policies-and-preferences`](rrflow://rrflow-instance/data/decision/0006-scoped-policies-and-preferences) | [`0006-scoped-policies-and-preferences.md`](0006-scoped-policies-and-preferences.md) | bounded numeric resolution and local user-source binding implemented; broader policies remain open |
| rrflowDB is PostgreSQL-compatible | [`rrflow://rrflow-instance/data/decision/0007-rrflowdb-postgresql-compatibility`](rrflow://rrflow-instance/data/decision/0007-rrflowdb-postgresql-compatibility) | [`0007-rrflowdb-postgresql-compatibility.md`](0007-rrflowdb-postgresql-compatibility.md) | accepted; not built |
| A project has a context store and an application database | [`rrflow://rrflow-instance/data/decision/0008-project-context-store-and-application-database`](rrflow://rrflow-instance/data/decision/0008-project-context-store-and-application-database) | [`0008-project-context-store-and-application-database.md`](0008-project-context-store-and-application-database.md) | accepted after research, 2026-12-21; not built |
| Agents write in branches, and a branch is merged | [`rrflow://rrflow-instance/data/decision/0009-agent-branches-and-merge`](rrflow://rrflow-instance/data/decision/0009-agent-branches-and-merge) | [`0009-agent-branches-and-merge.md`](0009-agent-branches-and-merge.md) | accepted; built for a stopped project from the command line |
| Everything first-party lives in this repository | [`rrflow://rrflow-instance/data/decision/0010-first-party-code-lives-in-this-repository`](rrflow://rrflow-instance/data/decision/0010-first-party-code-lives-in-this-repository) | [`0010-first-party-code-lives-in-this-repository.md`](0010-first-party-code-lives-in-this-repository.md) | accepted; carried from `AGENTS.md` on 2026-12-24 |
| Generated things have one owner | [`rrflow://rrflow-instance/data/decision/0011-generated-things-have-one-owner`](rrflow://rrflow-instance/data/decision/0011-generated-things-have-one-owner) | [`0011-generated-things-have-one-owner.md`](0011-generated-things-have-one-owner.md) | accepted; carried from `AGENTS.md` on 2026-12-24 |
| CI proves the end result | [`rrflow://rrflow-instance/data/decision/0012-ci-proves-the-end-result`](rrflow://rrflow-instance/data/decision/0012-ci-proves-the-end-result) | [`0012-ci-proves-the-end-result.md`](0012-ci-proves-the-end-result.md) | accepted 2026-12-26; the machine check and the real-project lane it calls for are not built |
| An adapter for an outside system is named for what it adapts and lives outside the product | [`rrflow://rrflow-instance/data/decision/0013-adapters-for-outside-systems`](rrflow://rrflow-instance/data/decision/0013-adapters-for-outside-systems) | [`0013-adapters-for-outside-systems.md`](0013-adapters-for-outside-systems.md) | accepted 2026-12-29; library adapters and the move of the Fjall baseline are not built |
