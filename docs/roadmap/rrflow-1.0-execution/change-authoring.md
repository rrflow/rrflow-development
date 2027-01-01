# Codebase-grounded change authoring

**Status:** active repository engineering procedure
**Coordinate:** `rrflow://rrflow-instance/data/execution-procedure/change-authoring`
**Owner:** the effect-boundary procedure for one reviewable repository change

This procedure governs repository mutations and the evidence claimed for them.
It does not prescribe an AI's private reasoning, force exploratory reads into a
workflow, or become an RRFlow runtime routine. The
[adaptive-reasoning decision](../../../.ai/decisions/0002-adaptive-reasoning-governed-effects.md)
owns that separation.

## Operating principle

Explore as widely and iteratively as the problem requires. Before changing the
repository, convert the best current understanding into one bounded change
brief. Deterministic records begin at that effect boundary so reviewers can
answer what was allowed to change, why, from which baseline, and what actually
proved the result.

Mechanical facts—revision, tree, file digests, line counts, generated links,
and changed-path reconciliation—belong to repository tooling. Human or AI
judgment supplies intent, owners, risks, failure oracles, acceptance evidence,
and stop conditions. Do not turn the mechanical envelope into a schema of
thought.

## Demonstrable progress

Every implementation package names the missing behavior or reproduced defect
and a before/after oracle at its real canonical boundary. For engine workflow
changes, demonstrate the changed behavior through the real engine and retain
input, source/configuration identity, result and durable readback where relevant.
For a component repair, prove its invariant and identify the installed evidence
still required; do not call it a usable project workflow. A new mock, test count,
code volume, compilation, elapsed time or synthetic load alone is not product
progress. Documentation-only changes demonstrate corrected context, never a
new engine capability.

When the requested outcome is a joined user journey, anchor the work to an
executable test or driver of that journey before choosing component work. For
the current project-indexing objective, the target is an installed binary that
admits a project, publishes source-derived facts and returns the same authorized
evidence through rrflowQL after reopening; the roadmap owns the full acceptance
requirements. Preserve the actual red or unavailable boundary and its exact
revision. Link every prerequisite to that oracle and name the next missing
boundary and integration owner. A native worker, parser unit test, plan or
passing partial query is prerequisite evidence; it does not satisfy the joined
journey. Work may be divided into safe reviewable PRs, but choose their scope
and integration order to advance the same driver, resolve overlapping sources
before parallel edits, and avoid repeated full candidate runs for incomplete
drafts. Do not weaken native, authorization, durability, CI or merge gates to
make the driver green.

The integration driver carries that journey across the required bounded PRs,
not just the first component. In the existing PR briefs and journals, keep the
candidate/main identities, last installed command and result, remaining
blocking boundaries, overlap and merge order, and next concrete action. After
a prerequisite passes, continue to the next authorized dependent change or
rerun the joined driver; do not treat the prerequisite as the requested user
outcome. If a documented stop condition or external blocker prevents that
continuation, retain the exact failure and next action. For overlapping packages, land the
dependency through its normal gate and merge it into the dependent candidate;
do not start a competing edit or force a merge. Run focused checks while a
draft is incomplete, group compatible fixes for the coherent candidate, then
run the candidate gate once on the ready revision. This
is a delivery practice within the existing PR and journal owners, not a new
runtime workflow, status ledger, or permission to skip checks.

Whole-codebase review is a separate, explicit coverage claim. Generate its
mechanical inventory from the exact Git tree and record which files or line
ranges were actually examined, the object digests, reviewer findings and the
unreviewed remainder in the relevant evidence records. A file list, a line
count, a search hit, a model-generated summary or a passing test does not prove
that its lines were reviewed. Reconcile changed objects before extending a
prior claim. This review evidence does not replace the roadmap or create a
second runtime/status authority.

If the promised behavior does not advance, retain the failure, stop dependent
work and rework the package at its owning boundary. Do not replace missing
implementation with unrelated telemetry or repeated benchmarks. Record what
changed, what the oracle proved, and what remains unavailable in the journal
and handoff. This is the existing repository procedure, not a runtime hook or
another completion authority.

