# RRFlow: AI work (the internal editor extension)

A side panel in the editor that shows the files of [`.ai/`](../README.md) and [`docs/decisions/`](../../docs/decisions/README.md). It is a view of those files and holds no state of its own. Its place and shape are in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

## What it shows

| View | From | What you can do |
|---|---|---|
| Questions for you | `.ai/questions/*.md` | each item with its colour (red conflict, orange overlap, blue unclear, green answered) and its files; answer one by picking an option or typing; copy parts |
| Sessions: what was done | `.ai/sessions/*.md` | what was asked, what changed, what was proven, what is open, and the files that matter, each opening on a click; copy any section or the list of files |
| Specialist agents | `.ai/agents/*.md` | open an agent's instructions |
| Decisions | `docs/decisions/README.md` | open a decision record, with its state beside it |

An answer is written into the question page itself, on its "Your answer" line and in its table, with the day and whether it was a choice or typed. Nothing else in the page changes. An item already answered is changed by hand.

## Run it

It is not installed for you. Two ways:

```
code --extensionDevelopmentPath=.ai/vscode .        # try it in a second window, nothing installed
```

or copy this folder into the editor's extensions folder as `rrflow-internal.rrflow-ai-work-0.0.1` and restart the editor.

## Its parts

| File | What it is |
|---|---|
| `model.js` | what a page means: plain functions over text, with no editor |
| `extension.js` | the wiring to the editor, and nothing else |
| `model.test.js`, `extension.test.js` | `node --test model.test.js extension.test.js`; the second loads the wiring with a stand-in for the editor |
| `package.json`, `icon.svg` | what the editor reads |

## Not done

- It has not been run inside the editor by its author: the tests load it with a stand-in.
- It shows files. It does not yet show the engine's own record of a session, a setting, a flag or a measurement.
- Nothing runs its tests in the repository's checks yet.
