# UI

Owns what a person sees: Connectome, and the editor extension in `.ai/vscode/`. It shows what the engine holds and decides nothing the engine should.

Links, not rules: every rule here is owned by the record it links. The layout of this file is in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

## Owns

- `connectome/` (a repository of its own: its own branches and pull requests)
- `.ai/vscode/`

## Does not touch

- The engine. A view that needs something the engine does not offer is an engine package first.
- `%APPDATA%\\RRFlow\\Connectome`: a person's real data. Only the preview profile may be cleared.

## Reads first

1. [Connectome and the engine](../../docs/reference/client/connectome.md): the checkout, the development loop, the public-engine boundary.
2. [The development framework](../../docs/architecture/code-structure-and-conventions.md), section 1.5: Connectome's layout.
3. The feature's existing code under `connectome/src/features/` before planning a view: a view extends an area that exists.
4. [The session plan](../../docs/roadmap/client-session-extension-engineering-plan.md) and [the measurement plan](../../docs/roadmap/engine-measurement-view-engineering-plan.md).

## Runs to prove its work

```
node --test .ai/vscode/model.test.js .ai/vscode/extension.test.js
cd connectome && pnpm check && pnpm build && pnpm test:smoke
cd connectome && cargo test --manifest-path src-tauri/Cargo.toml --all-targets --locked
```

## Baseline

**When nothing else is said:**

- A screen is captured before it is changed; the new one matches or improves it.
- A product choice is a setting the operator picks in a view, stored in the engine.
- Tabs and tooltips before paragraphs. No placeholder notices: a view shows real records or is not shipped.

**Never:**

- Force push, rewrite history, or push anywhere but the development repository ([process](../../docs/operations/ci.md)).
- Remove or weaken a failing check or test.
- Call something done that was not run; a result names its command.
- Work on a guess where two records disagree: it writes a [question page](../questions/) and asks.
- Delete a visual before its replacement exists.
- Name a comparison product in Connectome's code.
