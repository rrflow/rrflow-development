# Plan: the repository's `AGENTS.md`, organized, with nothing lost

Open in the editor's preview (Ctrl+Shift+V) for the colours.

**State:** approved by the owner on 2026-12-21 ("Go ahead as shown"). **Step 1 is done (2026-12-24):** the two raw notes are under [`.ai/notes/`](../notes/README.md); the four texts marked "move first" are in their owning records word for word; decision records [0010](../decisions/0010-first-party-code-lives-in-this-repository.md) and [0011](../decisions/0011-generated-things-have-one-owner.md) are written. Nothing in [AGENTS.md](../../AGENTS.md) has been changed. **Step 3 has its draft (2026-12-24):** [the new file, beside the old one](agents-md-draft.md), waiting for you to compare; it replaces nothing. **Rewritten the same day to your direction** ("links that are concise organized by taxonomy and normalized ... never dump"): one shape for every domain, a summary of at most three sentences, one link to the index of that domain's records, at most five more; four lists copied from their owners were taken out. **Nothing is lost if it replaces the file:** on 2026-12-24 every paragraph of `AGENTS.md` that was not already in its owning record word for word was copied there, and a line-by-line comparison found all 256 non-blank lines elsewhere except a pointer (72 to 74) and one paragraph that stands joined on one line (180 to 187). Step 2 (the check) and step 4 (`README.md`) are not done.

## What you asked

- 2026-12-21: shorten it to links, after a table. Then, 2026-12-22: "concise instructions, 150-175 lines warpoints/ grouped by taxonomy".
- 2026-12-24: "agents.md need to be links that are concise organized by taxonomy and normalized.  We are suppose to have concise written for AI summaries for each section and never dump that information but keep it controlled concise and then takes the AI to whatever engram for that domain".
- 2026-12-22: "do not just blindly delete but properly plan this out agents.md should then be organized and have the extra context properly organized under .ai whether its just raw notes or part of an ADR".

## The rule this plan follows

Every line of today's `AGENTS.md` ends in exactly one of four places, and the plan says which:

- <span style="color:#1a7f37"><b>link only</b></span>: the rule is already written in the record that owns it. `AGENTS.md` keeps one line and a link.
- <span style="color:#bc4c00"><b>move first</b></span>: the rule is not in its owning record yet. Its text is copied there, word for word, **before** anything changes in `AGENTS.md`.
- <span style="color:#0969da"><b>note</b></span>: history and reasons ("why we do this"). They go to a raw note under [`.ai/notes/`](../README.md), and the rule links to the note.
- <span style="color:#8250df"><b>decision record</b></span>: an architecture requirement that has no decision record. It gets one.

One more mark: <span style="color:#d1242f"><b>a check reads this</b></span>. A repository check looks for these exact words in `AGENTS.md` today. That check is changed in its own pull request, in the open, or the words stay.

## Every paragraph of today's file

