# RRFlow architecture decisions

**Status:** active architecture-decision index
**Coordinate:** `rrflow://rrflow-instance/data/decision-index/rrflow-decisions`
**Owner:** accepted and superseded architecture-decision discovery; linked from `docs/README.md`

Decision records explain why one architecture choice was accepted. They do not
replace the [system overview](../architecture/system-overview.md), redefine
current implementation status, or reorder the
[release roadmap](../roadmap/rrflow-1.0.md).

| Decision | Durable warp | Checkout record | State |
|---|---|---|---|
| One engine authority with explicit execution profiles | [`rrflow://rrflow-instance/data/decision/0001-single-engine-authority`](rrflow://rrflow-instance/data/decision/0001-single-engine-authority) | [`0001-single-engine-authority.md`](0001-single-engine-authority.md) | accepted |
| Adaptive reasoning with governed durable effects | [`rrflow://rrflow-instance/data/decision/0002-adaptive-reasoning-governed-effects`](rrflow://rrflow-instance/data/decision/0002-adaptive-reasoning-governed-effects) | [`0002-adaptive-reasoning-governed-effects.md`](0002-adaptive-reasoning-governed-effects.md) | accepted |
| Configurable engram organisation | [`rrflow://rrflow-instance/data/decision/0003-configurable-engram-organisation`](rrflow://rrflow-instance/data/decision/0003-configurable-engram-organisation) | [`0003-configurable-engram-organisation.md`](0003-configurable-engram-organisation.md) | accepted |
| Host hooks as alias stubs | [`rrflow://rrflow-instance/data/decision/0004-host-hooks-as-alias-stubs`](rrflow://rrflow-instance/data/decision/0004-host-hooks-as-alias-stubs) | [`0004-host-hooks-as-alias-stubs.md`](0004-host-hooks-as-alias-stubs.md) | accepted |
| The second brain lives in personal and org engrams | [`rrflow://rrflow-instance/data/decision/0005-second-brain-personal-and-org-engrams`](rrflow://rrflow-instance/data/decision/0005-second-brain-personal-and-org-engrams) | [`0005-second-brain-personal-and-org-engrams.md`](0005-second-brain-personal-and-org-engrams.md) | historical; superseded by ADR-0006 |
| Scoped policies and preferences | [`rrflow://rrflow-instance/data/decision/0006-scoped-policies-and-preferences`](rrflow://rrflow-instance/data/decision/0006-scoped-policies-and-preferences) | [`0006-scoped-policies-and-preferences.md`](0006-scoped-policies-and-preferences.md) | bounded numeric resolution and local user-source binding implemented; broader policies remain open |
| rrflowDB is PostgreSQL-compatible | [`rrflow://rrflow-instance/data/decision/0007-rrflowdb-postgresql-compatibility`](rrflow://rrflow-instance/data/decision/0007-rrflowdb-postgresql-compatibility) | [`0007-rrflowdb-postgresql-compatibility.md`](0007-rrflowdb-postgresql-compatibility.md) | accepted; not built |
| A project has a store for building it and a database for serving it | [`rrflow://rrflow-instance/data/decision/0008-building-store-and-serving-database`](rrflow://rrflow-instance/data/decision/0008-building-store-and-serving-database) | [`0008-building-store-and-serving-database.md`](0008-building-store-and-serving-database.md) | accepted requirement; mechanism proposed, not built |
| Workers write in stores of their own and are folded | [`rrflow://rrflow-instance/data/decision/0009-workers-with-stores-of-their-own`](rrflow://rrflow-instance/data/decision/0009-workers-with-stores-of-their-own) | [`0009-workers-with-stores-of-their-own.md`](0009-workers-with-stores-of-their-own.md) | accepted; built for a stopped project from the command line |
