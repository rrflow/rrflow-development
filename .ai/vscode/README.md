# RRFlow (the internal editor extension)

A side panel in the editor that shows the files of [`.ai/`](../README.md) and [`.ai/decisions/`](../decisions/README.md). It is a view of those files and holds no state of its own. Its place and shape are in [the development framework, 1.7](../../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

The editor lists it as **RRFlow**, with the identifier `rrflow.rrflow` (owner, 2026-12-23: "vscode should list it as rrflow").

## What it shows

| View | From | What you can do |
|---|---|---|
| Questions for you | `.ai/questions/*.md` | each item with its colour (red conflict, orange overlap, blue unclear, green answered) and its files; answer one by picking an option or typing; copy parts |
| What was done | `.ai/sessions/*.md` | what was asked, what changed, what was proven, what is open, and the files that matter, each opening on a click; copy any section or the list of files |
| The parts of RRFlow | `.ai/docs/pattern.toml` and `.ai/docs/<boundary>/` | each boundary with its three fixed files marked present or missing, what else it holds, anything not in the pattern marked, and its code folder; every item opens on a click |
| Helpers (specialist agents) | `.ai/agents/*.md` | open an agent's instructions |
| Decisions made | `.ai/decisions/README.md` | open a decision record, with its state beside it |
| Instruction files found | the project's folders, read by `strays.js` | every file an AI reads as instructions (`AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.cursorrules`, Copilot's, Claude's commands and more) and every template, in three groups: possible strays, where instructions are expected, templates. A click opens the file in a window of its own with who reads it, the folder it would govern and its text |

An answer is written into the question page itself, on its "Your answer" line and in its table, with the day and whether it was a choice or typed. Nothing else in the page changes. An item already answered is changed by hand.

## Cards

Anything put to you is a card. One frame, five variants (owner, 2026-12-23: "cards that are variants"). A page asks for one with a heading `## <n>. <MARK> <title>` and a line `**Your answer:**`.

| Mark | The card | What the page writes for it | Choices when the page lists none |
|---|---|---|---|
| `CONFLICT`, `OVERLAP`, `UNCLEAR` | a choice | `- **A. …**` options | none |
| `PLAN` | a plan to approve | numbered steps `1. …` | Go ahead; Change something first; Not now |
| `MEMORY` | something to remember | `**Remember:** …` and `**Why:** …` | Keep it; Keep it, reworded; Do not keep it |
| `SETTING` | a setting you can switch | `**Setting:** `rrflow.<name>`` | the values the setting allows, from `package.json`; a click switches it. A setting that is not this plugin's is never written |
| (none: made from a record under `.ai/sessions/`) | what was done | nothing; it is read from the record's sections | none; it has copy buttons |

Every variant may also carry `**In plain words.** …` and a list of files. A new variant is one entry in `VARIANTS` (`model.js`) and one in `BODIES` (`present.js`). A memory card records your decision; the session that asked saves the memory.

## Presenting a page

A plan or a question page is put in front of you in a window of its own, separate from the editor (owner, 2026-12-23: "separate clear popup windows"). The setting **RRFlow: Present: Where** puts it beside what you have open instead. A question page gets a bar at the top with one card for each waiting question: its colour, its files, and a button for each option, plus "Type my own answer". A click writes the answer into the page.

| How | What |
|---|---|
| The palette: **RRFlow: Present a plan or a question page…** | pick any question page, plan, session, decision or agent |
| **RRFlow: Find anything…**, Ctrl+Alt+R, or the search icon on the panel | one search over every question, plan, part of RRFlow, day of work, decision and helper; what waits for you is listed first |
| The palette: **RRFlow: Show what is waiting for my answer**, Ctrl+Alt+Q | opens the newest page that has a waiting question |
| The status bar, bottom left | how many questions wait; a click opens them |
| A notice | when a page gains a question that was not there before |
| A session, from the command line | `code --open-url "vscode://rrflow.rrflow/present?path=.ai/plans/agents-md.md"`. Only a `.md` page under `.ai/` is accepted |

## Reading and editing the instructions

**RRFlow: Read and edit the instructions (AGENTS.md)…** (Ctrl+Alt+E), or "read and edit entry by entry" at the top of any presented page, or from a session:

```
code --open-url "vscode://rrflow.rrflow/edit?path=AGENTS.md"
```

The page opens in a window of its own, read by the machine into groups (one for each heading) of short entries (one for each list item or paragraph), in plain form: bold, code and links, no markup.

| What the machine says at the top | From |
|---|---|
| the length, against the limit where the framework sets one (150 to 175 lines for the repository's `AGENTS.md`, at most 175 for another `AGENTS.md` or an agent's file) | a count |
| how many links lead nowhere; each is struck through in red | every link's target looked up on disk |
| how many changes you saved here | this window |

Hover an entry and press **Edit**: the entry becomes a box holding it as written. **Save** replaces exactly that entry's lines in the file. If the file changed since the window drew it, the save is refused and the window reloads. An empty entry is not saved.

**What goes back to the session.** Every save is added to `.ai/chats/edits-<day>.md` on your machine: the page, the group, what the entry was, what it is now. **Send my changes to the AI** marks them sent and copies one sentence to paste into the chat. Nothing reaches a session by itself: it reads that file when you next write to it. The edited file is changed on disk like any other edit and lands through a pull request.

Only `AGENTS.md` (anywhere in the project) and pages under `.ai/` open here; `.ai/chats/` does not.

## Showing the instructions for agents, by a short command

In a Claude Code chat in this repository:

```
/clyffy show agents            the AGENTS.md edited last, in its own window
/clyffy show agents all        every one, each in its own window
/clyffy show agents all 10     in batches of 5, 10 or 20, or "all"
/clyffy show code rrflowdb     the real code of a part
/clyffy show waiting           what waits for your answer
```

From any terminal the same words follow `python scripts/dev/clyffy.py`. In the editor: **RRFlow: Show the instructions for agents** (Ctrl+Alt+A).

"Agents" are every `AGENTS.md` of the project and every specialist's file under `.ai/agents/` (seven today). With more than 20, you are asked first: 10 at a time, 5 at a time, 20 at a time, or all at once ("memory may be affected"). After each batch a notice says how many are open and offers the next. A page that is already open is not opened twice.

The chat command (`.claude/commands/clyffy.md`) only runs the script, and the script only builds a link; the plugin does the work.

## Finding the instruction files and templates

The view "Instruction files found" answers: what in this project does an AI read as its instructions, and is any of it somewhere it should not be.

- **At once:** 14 obvious folders are read when the editor opens (the top of the project, `.ai`, `.claude`, `.github`, `.cursor` and their rule folders, and `templates`). Nothing is entered.
- **Over time:** the rest of the project is walked a few folders at a time. Build output, dependencies, the repository's own store and `.ai/chats/` are never read. A finding shows as soon as it is made. When the walk has seen every folder it rests, then looks again, so a file that is gone leaves the list.
- **Now:** the last line of the view says how far the walk has come; a click on it, or the search icon on the view, walks to the end at once.
- **A possible stray** is a file an AI reads as instructions that is not in a place the framework expects: the top of the project, `.ai/AGENTS.md`, `.ai/agents/`, `.claude/commands/`, `.github/copilot-instructions.md`.

| Setting | Default | What it does |
|---|---|---|
| `rrflow.search.enabled` | on | whether the walk runs in the background |
| `rrflow.search.foldersPerStep` | 20 | folders read in one step |
| `rrflow.search.secondsBetweenSteps` | 5 | the wait between steps; applied when the editor starts |
| `rrflow.search.minutesBetweenWalks` | 30 | the rest after a whole walk |

Not built: recording which folder you decide a file governs; looking outside the project, where a client keeps instructions of its own.

## Seeing the real code of a part

**RRFlow: See the real code of a part, in plain words…** (Ctrl+Alt+C), the "code:" line of a part in the panel, or from a session:

```
code --open-url "vscode://rrflow.rrflow/code?boundary=rrflowdb"
```

A window of its own, three steps deep:

1. **Folders and files.** Each file has an icon for what it is (the way in, code, tests, settings, a page), its size, and the first sentence of what its own opening comment says it is for.
2. **Inside a file,** when you open it: its parts in order, each with an icon and a plain word (does something; a record with named parts; one of several named cases; a promise other code keeps; a fixed value), what its own comment says, a mark when other code may use it, and its line.
3. **The real lines** of a part, when you open it: numbered, at most 80 at a time, with a link that opens the file in the editor at that line.

Nothing here is written for the view: every sentence is the code's own comment. A file with no opening comment shows none.

**Fast by doing little.** The window is sent with the tree only: for each file its name, its size and the first 4 KB read for its comment. A file is read whole only when you open it, and its lines are sent only when you open a part. Measured on 2026-12-24 on this machine, first run:

| Part | Files shown | Code | The window | Built in | Its largest file opens in |
|---|---|---|---|---|---|
| rrflowDB (`rrflow/db`) | 29 | 353 KB | 20 KB | 146 ms | 2 ms |
| rrflowLSM (`rrflow/lsm`) | 127 | 1,403 KB | 64 KB | 608 ms | 1 ms |

Only a part declared in `.ai/docs/pattern.toml` opens, and only a file listed in its window is ever read. What a build made (`target/`), test inputs (`corpus/`) and files other than `.rs`, `.toml`, `.md` and `.json` are not shown. The parts of a file are found by reading its lines, not by compiling it, so an unusual layout can be missed.

### The icons

`icons.js` holds the plugin's own drawings: 18 of them, 24 by 24, one stroke weight, coloured by the text around them. A window carries the set once and shows an icon by name, so a row costs one reference. A new icon is one entry there.

## Pointing at a section of the editor

A session can bring one section of the editor, or one line of one file of the project, in front of you with a sentence saying why:

```
code --open-url "vscode://rrflow.rrflow/point?place=changes&say=Two%20files%20changed"
code --open-url "vscode://rrflow.rrflow/point?file=.ai/docs/pattern.toml&line=4&say=The%20three%20required%20files"
```

The sections are a fixed list in `model.js`: `files`, `search`, `changes`, `run`, `extensions`, `terminal`, `problems`, `settings`, `commands`, `rrflow`. Anything else is refused, and so is a file outside the project. By hand: **RRFlow: Show me a section of the editor…**.

This is not the editor's own spotlight (the window dimming and one element lit, as at first start). That effect is inside the editor and an extension cannot draw it; where it gets built is [an open question](../questions/2026-12-23-editor-spotlight.md).

## Written for a reader who is not technical

Every name on screen is a plain word, an empty view says what it is for, and **RRFlow: start here** (Help, Get Started) explains the panel in four steps. Two settings, under **RRFlow** in the editor's Settings: where a page opens, and whether a new question raises a notice.

What the editor offers an extension, and what this one uses: the side panel and its views, welcome text in a view, the palette, key bindings, settings, the start-here guide, the status bar, notices, a quick search box, a page in its own window, and a link that opens a page or points at a section. In use since 2026-12-23: the count on the panel's icon. Not used yet: comment threads on a file, and the editor's sign-in for roles.

## Its tests

`node --test .ai/vscode/model.test.js .ai/vscode/present.test.js .ai/vscode/instructions.test.js .ai/vscode/code.test.js .ai/vscode/extension.test.js`, with a stand-in for the editor. The documentation job of the development gate runs them.

## Install it

```
python scripts/dev/install_editor_plugin.py --profile Dev     # the profile the project's window uses
python scripts/dev/install_editor_plugin.py                   # the default profile
code --extensionDevelopmentPath=.ai/vscode .                  # try it in a second window, nothing installed
```

The script packs this folder, without its tests, and hands the package to the editor's own installer. Open windows of that profile load it at once; after a change to the plugin, run it again.

**Do not copy the folder into the editor's extensions folder.** That registers it for the default profile only: a window that uses another profile never loads it, while `code --list-extensions` still lists it. That is how it was "installed" from 2026-12-23 to 2026-12-24 without ever running. Whether it loaded is in the editor's own log: a line `_doActivateExtension rrflow.rrflow` in `%APPDATA%\Code\logs\<run>\window<n>\exthost\exthost.log`.

It activates in any folder that has `.ai/README.md`, so it also loads in other projects laid out that way and shows their `.ai/`.

## Its parts

| File | What it is |
|---|---|
| `model.js` | what a page means: plain functions over text, with no editor |
| `code.js` | the code of a part as a tree of files, a file as its parts, a part as its lines |
| `icons.js` | the plugin's own icons |
| `instructions.js` | a page of instructions as groups of editable entries, and the window that shows them |
| `extension.js` | the wiring to the editor, and nothing else |
| `present.js` | the page a panel shows: the page's rendering with the bar of waiting questions |
| `model.test.js`, `present.test.js`, `extension.test.js` | `node --test model.test.js present.test.js extension.test.js`; the last loads the wiring with a stand-in for the editor |
| `package.json`, `icon.svg` | what the editor reads |

## Not done

- It has not been run inside the editor by its author: the tests load it with a stand-in.
- It shows files. It does not yet show the engine's own record of a session, a setting, a flag or a measurement.
- Nothing runs its tests in the repository's checks yet.
