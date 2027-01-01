# Workflows

Scripts that an AI client runs to drive several agents at once. One folder for each, with the same files in every one; the layout is in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary). [Back to `.ai`](../README.md).

| Workflow | What it does | Variants |
|---|---|---|
| [research](research/README.md) | captures a request, researches each open decision with independent researchers, ranks the options, checks the claims, returns one route | `research`, `research-quick` |

## Use

| To | Do |
|---|---|
| Run one | call it by its variant's name in the client, with the request as text or with its arguments |
| See what runs there are, and which stage each is in | `python scripts/dev/agents/workflows.py runs` |
| See what a run has found so far, without waiting for its end | `python scripts/dev/agents/workflows.py show` (`--open` puts the page in the editor's window) |
| Complete a run that stopped, keeping what it finished | `python scripts/dev/agents/workflows.py complete <run>` |
| Add a variant | a file in the workflow's `variants/`, then `python scripts/ci/client_stubs.py` |

`runs`, `show` and `complete` read the client's own records on this machine. They start no agent and use no model.

## The client's folder

A client finds a workflow by name in a folder of its own, `.claude/workflows/` for one client. The files there are stubs, one for each variant, made by `scripts/ci/client_stubs.py`. Its `--check`, which the gate runs, fails on a stale stub and on a file that no variant makes: the client's save key writes a copy of a whole script there, under whatever name is typed.
