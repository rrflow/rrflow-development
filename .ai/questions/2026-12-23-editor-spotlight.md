# Questions for the owner: the editor's spotlight, extended for AI

**Status:** Open
**Coordinate:** `rrflow://rrflow-instance/data/question/editor-spotlight-20261223`
**Owner:** [RRFlow owner](../../README.md)

You said: "the internal UI effects like when you first start vscode it had focus effects for sections of VSCODE we want to extend and build off that to have vscode funationality exposed and made available easily for AI". What was read is in [the direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md).

| # | Mark | In one line | State |
|---|---|---|---|
| 1 | <span style="color:#d1242f"><b>CONFLICT</b></span> | Where the real focus effect is built | <span style="color:#1a7f37"><b>answered 2026-12-23</b></span> (typed in the session) |
| 2 | <span style="color:#0969da"><b>UNCLEAR</b></span> | Which of the editor's functions an AI gets first | <span style="color:#8250df"><b>waiting for your answer</b></span> |

---

## 1. <span style="color:#d1242f"><b>CONFLICT</b></span> Where the real focus effect is built

**In plain words.** The effect you mean (the window dims and one section lights up with a short explanation) is built inside the editor itself. An add-on like ours is not allowed to draw it. So what you want and what an add-on may do disagree, and one of three things has to give.

**The files**

- [The extension](../vscode/README.md): what it can do today, including pointing at a section without the dimming.
- [The direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md): what was read in the editor.

**The options**

- **A. In your own editor (devforge).** Add the effect there with a door an AI can call: "light up this section and say this". The real effect, fully ours. It only works in your editor, and your editor's source does not have the effect yet, so it is built or brought in first.
- **B. Stay an add-on for the standard editor.** Keep what is built today: the section comes forward and a notice explains it. No dimming, no highlight. Works everywhere, today.
- **C. Both.** The add-on asks the editor whether the real effect is there; in your editor it uses it, in the standard editor it falls back to B.

What I would choose: **C**, starting with B, which is built, and adding A in devforge as its own piece of work.

**Your answer:** <span style="color:#1a7f37"><b>B, a plugin, in the owner's words: "so just have a true plugin that allows us to have UI that triggers for plans, memories, or multiple choice and invests up fornt effort to have it become cards that are variants"</b></span> (2026-12-23, typed in the session).

---

## 2. <span style="color:#0969da"><b>UNCLEAR</b></span> Which of the editor's functions an AI gets first

**In plain words.** "Made available easily for AI" can mean many things. Each one is a door an AI can use, and each door should be on a list you can see and switch off.

**The files**

- [The extension's entry file](../vscode/extension.js): the doors that exist: present a page, show what is waiting, point at a section or a line.

**The options**

- **A. Show and explain.** Point at sections and lines, open a page, walk you through a change step by step. The AI shows; you act.
- **B. Show, and also read.** A, and the AI can ask the editor what you have open, what is selected, and what problems it lists.
- **C. Show, read, and act.** B, and the AI can run a listed set of the editor's commands (open a comparison, run a task, start a search), each one switchable in Settings.

What I would choose: **B** first, then **C** one command at a time.

**Your answer:** <span style="color:#8250df"><b>waiting for your answer</b></span>