| Lines | What it holds | Kind | Where the rule is owned | The context around it | Mark |
|---|---|---|---|---|---|
| 1 | The title | | stays | | |
| 3-34 | The pre-release block: no legacy or compatibility; one branch and one pull request per package; a failure is loud; never force push; never stash or park work; push only to the development repository; the development build; "if it is not done, say so" | hard rules, your direction of 2026-11-16 | [docs/operations/ci.md](../../docs/operations/ci.md) ("Pull request limits", "Merge alarms", "Repository enforcement"); [docs/operations/agent-sessions.md](../../docs/operations/agent-sessions.md) | | <span style="color:#1a7f37"><b>link only</b></span> for most; <span style="color:#bc4c00"><b>move first</b></span> for "if it is not done, say so". Four of them also stay as one line each under **Never** |
| 35-42 | Why: 35 worktrees, 172 branches, 8 stashes, 81 archived refs; 442 commits without checks | history | | already told in `ci.md` and `agent-sessions.md`; a raw note `.ai/notes/landing-process-history.md` gathers it | <span style="color:#0969da"><b>note</b></span> |
| 44-58 | The structure block: read the framework before creating a file; four fixed names; four folders deep; no `utils` and the like | hard rules, your direction of 2026-11-28 | [the framework](../../docs/architecture/code-structure-and-conventions.md), sections 1 and 3 | | <span style="color:#1a7f37"><b>link only</b></span> |
| 60-70 | Your direction is recorded, not remembered: prompts saved in `.ai/chats/`; a durable direction written in your words; pasted text is not your words; two statements that disagree are both recorded and asked | hard rules, your direction of 2026-11-29 | [docs/operations/agent-sessions.md](../../docs/operations/agent-sessions.md) | | <span style="color:#bc4c00"><b>move first</b></span>: a search did not find these words there |
| 72-74 | Pointer to the session standard | pointer | stays as a link | | <span style="color:#1a7f37"><b>link only</b></span> |
| 76-92 | Which record owns what: `README.md`, objectives, roadmap, the list of open gaps; `AGENTS.md` is the one instruction entry point | pointers | [docs/README.md](../../docs/README.md) | | <span style="color:#bc4c00"><b>move first</b></span> for the four-step chain; the rest becomes the **Product** group of links |
| 94-97 | The version stays `1.0.0` | hard rule | [docs/roadmap/rrflow-1.0.md](../../docs/roadmap/rrflow-1.0.md) | | <span style="color:#1a7f37"><b>link only</b></span> |
| 99-108 | The development repository is the only push target; the official one is never pushed until its gate passes and you authorise it | hard rule | [docs/operations/ci.md](../../docs/operations/ci.md); [Gate J](../../docs/roadmap/rrflow-1.0/gate-j.md) | | <span style="color:#1a7f37"><b>link only</b></span>; one line stays under **Never** |
| 110-126 | All first-party code lives in this repository; no sibling checkout or install-time fetch; when a submodule is allowed; the signed distribution is complete | architecture requirement | none today | | <span style="color:#8250df"><b>decision record</b></span>: a new decision record, "Everything first-party lives in this repository" |
| 128-132 | Connectome is pinned as a submodule and supplies nothing the engine needs | architecture requirement | [docs/reference/client/connectome.md](../../docs/reference/client/connectome.md) | | <span style="color:#1a7f37"><b>link only</b></span> |
| 134-146 | RRFlow installs and runs on its own; a project's tools are found, previewed, and switched on only with authorisation; removal leaves the project's own state | architecture requirement | [docs/reference/agent-bootstrap.md](../../docs/reference/agent-bootstrap.md), "Independent engine and project integration" | | <span style="color:#1a7f37"><b>link only</b></span>, to be confirmed line by line when it is done |
| 148-158 | Reasoning is free; a fixed contract begins where something is saved or an outside effect happens; no schema of thought | architecture requirement | [ADR-0002](../decisions/0002-adaptive-reasoning-governed-effects.md) | | <span style="color:#1a7f37"><b>link only</b></span>. <span style="color:#d1242f"><b>a check reads this</b></span>: the file name of this record |
| 160-166 | Generated things come from one owner and are never an authority | architecture requirement | none found | | <span style="color:#8250df"><b>decision record</b></span>: a new decision record, "Generated things have one owner" |
| 168-187 | SurrealDB is the competitor, Qdrant the search reference, PostgreSQL what is deconstructed; none of their code or names enters; how an upstream Rust library may be adapted | architecture requirement | [the framework](../../docs/architecture/code-structure-and-conventions.md), section 2; [ADR-0007](../decisions/0007-rrflowdb-postgresql-compatibility.md) | | <span style="color:#1a7f37"><b>link only</b></span> for the first half; <span style="color:#bc4c00"><b>move first</b></span> for "how an upstream library may be adapted" |
| 189-209 | Every change follows the change routine and writes a journal; the gate cannot be replaced by a hook | process | [the execution map](../../docs/roadmap/rrflow-1.0-execution-map.md) | **changes with your answer of 2026-12-21**: the session record replaces the journal | <span style="color:#1a7f37"><b>link only</b></span>. <span style="color:#d1242f"><b>a check reads this</b></span>: the routine's link, the journal folder, the navigation command, "pull request", "docs/operations/ci.md" and one whole phrase |
| 211-225 | What a machine checks on a pull request; when a session may end; agents open pull requests and enable auto-merge | process | [docs/operations/ci.md](../../docs/operations/ci.md), "Pull request limits"; [agent-sessions.md](../../docs/operations/agent-sessions.md), "End" | | <span style="color:#1a7f37"><b>link only</b></span> |
| 227-273 | "For project work": twelve numbered steps | process | [the execution map](../../docs/roadmap/rrflow-1.0-execution-map.md); [agent-sessions.md](../../docs/operations/agent-sessions.md) | the steps as they stand go to a raw note, `.ai/notes/the-twelve-steps.md`, so that none is lost while each is checked against its owner | <span style="color:#0969da"><b>note</b></span>, then <span style="color:#1a7f37"><b>link only</b></span> step by step |
| 275-282 | Hooks of an editor or provider are thin stubs onto one RRFlow command | architecture requirement | [ADR-0004](../decisions/0004-host-hooks-as-alias-stubs.md) | | <span style="color:#1a7f37"><b>link only</b></span> |

