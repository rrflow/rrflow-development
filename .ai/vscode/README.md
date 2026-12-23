# RRFlow (the internal editor extension)

A side panel in the editor that shows the files of [`.ai/`](../README.md) and [`.ai/decisions/`](../decisions/README.md). It is a view of those files and holds no state of its own. Its place and shape are in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

The editor lists it as **RRFlow**, with the identifier `rrflow.rrflow` (owner, 2026-12-23: "vscode should list it as rrflow").

## What it shows

| View | From | What you can do |
|---|---|---|
| Questions for you | `.ai/questions/*.md` | each item with its colour (red conflict, orange overlap, blue unclear, green answered) and its files; answer one by picking an option or typing; copy parts |
| Sessions: what was done | `.ai/sessions/*.md` | what was asked, what changed, what was proven, what is open, and the files that matter, each opening on a click; copy any section or the list of files |
| Boundaries | `.ai/docs/pattern.toml` and `.ai/docs/<boundary>/` | each boundary with its three fixed files marked present or missing, what else it holds, anything not in the pattern marked, and its code folder; every item opens on a click |
| Specialist agents | `.ai/agents/*.md` | open an agent's instructions |
| Decisions | `.ai/decisions/README.md` | open a decision record, with its state beside it |

An answer is written into the question page itself, on its "Your answer" line and in its table, with the day and whether it was a choice or typed. Nothing else in the page changes. An item already answered is changed by hand.

## Presenting a page

A plan or a question page is put in front of you in a panel of its own, beside what you have open. A question page gets a bar at the top with one card for each waiting question: its colour, its files, and a button for each option, plus "Type my own answer". A click writes the answer into the page.

| How | What |
|---|---|
| The palette: **RRFlow: Present a plan or a question page…** | pick any question page, plan, session, decision or agent |
| The palette: **RRFlow: Show what is waiting for my answer** | opens the newest page that has a waiting question |
| The status bar, bottom left | how many questions wait; a click opens them |
| A notice | when a page gains a question that was not there before |
| A session, from the command line | `code --open-url "vscode://rrflow.rrflow/present?path=.ai/plans/agents-md.md"`. Only a `.md` page under `.ai/` is accepted |

## Run it

It is not installed for you. Two ways:

```
code --extensionDevelopmentPath=.ai/vscode .        # try it in a second window, nothing installed
```

or copy this folder into the editor's extensions folder as `rrflow.rrflow-0.0.1` and restart the editor.

## Its parts

| File | What it is |
|---|---|
| `model.js` | what a page means: plain functions over text, with no editor |
| `extension.js` | the wiring to the editor, and nothing else |
| `present.js` | the page a panel shows: the page's rendering with the bar of waiting questions |
| `model.test.js`, `present.test.js`, `extension.test.js` | `node --test model.test.js present.test.js extension.test.js`; the last loads the wiring with a stand-in for the editor |
| `package.json`, `icon.svg` | what the editor reads |

## Not done

- It has not been run inside the editor by its author: the tests load it with a stand-in.
- It shows files. It does not yet show the engine's own record of a session, a setting, a flag or a measurement.
- Nothing runs its tests in the repository's checks yet.
