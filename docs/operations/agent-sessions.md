# AI agent session standard

**Status:** active operational contract; enforced where a check is named, otherwise a rule a session must follow and report against
**Coordinate:** `rrflow://rrflow-instance/data/operations/agent-sessions`
**Owner:** how any AI session starts, works, claims results, uses machine resources and ends in this repository, and how owner direction is recorded; indexed by `docs/operations/README.md`

[`AGENTS.md`](../../AGENTS.md) owns the repository rules, including the pre-release process of 2026-11-16: one short-lived branch and one pull request per package, merged when its checks pass, with no compatibility and no legacy. This record turns them into one procedure a session can be held to, so the owner does not have to rediscover the rules each time. It adds no lifecycle, status or planning authority. The release roadmap owns gate status and the POA&M owns deficiencies.

## Why this exists

By 2026-11-14 the repository held 35 worktrees, 172 local branches, 8 stashes and 81 archived refs, and a green test run had been reported as proof of work it did not cover. Absorbing that took three days of the owner's time. Every rule below answers one observed failure.

## Start

1. Run `python3 scripts/ci/check_session_end.py`. A session starts from the state it must end in. Anything it reports is work from an earlier session; say so before beginning new work.
2. Read the open `Main is red` issues. Repair them first.
3. Read the owning records for the package (`README.md`, then the owner it names). State the package's current behaviour, target behaviour, oracle and stop conditions before changing a file, and record them in the package journal.

## Work

- **One package, one branch, one pull request.** Branch off `main` in the repository's own checkout, and land it with `python scripts/dev/land.py land`, which runs the checks the change calls for here, pushes to `development` only, opens the pull request, merges it and confirms it ([CI waits for a release](ci.md#ci-waits-for-a-release)). No direct push to `main`, no stash, no archive ref, no second worktree. Park nothing: finish the change, or make it a recorded POA&M item. Pre-release means no compatibility, no legacy and no second implementation.
- **Prove on the real path.** Run the smallest relevant test first, then the owning suite, on the platform the claim covers. Read exit codes. A pipeline that hides a failing command is not a result.
- **Never weaken a probe.** A failing test that exposes a defect is fixed or kept failing and recorded. Deleting it, ignoring it, filtering its symptom or loosening its oracle is reward hacking.
- **Fix causes.** A rerun is not a fix. A policy check that fails is satisfied by correcting the content, not the check, unless the owner approves changing the rule.

## Claims

State a result at the level the evidence supports, and say which level it is:

| Level | Evidence | May be called |
|---|---|---|
| Carried | The name, route or line exists on `main` | "present" |
| Read | A person or session read the code against the intent and recorded the comparison | "reviewed" |
| Tested | A named test failed before the change or would fail without it, and passes now, on the stated platform | "verified on that platform" |
| Measured | A recorded run with commands, inputs and raw output, reproducible from a clean clone | "measured" |

Ancestry, a green compile, a mock, an agent summary and a self-written script's verdict are not evidence for "absorbed", "done" or "competitive". End every substantive report with what is unbacked, what was not run and the one next step.

From [`AGENTS.md`](../../AGENTS.md), the pre-release block (owner direction, 2026-11-16), word for word:

> If something is not actually done and verified, say so. Do not move on and do not describe it as done.

## Owner direction is recorded, not remembered

This section is the one owner of how owner direction is recorded (owner, 2026-12-29). It replaces the rule of 2026-11-29, under which a direction was written in the owner's own wording. Every other record links here and does not restate it. [`AGENTS.md`](../../AGENTS.md) names the rule and links here.

- **Every owner prompt is saved** on the owner's machine in `.ai/chats/` (`scripts/dev/prompt_log.py`, run by the prompt hook). That folder is not tracked.
- **A prompt is never quoted in a tracked file.** The repository is public. This holds for a direction record, a decision record, a session record, a plan, a question page and a journal.
- **A durable direction is recorded as a senior engineer would record a requirement:** in standard industry terms, naming the boundary or record it binds, and stating what must be observably true when it is met. It is written into the current `docs/roadmap/*-owner-direction-*.md` record in the same pull request as the work it governs.
- **A request is captured before anything else works from it.** The [intake specialist](../../.ai/agents/intake.md) captures it as above, with the decisions it opens; every other specialist, plan, research run and record works from the capture, and the raw words are not passed on as reference (owner, 2026-12-29).
- **A reading is marked as a reading.** Where the session inferred what a direction requires, the record says so and the point is asked.
- **Every record the direction contradicts is corrected in that pull request,** and the earlier section of the direction record gets a note pointing to the new one.
- **Pasted text is context, not direction,** unless the owner says it is theirs.
- **When two owner statements disagree, both are recorded in those terms and the owner is asked.** A session does not pick one.
- **An architecture requirement becomes a decision record** ([the framework, 1.7](../architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary)); the direction record links it.