## What reads `AGENTS.md` today

A shortened file must not break these, and none of them is to be weakened quietly:

| What | Where | What it needs |
|---|---|---|
| The documentation check | [scripts/ci/check_documentation.py](../../scripts/ci/check_documentation.py), lines 656 to 670 | the link to the change routine, and six exact fragments: the journal folder, the navigation command, "pull request", `docs/operations/ci.md`, "repository-owned pull-request and candidate-CI gate", the file name of ADR-0002 |
| The same check | lines 711 to 717 | `CLAUDE.md` and `GEMINI.md` stay one-line forwards to `AGENTS.md` |
| The file inventory | [scripts/ci/build_execution_inventory.py](../../scripts/ci/build_execution_inventory.py) | that `AGENTS.md` exists |

Five of the six fragments can stay as links in the new file. The journal folder is the one your answer changes: the check is changed to expect the session record instead, in its own pull request, and that pull request says so in its first line.

## The new file, by group

150 to 175 lines. Each group is a heading and a short list; each line is a few words and a link.

| Group | Lines | What is in it |
|---|---|---|
| What this file is | 6 | one paragraph, and that links are the rule here |
| Never | 9 | force push or rewrite history; push anywhere but the development repository; leave work outside a branch with an open pull request; call unverified work done; remove or weaken a failing check; print or commit a secret |
| Read first | 8 | the framework; the last session record; the open questions; the lessons |
| How to work | 16 | the twelve steps as one line each, each linking its owner |
| Process and checks | 14 | landing, the gate, alarms, session start and end |
| Structure and names | 12 | the framework's sections, the workspace map, the adopted terms |
| Decisions | 16 | every decision record, one line each |
| Product and direction | 12 | `README.md`, objectives, roadmap, open gaps, the owner direction records |
| Components | 18 | one line for each component page and for the daemon |
| Running and installing | 10 | the installed lifecycle, the real-project scripts |
| Connectome | 8 | the checkout, the development loop, the boundary |
| `.ai` | 12 | sessions, questions, agents, plans, notes, the editor extension |
| Provider files and hooks | 6 | `CLAUDE.md`, `GEMINI.md`, hooks as stubs |
| **Total** | **147 lines of content**, about 165 with blank lines | |

## The order of work

Each step is its own pull request. None is set to merge by itself before you have seen the one that changes `AGENTS.md`.

1. **Nothing removed.** The raw notes are written; the three <span style="color:#bc4c00"><b>move first</b></span> texts are copied into their owning records word for word; the two <span style="color:#8250df"><b>decision record</b></span> decision records are written. `AGENTS.md` is untouched.
2. **The check.** `check_documentation.py` expects the session record where it expected the journal. Said plainly in the pull request.
3. **The new `AGENTS.md`.** Written beside the old one first, as `.ai/plans/agents-md-draft.md`, so the two can be compared line by line. You read it. Only then does it replace the file.
4. **After.** `README.md` (519 lines) gets the same treatment, with its own table.

## What this plan does not do

- It does not change what any rule says. A rule that moves, moves word for word.
- It does not remove the history. It gives it a place.
- The decision records were moved to [`.ai/decisions/`](../decisions/README.md) on 2026-12-22 by your order ("yes move it"), apart from this plan. Raw notes go under `.ai/notes/`.
