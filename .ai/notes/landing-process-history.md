# Why work lands as one branch and one pull request

A raw note. It decides nothing. The rules it explains are owned by [CI and runner operations](../../docs/operations/ci.md) and [the AI agent session standard](../../docs/operations/agent-sessions.md).

Copied word for word from [`AGENTS.md`](../../AGENTS.md), the pre-release block, on 2026-12-24 (step 1 of [the plan](../plans/agents-md.md)):

> Why: by 2026-11-14 this repository had 35 worktrees, 172 local branches, 8
> stashes and 81 archived refs, and the owner could not tell which checkout held
> the real work. Between 2026-08-20 and 2026-09-15, 442 commits reached `main`
> without candidate CI. Both failures had the same cause: the process was prose
> that a machine did not enforce. The ruleset and the checks below are the
> process; this block only names it.