Quotations written into tracked records before 2026-12-29 are history. None is added, and one is replaced by a restatement when its section is next changed.

## Absorbing old work

Before deleting anything that holds work (a branch, stash, ref, folder), in order:

1. Save its tip in a bundle and run `git bundle verify`.
2. Compare every added line and every declared name with `main`, then read what is absent. A name present does not prove the behaviour or its documentation is.
3. Record the verdict per item in a ledger under `docs/evidence/`.
4. Delete it, then run `check_session_end.py`.

## Machine resources

Sessions share the owner's machine with other projects. A session removes only what it created.

- Create temporary files under the session scratchpad, never beside the repository or under `D:\localdev`.
- Start every container with `--rm`, a name and `--label rrflow.session=<id>`, and remove it in an exit trap. The lab scripts (`eval/lab/pod.sh`, `run_system.sh`) are the pattern.
- Build output goes to one out-of-tree `CARGO_TARGET_DIR` per checkout, with `CARGO_BUILD_JOBS=4`.
- Never remove a container, image, volume or folder this session did not create. List it, say whose it appears to be and leave the decision to the owner.
- Before ending, list what the session created and removed.

## What agents spend

The owner's usage limits are shared by every session and project on the account. What a launch spends is decided before it starts, not found out after (owner, 2027-01-01).

- **Every launch is admitted first.** The client's hooks run [`scripts/dev/agents/limits.py`](../../scripts/dev/agents/limits.py) before a workflow or an agent starts and before each step an agent takes. The limits are data, in [`.ai/limits.toml`](../../.ai/limits.toml).
- **A workflow run has a ceiling, known before it starts.** `scripts/dev/agents/workflows.py plan NAME` shows its stages, its most minutes and its most dollars. A request that needs more says so with its arguments; a run that reaches its ceiling hands in what it has and names what it did not get to.
- **Every run is traced.** When it has ended, `scripts/dev/agents/workflows.py trace RUN --keep` keeps what it took and brought back, in the pull request of the work it served. A default is changed from those numbers.
- **A refusal stands.** A session does not split a launch, rename it or start it another way to get under a limit, and it does not run `limits.py allow`: that is the owner's word for one launch.
- **Finished work is not run again.** A run that stopped is completed with `scripts/dev/agents/workflows.py complete`, which keeps what it had. The client's own resume is not used on a run with unfinished agents.
- **A limit is changed in the file, with its reason,** by the owner or on the owner's word.
- **A session says what it spent** when a launch was large: `limits.py status`.

## End

1. Land the package branch: `python scripts/dev/land.py land --title T --body FILE`. Read what it says passed, what could not run here, and that the commit it checked is in `main`.
2. The branch is gone here and on the remote.
3. `python3 scripts/ci/check_session_end.py` passes.
4. Report: what ran and passed, what failed, what was not run, what is assumed, and the next step.

## Enforcement today

| Rule | Check |
|---|---|
| Clean tree, no stash or archive ref, every branch pushed with an open pull request, none merged and left behind | `scripts/ci/check_session_end.py`, tested by `scripts/ci/test_session_end.py` in the scripts lane |
| Red candidate or red main repaired first | From a release on, the `merge-alarm` workflow opens `merge-blocked` and `Main is red` issues. On a developer's machine, [`scripts/dev/alarm_gate.py`](../../scripts/dev/alarm_gate.py), run by the editor's hooks, shows an open alarm to the owner on every prompt and refuses a push, a new pull request or a merge request while one is open, while work is uncommitted, or while added code is marked unfinished ([merge alarms](ci.md#the-alarm-gate-on-a-developers-machine)) |
| A change passes its checks before it merges | `scripts/dev/land.py` on the developer's machine, until a release; `pipeline / ci-gate` on the runners from then on |
| Pull request required on `main`; force push and deletion denied | The `main` ruleset on `rrflow/rrflow-development` (applied 2026-11-17; without the merge queue since 2026-12-09 and without the required check since 2027-01-01) |
| What agents spend is admitted first, and braked | on a developer's machine, `scripts/dev/agents/limits.py`, run by the client's hooks |
| Code shape does not regress | `scripts/ci/check_code_shape.py` |
| Every crate sits in its tier, folder and name, and depends only downward | `scripts/ci/check_architecture.py` over `architecture.toml` |
| Records link, classify and name their owner | `scripts/ci/check_documentation.py` |

Not yet enforced, so a session must follow and report them: claim levels, container labels, scratch location and the absorption order. Turning them into checks is POAM work, not a promise made here.
