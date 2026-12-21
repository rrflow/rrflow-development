# `.ai` to the framework's layout, with a record of each recent session

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/ai-working-records-20261221`

**Owner:** [the development framework](../../../architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary), section 4, package 16; the [owner direction of 2026-12-21](../../../roadmap/engine-identity-owner-direction-20261130.md#2026-12-21-what-rrflow-is-being-built-toward)

**Starting revision:** the branch of pull request 642.

## Change brief

- **Outcome:** the owner, 2026-12-21: ".ai is not being utilized properly at all"; "we should be able to trace your last work in a visual easy to absorb way that tells me what files".
- **Current behavior:** `.ai/` held a README, lessons last changed on 2026-11-27, one plan last changed on 2026-12-08, and the untracked prompt log. Nothing said what a session did.
- **Target behavior:** the layout of framework 1.7: `README.md`, `AGENTS.md`, `lessons.md`, `sessions/`, `plans/`. A record for each of the sessions of 2026-12-19, 2026-12-20 and 2026-12-21.
- **Scope:** `.ai/`; the thirteen files that linked the plan at its old path.
- **Failure oracle:** a link that does not resolve (`check_documentation.py`); a claim in a session record that its pull request or journal does not bear out.
- **Research, trace and debugging decisions:** none.
- **Stop conditions:** tracking the owner's prompts. `chats/` stays ignored.

## What changed

| Path | Change |
|---|---|
| `.ai/README.md` | the index, with the list of session records |
| `.ai/AGENTS.md` | new: what to read, what to write, what not to do here; links, no rules of its own |
| `.ai/plans/engine-restructure.md` | moved from `.ai/plan-engine-restructure.md`; thirteen links follow it |
| `.ai/sessions/2026-12-19-real-project-scale.md`, `2026-12-20-boundaries-sessions-upgrade.md`, `2026-12-21-workers-fold-restore.md` | new: asked, changed (pull requests and files), proven, open |
| `.ai/lessons.md` | the lessons of 2026-12-21 |

## Where the session records come from

The pull requests of the three days as GitHub lists them (engine 624 to 642, Connectome 193 to 195), their journals, and the runs on the clone that those journals record. The owner's words are the short quotes already in the owner direction record.

## Evidence

`check_documentation.py`, `check_architecture.py`, `check_code_shape.py`, `render_navigation.py`: OK.

## Not done

- **The second half of package 16:** the scripts that ran the proofs on the clone are still in a session folder. They need rewriting as one tool with arguments before they belong in `scripts/dev/real_project/`.
- Sessions before 2026-12-19 have no record.
- Nothing checks that a pull request carries its session record.
- The records are text. The view the owner asked for, with files to pick and copy by scope, is not built.
