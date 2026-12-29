# 2026-12-29: direction is recorded in engineering terms, adapters are named for what they adapt, and the plan for the engine proven by hand

## Asked

- Direction is captured as an engineer would record it and is not quoted in a tracked file.
- An adapter for an outside system lives outside the product and is named for what it adapts.
- Connectome stays React for now; the internal session tooling is not Svelte.
- No new code until paths and folders are defined and the specialist agents have audited the plan.

All are in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), in its last section of 2026-12-29.

## Change brief

| | |
|---|---|
| Outcome | records only: step 0 of [the plan](../plans/engine-console-and-generated-interface.md). No roadmap status changes |
| Before | the recording rule was stated in six places and said direction is written in the owner's wording; the adapter rule of 2026-12-10 could not cover a library; six records gave the Fjall baseline's old location; three records still described the merge queue |
| After | [the session standard](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered) owns the recording rule and the others link to it; [ADR-0013](../decisions/0013-adapters-for-outside-systems.md) owns the adapter rule; [the harness page](../../docs/reference/storage/rrflowkv-benchmark-harness.md) owns the baseline's location |
| Failure oracle | a record that still states a replaced rule; a rule weakened beyond what was decided |
| Research | one run of three independent researchers on the interface framework; every lens ranked staying on React for the framework-neutral groundwork first |
| Trace and debug | none; no code changed (one docstring in `scripts/ci/check_session_end.py`) |
| Stop conditions | a check failing; a specialist finding a changed meaning |

## How it was done

- The plan was audited three times by the four specialist agents (`.ai/agents/`, named in [the .ai entry point](../AGENTS.md)), each in a run of its own, and rewritten twice from their findings. The agents are wired into the editor's agent list by alias stubs in `.claude/agents/`, which hold no rules.
- The normalization agent made the record edits. It declined to edit `AGENTS.md` and its own definition; the owner approved the `AGENTS.md` edit and the session made both.
- The warden audited the result, refused it once with five fixes, and those were applied.
- The quotations of prompts added on 2026-12-29 to the direction record and to four session records were replaced by restatements. They remain in history.

## Checks

| Command | Result |
|---|---|
| `python scripts/knowledge/render_navigation.py` | OK |
| `python scripts/ci/check_documentation.py` | OK |
| `python scripts/ci/check_architecture.py` | OK |

## Not done, and found

- Nothing in the plan after step 0 is built.
- `docs/operations/ci.md` still mentions merge-queue candidates at four other places (workflow triggers, a command, an alarm, the ruleset table); they were not checked against the workflows.
- The harness page names two tests in `rrflow/db` that are not there.
- `ARCHITECTURE.md` still says, with a dated note after it, that the lab has no product-named adapter.
- Seven readings in the new direction section are the session's and are listed there for the owner to confirm.
- Not read: the unchanged parts of the direction record; `docs/evidence/`.