## Change sequence

1. Follow `README.md` to the owning objective, roadmap item, POA&M item,
   architecture or reference record, implementation, tests, and current diff.
2. Explore the relevant code and evidence completely enough to explain current
   behavior and uncertainty. An exploratory file read does not require a
   committed project inventory.
3. Select one coherent outcome or prerequisite. Identify the smallest source
   and test boundary that can expose whether the design is wrong.
4. Decide whether external research, a runtime trace, resource measurement, or
   diagnostic capture is necessary. Record why each is used or not applicable.
5. Before the first repository edit, branch from current `main` and write the
   change brief (checklist below) as the pull request description. That brief
   binds the baseline and intended scope. It is not a transcript of reasoning
   and may not contain hidden chain-of-thought.
6. Author at the one canonical boundary. Allow intermediate compiler or test
   failures to expose wrong assumptions; do not hide them with compatibility
   layers, duplicated authorities, or false completion claims.
7. Run the smallest meaningful oracle first, then the owning package and only
   the cross-boundary checks justified by risk. Record failures as well as
   passes and identify checks not run.
8. Reread every changed file and the complete diff. Create one linked journal
   record under [`docs/evidence/change-journals/`](../../evidence/change-journals/),
   regenerate its index, and land the branch with
   `python scripts/dev/land.py land`. The pull request merges into
   `main` only after its checks pass
   ([on the developer's machine until a release](../../operations/ci.md#ci-waits-for-a-release)).

## Required change checklist

Before implementation, the pull request description must make these decisions
reviewable without attempting to encode the reasoning process:

- the objective outcome or prerequisite and owning roadmap/POA&M records;
- current behavior, target behavior, exact effect scope, unchanged behavior,
  and stop conditions;
- complete owner and implementation files actually reviewed for the proposed
  change;
- the missing behavior or defect, explicit before/after oracle, demonstrated
  advancement and acceptance commands;
- research, source-adaptation, trace, resource, and debugging decisions; and
- created, changed, moved, deleted, generated, and evidence paths.

A missing fact blocks only the mutation or claim that depends on it. It does
not make prior exploration invalid. If implementation discovers a materially
different scope, stop and open a new pull request from current `main`.

### Test admission checklist

Complete this in the existing PR brief before adding or expanding coverage. Record the result in the package journal.

- [ ] Name the user, their goal, starting state and observable failure. Give the entry point and the result a user should see. For a durable change, include how a fresh read or reopen confirms it.
- [ ] Identify the existing journey and its owning folder. Extend it when the same actions exercise the change. Name the uncovered failure before creating a separate test. Remove a superseded check only after its distinct assertions have an owner.
- [ ] For a Connectome experience, drive the actual controls with Playwright. Observe a useful result, refusal or recovery in the UI. Record the desktop and engine revisions, environment, credentials class and fixture. Label simulated native responses explicitly. A claim about the joined product requires a real native bridge, a served RRD and its readback.
- [ ] Keep component coverage for a named invariant a UI journey cannot reliably isolate, such as concurrent conflicts, snapshot visibility or a single-slot quota. State why that test belongs to its layer. A successful HTTP response or sent request alone cannot demonstrate that a user's work succeeded.
- [ ] Name the exact command, existing CI lane, expected resource cost and any overlapping run it replaces. Capture the first failed action and its visible error. Keep a sanitized trace or screenshot when it explains the outcome. Record the actual duration and uncovered steps. Run the checks once on the ready revision.

## Pull request and CI binding

### Team ownership and integration

Use the repository's `.github/PULL_REQUEST_TEMPLATE.md` to make the existing
brief and handoff visible. Name one package driver (a person or working
session), its dependency PRs, overlapping source boundaries, and the next
concrete action. The driver carries that package through implementation,
focused validation, review, and integration; a handoff names the successor
and retained evidence. No new product or completion ledger is introduced.

Work in a separate branch/worktree for each independently reviewable package.
Inspect existing diffs before editing shared files. Assign overlapping source
changes to one package or agree an explicit dependency order; coordinate
through the PR brief rather than concurrently rewriting the same worktree.
Do not delete another worker's branch, files, worktree, process or evidence
because it appears stale.

Keep an incomplete or dependency-blocked package off `main`. After implementation,
focused checks, complete diff review and the linked journal, land it; from a
release on, marking it ready starts the [candidate pipeline](../../operations/ci.md#candidate-chain).
For a failed run, preserve the failing command, exact revision, native platform
and retained artifact before changing code or retrying. A green unrelated job
does not clear that failure. Fix the shared blocker in its owning package,
then refresh dependents with ordinary merges and regenerate derived indexes.

Land dependency-ready packages through the required repository merge controls.
Consolidating PRs requires the implementation-requirements traceability map;
only close superseded work after reusable behavior and tests have an identified
destination. Avoid duplicating full candidate runs for intermediate drafts.
Check and branch state come from GitHub, not a copied Markdown board.

Before a long C-07/J-04 qualification, integrate required repairs and freeze
the exact tested revision/tree, binary and harness digests, configuration,
corpus, hardware limits and retained evidence location. Preflight remains
characterization until its own admission oracle passes. A later code change
does not inherit the running campaign's evidence: retain that run under its
original identity and explicitly decide which final-candidate qualification
must be rerun. Report actual soak launch/completion independently of setup.

Every change reaches `main` through a pull request whose checks passed before
the merge: [on the developer's machine until a release](../../operations/ci.md#ci-waits-for-a-release),
in the candidate pipeline from then on. A direct push to `main` is not a landing path. The pull
request, the result of its checks, and its merge commit are the effect record; the linked
journal is the evidence record. Neither is a product API, a runtime lifecycle,
or proof that an implementation is correct.

The planning-only commit and the machine-bound
`rrflow-1.0-active-change.json` record were retired on 2026-10-16. That file
stays unchanged as historical evidence linked from earlier journals; it is not
read by CI and is not updated.

## Linked journal record

One journal record is one immutable evidence node. It lives outside the roadmap
and is linked from the generated journal indexes. A later correction creates a
new record and link; it does not silently rewrite the original receipt.

The record must state, in clear prose or a compact table:

```text
gate/package and alpha outcome or prerequisite advanced:
starting revision/tree and pull request:
change brief (current -> target behavior, owner, exact scope, unchanged behavior, stop conditions):
files and symbols read in full:
implementation/evidence paths created, changed, moved, or deleted:
research decision and primary-source/adaptation record:
trace/resource/debug decision (add/preserve/not applicable, with reason):
first-failure or characterization oracle and result:
acceptance commands and exact results:
surfaced failures and corrections:
checks not run and reason:
remaining known errors and owner:
full-file reread and diff review:
change checklist:
roadmap/POA&M status change, or explicit none:
pull request, CI run, and merge evidence:
```

A journal records what happened. It cannot mark a release gate complete; only
the owning roadmap requirement and its named acceptance evidence can do that.

## Repository-wide run checklist

Start narrow and widen according to the changed boundary:

1. first failure or characterization oracle;
2. affected unit or focused integration target;
3. owning package tests and strict lint/format checks;
4. generated-surface, documentation, knowledge, and inventory checks when
   their sources or projections changed;
5. cross-package/workspace, fault, performance, SDK, deployment, or release
   suites only when the owning risk requires them.

The [CI operations record](../../operations/ci.md) owns exact candidate lanes.
A command that was not run is reported, never implied by a broader green label.

## Global stop conditions

Stop the package when the proposed edit would:

- cross an undeclared owner or materially expand the intended outcome;
- create a second engine, status ledger, lifecycle, catalogue, or persistence
  authority;
- require an undeclared external dependency, fetch, credential, or effect;
- delete or rewrite behavior without mapped replacement evidence;
- make a generated projection authoritative or hand-maintained; or
- claim completion without the acceptance evidence named by the owner.

When a stop condition is reached, preserve the evidence and return to the
owning record. Do not stretch the contract to make the current attempt pass.
