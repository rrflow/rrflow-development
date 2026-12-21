# One development framework, a generated workspace map, and a review before new code

**Status:** active landing evidence
**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/development-framework-20261128`
**Owner:** [Development framework](../../../architecture/code-structure-and-conventions.md); working plan [`.ai/plans/engine-restructure.md`](../../../../.ai/plans/engine-restructure.md); kernel package K13.

## Change brief

Baseline: `main` at `4bfa78ec3` (pull request 523). Current behavior: the structure rules existed, but inside a 393-line record whose sections 6.3, 6.4, 6.8 and 6.11 still described tier folders, a `foundation` tier, `crates/engine/` and renames the owner had since rejected. No record said which rules a machine enforces. Nothing drew the workspace. The agent instructions did not point at the rules.

Target: one short record that is the framework; a table of what is and is not enforced; a map generated from the code; a block in `AGENTS.md` so every session reads the framework before placing a file. The owner ordered this on 2026-11-28: review the documentation, the repository and Connectome before any new code, establish an opinionated framework, and provide a way to mind-map.

Failure oracle: `check_documentation.py`, `check_architecture.py` or their script tests fail. Stop condition: a rule would have to change that the owner set (the component table, the banned names, the four-folder limit).

Research decision: the folder trees of Qdrant, Temporal and SurrealDB were read on GitHub for their shape; `rrflow/vector` was read against Qdrant's `segment`, `quantization` and `sparse` crates. No code was taken. Trace and debugging decision: none; no engine source changes.

## What changed

- `docs/architecture/code-structure-and-conventions.md` is rewritten as the framework: the pattern (repository, components, inside a crate, configuration, Connectome), where it comes from, what a machine enforces, the order of work, the decisions the owner has not made, the review, standalone crates, the map. The pods-and-lanes section is carried over unchanged. Superseded plan text is removed; it is in Git history.
- `scripts/ci/workspace_map.py` writes `docs/architecture/workspace-map.md` from `architecture.toml`, each crate's manifest and the tracked folders. `check_architecture.py` fails when the file is out of date. Two script tests.
- `AGENTS.md` gains a block that points every session at the framework and the map.
- Two links into the old section numbers are repointed (`system-overview.md`, `kernel-contract.md`). The architecture index names the record by its new title and lists the map.

## Review findings recorded in the framework

- Bi-temporal reads work on the query path on two independent inputs (valid time and the runtime log cursor). The claim keyspace and claim operations read on valid time only. One suspected ordering defect in `rrflow/ql/src/execute/rows.rs` is recorded as not yet run.
- An earlier statement in this session, that no query syntax for temporal reads existed, was wrong. It came from a search for the words "AS OF"; the syntax is `AT VALID … KNOWN …`.
- Against Qdrant, `rrflow-vector` is weaker in HNSW storage and build, filtered search, trained quantization, vector storage and sparse search; comparable in TurboQuant; and has bi-temporal visibility Qdrant lacks.
- Connectome has not been moved to its target layout, enforces neither folder depth nor file naming, and carries a second rules file that contradicts this one.

## Verification (Windows, local)

- `python scripts/ci/check_architecture.py`: OK, 32 crates. `python -m unittest test_architecture`: 19 passed.
- `python scripts/ci/check_documentation.py`: OK. `python scripts/knowledge/render_navigation.py`: no index changed after the first run.
- `python scripts/ci/check_code_shape.py`, `check_workflow.py`, `check_selected_tests.py`: OK.
- Not run: any `cargo` command. No Rust source changed.

## Not done

- No rule marked "not enforced" in the framework gained a check here.
- The suspected defect in `claim_rows` has no test yet.
- Connectome is unchanged.

## Checklist

- [x] Baseline revision and current behavior recorded.
- [x] Files read in full: `docs/architecture/code-structure-and-conventions.md` (before the rewrite), `rrflow/core/src/temporal.rs`, `rrflow/ql/src/execute/rows.rs` (lines 308 to 346), `scripts/ci/check_architecture.py`, `scripts/ci/check_code_shape.py`.
- [x] No roadmap status changed. No new POA&M entry: the one suspected defect is unverified.
