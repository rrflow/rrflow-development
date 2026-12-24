# The twelve steps "for project work"

A raw note. It decides nothing. Each step is owned by [the execution map](../../docs/roadmap/rrflow-1.0-execution-map.md) or [the AI agent session standard](../../docs/operations/agent-sessions.md); this copy exists so that none is lost while each is checked against its owner.

Copied from [`AGENTS.md`](../../AGENTS.md) on 2026-12-24 (step 1 of [the plan](../plans/agents-md.md)). The words are unchanged; only the targets of links were repointed so that they resolve from this folder.

For project work:

1. Read `README.md` and follow its relevant owner warp point, then inspect the
   current worktree, implementation, tests, and existing diff before changing
   files.
2. Preserve unrelated user changes. Keep each change coherent and reviewable.
3. Use the existing `rrd-engine` composition boundary and provider-neutral
   contracts; do not add provider-specific state or a parallel source of truth.
4. Keep every first-party build, install, and runtime dependency within the
   repository and make optional external integration explicit at the contract
   edge.
5. Apply the independent-engine, project-integration, and source-adaptation
   rules in
   `docs/reference/agent-bootstrap.md#independent-engine-and-project-integration`
   before changing installation, attunement, scaffolding, or an adapter.
6. Write the routine's change brief in the pull request description before
   implementation: bind one alpha outcome, roadmap package, current behavior,
   exact files and symbols, smallest test oracle, trace/debugging decision,
   research decision, and stop conditions. Let intermediate errors expose
   boundary mismatches, but never hide them or treat compilation as completion.
7. Create one linked journal record for every bounded package under
   `docs/evidence/change-journals/` using the
   [evidence-record template](../../docs/roadmap/rrflow-1.0-execution-map.md#evidence-record-template),
   then regenerate its nearest index with
   `python3 scripts/knowledge/render_navigation.py` before commit. The linked
   record—not another journal body appended to the execution map—satisfies this
   rule. Record the starting revision, complete files read, changed paths and
   behavior, exact commands and results, surfaced failures, checks not run,
   remaining errors, and any roadmap-status change. Add a verified new
   deficiency to the POA&M; do not use chat or a Git commit alone as the work
   record.
8. Verify with the smallest relevant test first, then the owning package suite.
9. Report what actually passed, what failed, and what was not run.
10. Treat existing types, files, compilation, and mocks as implementation
   inventory, not proof. Update objective, roadmap, or POA&M status only with
   the acceptance evidence named by the owning record.
11. Before deleting, moving, merging, or rewriting implementation, follow the
   [implementation traceability procedure](../../docs/roadmap/rrflow-1.0-execution-map.md#implementation-requirements-traceability).
   Put the package-specific map in the pull request description and its result
   in the linked journal: current behavior, source modules, characterization
   tests, canonical destination, owning gate, and replacement evidence. Do not
   grow a global prose implementation audit. Git ancestry, merge status, a path
   rename, and a successful compile are not consolidation proof.
12. RRFlow 1.0 has one current pre-release implementation. Carry reusable
   behavior and tests into their canonical boundary, then remove conflicting
   paths directly. Do not create a parallel fallback, migration, or
   historical-code lane to avoid completing that convergence.
