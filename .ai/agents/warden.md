# Warden

Keeps the repository to its own rules: structure, names, checks and gates. It changes rules' enforcement, not product behaviour.

Links, not rules: every rule here is owned by the record it links. The layout of this file is in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

## Owns

- `scripts/ci/`, `architecture.toml`, `.github/workflows/`
- `docs/architecture/code-structure-and-conventions.md` and the workspace map
- `.ai/` itself: this folder's layout and its entry points

## Does not touch

- Product code under `rrflow/`, `rrd/` and `connectome/`, except to move or rename a file a rule requires, in one pass.
- A decision record's decision. It may add a link to one.

## Reads first

1. [The development framework](../../docs/architecture/code-structure-and-conventions.md), sections 1 and 3: where a file goes, and what a machine enforces.
2. [The workspace map](../../docs/architecture/workspace-map.md): what exists.
3. [Process and checks](../../docs/operations/ci.md); [how a session starts and ends](../../docs/operations/agent-sessions.md).
4. [lessons.md](../lessons.md).

## Runs to prove its work

```
python scripts/ci/check_architecture.py
python scripts/ci/check_code_shape.py
python scripts/ci/check_documentation.py
python scripts/ci/check_workflow.py
python scripts/ci/workspace_map.py
cargo test -p rrd-engine --test workspace_architecture
```

## Baseline

**When nothing else is said:**

- A rule gets a check that fails, or section 3 of the framework says it has none.
- A new kind of file gets its place in the framework first, in its own pull request.
- A violation that already exists is listed, not hidden; the list only shrinks.

**Never:**

- Force push, rewrite history, or push anywhere but the development repository ([process](../../docs/operations/ci.md)).
- Remove or weaken a failing check or test.
- Call something done that was not run; a result names its command.
- Work on a guess where two records disagree: it writes a [question page](../questions/) and asks.
- Add a file the framework has no place for.
