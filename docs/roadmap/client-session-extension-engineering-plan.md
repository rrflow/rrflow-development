# The engine manages the AI client's sessions: engineering plan for the Claude extension

**Status:** active proposed engineering plan; changes no gate or POA&M status. What the first version asked the owner to decide is the operator's to choose in the UI ([section 7](#7-what-the-operator-decides-in-the-ui))
**Coordinate:** `rrflow://rrflow-instance/data/work-package/client-session-extension`
**Owner:** the [owner direction of 2026-12-20](engine-identity-owner-direction-20261130.md#2026-12-20-the-existing-boundaries-aligned-and-built); Gate I, I-01, I-04 and I-06 in the [roadmap](rrflow-1.0.md), which keeps status authority; [POAM-105](../poam/rrflow-1.0-alpha/poam-105.md) item 7; the [host hook contract](../reference/agent-bootstrap.md#host-hooks) and ADR-0004, which this plan follows and does not change
**Verified against:** `main` at the merge of pull request 632 and Connectome at `32028639`, read on 2026-12-20. What the client allows was read from Anthropic's documentation the same day by a delegated reader; [section 8](#8-not-known) lists the fields to confirm at the source before building

## 1. What the owner asked for

> You also need to consider how you are going to be altering our internal dev practices so we can have an extension for claude code/claude desktop during cowork and allow us to utilize the ability to start having chat sessions manipulated and and managed properly so the user does not have too

So: an extension through which the engine, not the person, gives a session its context, records what happened in it, names and organises it, and carries what was learned into the next one; first for this repository's own development.

## 2. What exists

| Piece | State | Read |
|---|---|---|
| `rrflow-mcp` | a stdio MCP server with one read-only tool, `rrflow_context`; not shipped by any plugin | `rrflow/mcp/src/main.rs` |
| Host hooks | the contract exists: a hook is an alias stub, one call to a public `rrflow` command or operation, generated from an RRFlow-owned binding, with no logic of its own. "Until then RRFlow installs no hook" | `docs/reference/agent-bootstrap.md` |
| Host events in the engine | none. I-01 (one event envelope) and I-04 (host-event adapters) are open | `docs/roadmap/rrflow-1.0/gate-i.md` |
| A prompt as a record | `flight-launch` records one prompt, the context assembled for it and what it read, and can join a task | `rrd/contract/src/flight.rs` |
| Observation of a client | two transports, OTLP logs and an ACP stream, with a content scope of metadata only or content authorized | `rrd/contract/src/observation_source.rs` |
| Memory | a claim can be written and comes back through context assembly; nothing records a turn, and nothing supersedes a fact when a new one arrives | the [checklist of 2026-12-19](engine-identity-owner-direction-20261130.md#2026-12-19-the-checklist-the-owner-asked-for) |
| This repository's own practice | a prompt hook runs `scripts/dev/prompt_log.py` and saves each owner prompt to `.ai/chats/`; an agent copies a durable direction into a record by hand | `AGENTS.md` |
| Connectome | prompt flights with their measurements, traces, tasks and runs have views; no view of a client session | [measurement plan, 2.1](engine-measurement-view-engineering-plan.md#21-what-connectome-already-shows) |

## 3. What the client allows

From the documentation, 2026-12-20.

| Question | Answer |
|---|---|
| Can one plugin carry hooks and an MCP server? | Yes. `.claude-plugin/plugin.json`, `hooks/hooks.json`, `.mcp.json`, skills and commands in one plugin, installed from a marketplace that is a git repository |
| Where does it load? | Claude Code loads all of it. Cowork loads skills, commands, agents, hooks and local MCP servers when the session runs on the person's computer, and refuses a plugin with a top-level `bin/`. Ordinary chat ignores hooks and local MCP servers. A desktop extension (`.mcpb`) carries an MCP server only |
| Can a hook give the model context? | Yes, at session start, on each prompt, after a tool and at stop |
| Can a hook name the session? | Yes, at session start and on a prompt |
| Can a hook shape a compaction? | Yes: what it prints becomes the compaction's instructions |
| Can a hook resume or switch a session? | No. A person does, or a program through the Agent SDK, which lists, renames and tags sessions and can mirror them to a store of one's own |
| Can the transcript be read? | Its location is given to a hook; its format is internal and changes between versions. The hook's own input carries the prompt and the last assistant message |
| How long may a hook take? | 30 seconds on a prompt; about 1.5 seconds at session end, so anything saved there must already be saved |
| Can a hook be an HTTP call? | Yes, with the event as the body |

## 4. The shape

1. **One operation, so the stubs stay stubs.** The engine gains a typed host event (I-01) and one operation that takes it and answers what applies now: context to add, a title, instructions for a compaction, or nothing. Every hook is one call to it. The decision of what to inject, what to record and what to name lives in the engine, where it is authorized, measured and visible.
2. **The engine never parses a transcript.** It takes what the hook's input states: the session, the working directory, the prompt, the last assistant message, the tool and its outcome.
3. **What is recorded is chosen, not assumed.** The observation content scope already distinguishes metadata from content. A prompt's text is content and is recorded only where the installation authorized it.
4. **No binary in the plugin.** The plugin names the installed `rrflow` and `rrflow-mcp`, or calls the loopback engine over HTTP, so Cowork accepts it and the engine stays one installation.
5. **A session is a record like any other.** Its prompts are flights, its work joins tasks, what it learned is claims with the session as their source, and Connectome shows it.

| Client event | The engine is told | The engine may answer |
|---|---|---|
| Session start, resume or fork | a session began in this project, from this source | context for this project and task; a title |
| Prompt submitted | the prompt | context assembled for it; a title once the subject is known |
| After a tool | which tool and how it ended | nothing, or context when the result touches something it knows |
| Stop | the turn ended, with the last assistant message | nothing; this is where a turn is recorded and facts are proposed |
| Before a compaction | a compaction is coming | what must survive it |
| Session end | the session ended | nothing; nothing is saved here that was not saved at stop |

## 5. Packages

| # | Package | What it adds | Proof |
|---|---|---|---|
| X1 | The host event and its operation (I-01, I-04) | the typed event, `host-event-submit`, authorization, and a host binding record. **Built 2026-12-20** ([journal](../evidence/change-journals/gate-i/host-event-submit-20261220.md)): the operation, the session and event records, and the two settings it obeys. Not in it yet: the host binding record | a scripted session against the engine serving this repository: each event is recorded once, and the answer is bounded. Shown by the engine's tests so far; the run against the installed build is in the journal |
| X2 | What the engine answers | context at start and on a prompt through the existing context assembly; a title; compaction instructions | the same prompt with and without the answer, and what was injected is readable afterwards |
| X3 | A turn becomes memory | the turn recorded with its session as source; proposed facts with the session as provenance; the existing `supersede` used when a fact replaces one | a fact stated in one session is in the next session's context, and its predecessor's valid time is closed, not erased |
| X4 | `rrflow-mcp` grows | tools to read context, to remember, to resolve a coordinate (`rrflow://`) and to read a session; server instructions | each tool called by a client against the served engine |
| X5 | The plugin | `.claude-plugin/plugin.json`, `hooks/hooks.json` generated from the host binding, `.mcp.json`, a status skill; a marketplace entry in this repository; installed and removed by `rrflow` with a preview (I-06) | installed in Claude Code on this repository; loaded in Cowork on the same machine |
| X6 | Sessions in Connectome | a view in the Reasoning area: sessions, their prompts, what was injected and why, titles, tasks | the session this plan was written in, seen there |
| X7 | Organising sessions | listing, renaming and tagging through the Agent SDK behind one `rrflow` command, for what a hook cannot do | sessions of this repository named and tagged by task |

## 6. What changes in how this repository is developed

| Today | With the extension |
|---|---|
| A prompt hook writes each owner prompt to `.ai/chats/` on the owner's machine | the same hook is a stub onto the engine; the prompt is a record in the engine serving this repository, with its session and task |
| An agent copies a durable direction into the owner-direction record by hand and may miss one | the engine holds every prompt; the record is still written in the owner's words in the pull request, now from a source that cannot be skipped |
| A session starts from `AGENTS.md`, the memory folder and whatever the agent chooses to read | it starts from context the engine assembled for the project and the open task, with the reason for each item |
| A long session is compacted by the client's own summary | the engine states what must survive |
| What a session learned lives in a memory file one agent wrote | it is a claim with a source, a time, and a predecessor it closed |
| Journals and pull requests | unchanged by this plan |

The first installation is this repository, with the installed build, before any other project (owner, 2026-12-17).

## 7. What the operator decides, in the UI

The owner, 2026-12-20, on the four decisions the first version of this section asked of them: "Shouldnt we offer UI that gives the operator the capability to make the decision". So none of these is decided once for everyone. Each is a setting the operator of an instance chooses in Connectome, stored in the engine as configuration with its revisions, and shown where its effect is seen.

| Setting | Choices | Default | Where the operator sees and changes it |
|---|---|---|---|
| What a session records | nothing; that it happened (metadata); its prompts and replies (content) | metadata | the Sessions view (X6) and the project's settings; each recorded item says under which choice it was kept |
| What a turn may become | nothing; proposed facts the operator accepts; facts kept without asking | proposed | the Sessions view, beside each proposed fact |
| How much the engine may add to a prompt | a byte budget, or off | a stated budget | beside what was injected and why |
| Whether a local copy of prompts is kept as well | on or off | on | the project's settings |
| How a hook reaches the engine | the loopback engine over HTTP, or the `rrflow` command | HTTP while an engine serves | the extension's page in settings |

What exists for this: the engine's scoped configuration has a user binding and a project configuration with revisions, previewed and applied (`project-configuration-preview`, `project-configuration-apply`, `configuration-effective-read`); Connectome has a settings window with a Serving tab. None of the five settings exists yet. They are part of X1 (the settings the operation obeys) and X6 (where they are chosen).

## 7.1 The same instance, hosted later

The owner, the same message: "eventually I should be able to choose to have a cloud instance [...] and then the user can sync their local instance with the commercial rrflow.ai instance and then see their new dashboard and views and now the ability to offer this to projects etc via the MCP and their auth and later they may create a token".

This plan builds the local half so that the hosted half is the same thing reached differently:

| The owner's step | What exists today | What it needs |
|---|---|---|
| A personal instance with tables, rows, columns and memories | tables, documents, relations and claims run ([checklist](engine-identity-owner-direction-20261130.md#2026-12-19-the-checklist-the-owner-asked-for)); memory is partial | X3 |
| A client reaches it through MCP with its own sign-in | `rrflow-mcp` reaches an embedded project or a loopback engine; the engine has principals, roles, sign-in bindings and credentials that are issued once and rotated | a credential a person creates for a client, in Connectome's access views (X4, X5) |
| A person creates a token for a project | credentials are rotated by an access change; no view issues one for a named use | the same access views |
| A hosted instance | none. rrflowDS has contracts and a simulator and serves nothing | the kernel contract's cloud tier (K15) |
| Local and hosted kept in step | none | K15; not planned here |
| The dashboard and views on the hosted instance | Connectome connects to any engine it is given an address and a sign-in for | nothing new in the views |

## 8. Not known

- The exact fields of the stop, compaction and session-end hook inputs, and whether a hook behaves the same in Cowork and in the desktop app's code tab: the documentation was read in parts by a delegated reader and says hooks "load" in Cowork without describing session titles there.
- Whether an HTTP hook's full field list covers what a stub needs.
- What the engine's context assembly costs on every prompt of a real session: 650 to 740 ms was measured on this repository on 2026-12-19, and the measurement plan is how it becomes visible.
- Whether ordinary chat can be reached at all: it ignores hooks and local MCP servers.
