# The cluster is rrflowDS and the knowledge paths are rrflowCX

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/rrflowds-and-rrflowcx-20261220`

**Owner:** the [framework](../../../architecture/code-structure-and-conventions.md), section 1.2; the [owner direction of 2026-12-20](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built)

**Starting revision:** `main` at the merge of pull request 628.

## Change brief

- **Outcome:** the crates carry the names the owner gave the components on 2026-12-20: "rename to DS and then create the knowledgepaths as CX".
- **Current behavior:** `rrflow/cx` was the cluster; the crate that reaches knowledge in another store was `rrflow/knowledge`; no crate was named for rrflowDS.
- **Target behavior:** `rrflow/ds` is the cluster, `rrflow/ds-operator` its operator, `rrflow/cx` the knowledge paths.
- **Scope:** three folder moves with `git mv`; package and library names; every tracked file that names them outside historical records; the component table, `architecture.toml`, the component pages.
- **Failure oracle:** the workspace compiles with every target and the renamed crates with every feature; their tests and the architecture tests pass; the CI policy check accepts the workflow.
- **Stop conditions:** a rename that needed a change of behavior. None did.

## Traceability

| Was | Is | Proof |
|---|---|---|
| `rrflow/cx`, `rrflow-cx`, `rrflow_cx` (cluster) | `rrflow/ds`, `rrflow-ds`, `rrflow_ds` | `cargo test -p rrflow-ds`: passed |
| `rrflow/cx-operator`, `rrflow-cx-operator` | `rrflow/ds-operator`, `rrflow-ds-operator` | `cargo test -p rrflow-ds-operator`: passed |
| `rrflow/knowledge`, `rrflow-knowledge`, `rrflow_knowledge` | `rrflow/cx`, `rrflow-cx`, `rrflow_cx` | `cargo test -p rrflow-cx`: passed; `cargo check -p rrflow-cx --all-features` clean |
| the engine's features and its two runtime modules | name the new crates | `cargo check -p rrd-engine --all-targets --all-features` clean; `workspace_architecture`: 36 passed |
| CI workflow package lists and the optional-feature job | name the new packages | `check_workflow.py`: OK |

Left as written: identifiers that only resemble the old crate name (`rrflow-knowledge-exporter`, the `rrflow-knowledge-*-v1` digest domains, the documentation index `rrflow-knowledge-map`); binary names; journals, `docs/history`, `eval/inputs` and the owner's quoted statements. One link in `docs/history/platform-vocabulary-note.md` was repointed because it would otherwise be broken.

## Evidence

`cargo check --workspace --all-targets` clean; clippy `-D warnings` for the workspace clean; the seven repository checks, the CI policy check and the script tests pass. The engine's whole suite was not run locally for a rename; the gate runs it.

## Not done

- rrflowCX gains no capability: one optional adapter to one kind of store, no connector to the stores the owner named, no stage of context assembly that chooses an external path.
- rrflowDS still uses `rrflow-lsm` directly for its Raft log, which the table does not allow (`pending` in `architecture.toml`).
- Connectome is not affected until its engine pin moves; it uses neither crate.
