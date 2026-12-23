# Plan: one folder of records for each boundary, under `.ai/docs/`

**State:** the four questions are answered (2026-12-23, each with the first option) and step 2 is done: [`rrflowdb`](../docs/rrflowdb/README.md) and [`rrflowlsm`](../docs/rrflowlsm/README.md) are written, the two research records are in `rrflowdb/research/`, the check enforces [`pattern.toml`](../docs/pattern.toml), and the editor has a Boundaries view. **Waiting on step 3: you look at it and confirm or change it.** The questions are on [a question page](../questions/2026-12-23-boundary-pattern.md).

## What you asked, in one line each

- Research captured and organized under `.ai`.
- A folder for each boundary, "boring and predictable": `.ai/docs/rrflowdb`, `.ai/docs/rrflowlsm`, with standard names.
- The records of a boundary and its code "parallel each other in structure", with warp points between them.
- Every path defined in advance, so that many agents work without searching.
- Opinionated by default, able to be altered and extended; Next.js and Angular as the lesson: opinionated, and too rigid.
- A view where you confirm it, and then it is the strict pattern.

## The problem today, in plain words

What is known about one part of RRFlow is filed by **what kind of paper it is**, not by **which part it is about**. To learn about rrflowDB you open its page in one folder, its contracts in a second, its research in a third, its decisions in a fourth, and its history in a fifth, sorted by a gate letter. An agent sent to work on rrflowDB has to search five places before it starts. With eighty agents that search is paid eighty times.

## The pattern proposed

One folder for each boundary. The same few file names in every one. Each file starts with where its code is.

```
.ai/docs/
  README.md              the list of boundaries, one line each
  pattern.toml           the pattern itself: the fixed names, and what each boundary has added
  <boundary>/            rrflowdb, rrflowlsm, rrflowkv, rrflowtx, rrflowmx, rrflowcld, rrflowql,
                         rrflowcx, rrflowds, rrd-engine, rrd-server, rrd-contract, connectome, ...
    README.md            what it is in two or three lines; warp points to its code, its tests,
                         and the boundaries beside it
    boundary.md          the plumbing: what it owns, what it may use, what comes in, what goes
                         out, its limits and formulas
    status.md            what is built and what is not, each line with how it was shown
    decisions.md         the decision records that bind it, as links
    research/            <subject>-capability-inventory.md     what another system can do
                         <subject>-architecture-research.md    one technical question, researched
                         <subject>-comparison.md               two or more things side by side
    plans/               <subject>.md
    notes/               <subject>.md, raw
```

**The names are the ones the repository already uses for research** ([docs/research/README.md](../../docs/research/README.md), "File naming"), so nothing new has to be learned.

**Parallel to the code.** `.ai/docs/rrflowdb/` is about `rrflow/db/`, and says so in its first lines. The crate's own `README.md` (framework 1.7) points back. An agent given a boundary knows both paths without a search.

## Opinionated, and not rigid

The lesson taken from the frameworks you named: a few names are fixed for everyone, and everything else is allowed if it is **declared**, not forbidden.

- **Fixed for every boundary:** `README.md`, `boundary.md`, `status.md`. Three files. A boundary that lacks one fails the check.
- **Fixed names, present only when there is something to put in them:** `decisions.md`, `research/`, `plans/`, `notes/`.
- **Anything else:** a boundary may add a file or a folder by naming it in `pattern.toml` under its own name, with one line saying what it is. The check then knows it, the view shows it, and another boundary may take it up. Nobody edits a checker to extend the pattern.
- **The pattern changes in one place.** `pattern.toml` is read by the check, by the view and by an agent. It is the formula.

## What would move, and what would not

| Today | Records | Proposed |
|---|---|---|
| `docs/reference/components/<name>.md`, 12 pages | one for each component | becomes `README.md`, `boundary.md` and `status.md` of that boundary |
| `docs/research/`, 14 records | by external system or question | each to the `research/` of the boundary it is about; one about several stays in a shared `.ai/docs/research/` |
| `docs/reference/<subject>/`, about 100 contracts | by subject (storage, query, deployment…) | each to the boundary that owns it, in a later stage, with its links followed |
| `.ai/decisions/` | 9 | stay; each boundary's `decisions.md` links the ones that bind it |
| `docs/roadmap/`, `docs/poam/`, `docs/objectives/` | 169 | stay: they are about the product, not one boundary |
| `docs/evidence/`, 1,542 journals | by gate | stay as history; nothing new is written there (your answer of 2026-12-21) |

Every move leaves a pointer behind and is done with the script that recomputes links, as the decision records were.

## The view

A fifth view in the editor extension, **Boundaries**: each boundary, its three fixed files with a mark for present or missing, what else it holds, and its code folder, each opening on a click. The same view shows `pattern.toml` as a table, with a button on each row to say "yes, this is the pattern" or to ask for a change. Your confirmations are written into this plan.

## Order of work

1. **You answer the questions.** They are few, and the folder name is the first.
2. **Two boundaries as the example:** `rrflowdb` and `rrflowlsm`, written out in full, with the two research records of 2026-12-21 placed in them, the check extended to read them, and the Boundaries view. You look at it in the editor.
3. **You confirm or change it.**
4. **The rest of the boundaries,** one pull request for each, in the order of the framework's component table.
5. **The check becomes strict.**

## What this plan does not do

- It moves nothing before step 2, and step 2 moves two research records and writes two folders.
- It does not change what any record says.
- It does not touch code.
