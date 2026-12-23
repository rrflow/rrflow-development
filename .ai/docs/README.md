# Boundaries

**Status:** active index; two boundaries written as the example the owner confirms, the rest not yet
**Coordinate:** `rrflow://rrflow-instance/data/boundary/index`
**Owner:** the list of boundary folders under `.ai/docs/`; the pattern itself is [pattern.toml](pattern.toml)

One folder for each code boundary. The same three files in every one, each starting with where its code is. The pattern is in [pattern.toml](pattern.toml), which the check, the editor view and an agent all read; the proposal it came from is [the plan](../plans/boundary-docs.md).

| Boundary | Its code | In one line |
|---|---|---|
| [rrflowdb](rrflowdb/README.md) | [`rrflow/db/`](../../rrflow/db/Cargo.toml) | The database as a whole, as a caller sees it |
| [rrflowlsm](rrflowlsm/README.md) | [`rrflow/lsm/`](../../rrflow/lsm/Cargo.toml) | Hot disk persistence: every durable byte passes through it first |

Not yet written: rrflowkv, rrflowtx, rrflowmx, rrflowcld, rrflowql, rrflowcx, rrflowds, the daemon's four crates, Connectome. Their records are still under [`docs/reference/components/`](../../docs/reference/components/README.md).
