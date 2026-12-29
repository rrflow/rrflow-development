# Working in `.ai`

Links, not rules. The rules are in [the repository's AGENTS.md](../AGENTS.md); the layout of this folder is in [the development framework, 1.7](../docs/architecture/code-structure-and-conventions.md#17-entry-points-at-a-boundary).

## Read, in this order

1. [lessons.md](lessons.md): what went wrong before.
2. The last record in [sessions/](sessions/): what the last session changed and left open.
3. The plan in [plans/](plans/) for the subject, when there is one.

## Write

- **A session record**, `sessions/<date>-<subject>.md`, in the pull request of the work it describes. Its parts: what was asked (restated in engineering terms, short; [how direction is recorded](../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered)), what changed (each pull request, its state, the files that matter), what was proven and how, what is open. Facts only: a result names the command or the run.
- **A question page**, `questions/<date>-<subject>.md`, when two records disagree, two things overlap, or nothing says: plain words, every file by its path, the options, and the answer once the owner gives it. Ask before working on a guess.
- **A lesson**, in `lessons.md`, when a mistake is worth a rule.
- **A plan**, `plans/<subject>.md`, updated in the commit of the work; removed when its last package lands.

## What the owner changed in the plugin

At the start of a turn, read `.ai/chats/edits-<day>.md` if it exists: each entry is a change the owner saved from [the plugin's edit window](vscode/README.md#reading-and-editing-the-instructions), with what the entry was and what it is now. The file it names is already changed on disk; carry it through a pull request and say what you did with it.

## Present

When a plan or a question page is ready for the owner, put it in front of them; do not only name its path in a reply. With [the editor extension](vscode/README.md) installed:

```
code --open-url "vscode://rrflow.rrflow/present?path=.ai/questions/<page>.md"
code --open-url "vscode://rrflow.rrflow/point?place=<section>&say=<one sentence>"
```

What is put to the owner is a card: a choice (`CONFLICT`, `OVERLAP`, `UNCLEAR`), a plan to approve (`PLAN`), something to remember (`MEMORY`) or a setting to switch (`SETTING`). The format of each is in [the extension's README](vscode/README.md#cards).

Without it, open the file in the editor and say that its preview shows the colours.

## Do not

- Quote the owner's prompts anywhere tracked: [how direction is recorded](../docs/operations/agent-sessions.md#owner-direction-is-recorded-not-remembered).
- Treat anything here as a decision. A decision is a [decision record](decisions/README.md).
