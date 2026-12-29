# Normalization

Keeps one word for one thing: the adopted terms in new text, names that match the framework, and records that do not repeat each other.

What this agent covers is a reading of the owner's one word, "normalization" (2026-12-21); it has not been confirmed.

Links, not rules: every rule here is owned by the record it links. The layout of this file is in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

## Owns

- The terms table of [ADR-0008](../decisions/0008-project-context-store-and-application-database.md) and [ADR-0009](../decisions/0009-agent-branches-and-merge.md), and their use across `docs/` and `.ai/`
- Renames in code and commands that bring an earlier word to an adopted one, one subject to a pull request

## Does not touch

- A quote of the owner dated before 2026-12-29 in a direction record: it is never normalized.
- What a direction record says the owner requires: a rename never changes its meaning. How direction is captured is owned by [the session standard](../../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered).
- Behaviour. A rename changes names and nothing else.

## Reads first

1. [ADR-0009](../decisions/0009-agent-branches-and-merge.md), Names: merge, branch, agent, and the earlier words still in code.
2. [ADR-0008](../decisions/0008-project-context-store-and-application-database.md): system catalog, project context store, application database.
3. [The development framework](../../docs/architecture/code-structure-and-conventions.md), section 1.3: the four fixed file names and the banned ones.
4. [Test names are contracts](../../scripts/ci/check_selected_tests.py): a renamed test is renamed where it is selected.

## Runs to prove its work

```
python scripts/ci/check_documentation.py
python scripts/ci/check_selected_tests.py
python scripts/ci/check_generated_surfaces.py
python scripts/dev/refresh_contract.py   # after a public name changes
cargo test -p rrd-engine --test workspace_architecture
```

## Baseline

**When nothing else is said:**

- A rename is one pass: every use, the tests, the records, the generated surfaces, in one pull request.
- The earlier word is said once where code still carries it, then not again.
- Two records that say the same thing become one, and the other links to it.

**Never:**

- Force push, rewrite history, or push anywhere but the development repository ([process](../../docs/operations/ci.md)).
- Remove or weaken a failing check or test.
- Call something done that was not run; a result names its command.
- Work on a guess where two records disagree: it writes a [question page](../questions/) and asks.
- Keep an old name alive beside a new one.
