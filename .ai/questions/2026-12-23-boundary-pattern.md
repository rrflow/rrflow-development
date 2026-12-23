# Questions for the owner: the folder for each boundary, and what rrflowDB is

These come from your message of 23 December. The proposal they belong to is [the plan](../plans/boundary-docs.md).

| # | Mark | In one line | State |
|---|---|---|---|
| 1 | <span style="color:#0969da"><b>UNCLEAR</b></span> | What a boundary's folder is called | <span style="color:#1a7f37"><b>answered 2026-12-23: A</b></span> (asked as a choice) |
| 2 | <span style="color:#0969da"><b>UNCLEAR</b></span> | The three files every boundary must have | <span style="color:#1a7f37"><b>answered 2026-12-23: A</b></span> (asked as a choice) |
| 3 | <span style="color:#d1242f"><b>CONFLICT</b></span> | What rrflowDB is | <span style="color:#1a7f37"><b>answered 2026-12-23: A</b></span> (asked as a choice) |
| 4 | <span style="color:#bc4c00"><b>OVERLAP</b></span> | Whether the records that exist move into the new folders | <span style="color:#1a7f37"><b>answered 2026-12-23: A</b></span> (asked as a choice) |
| 5 | <span style="color:#0969da"><b>UNCLEAR</b></span> | Whether the two example folders are the pattern | <span style="color:#8250df"><b>waiting for your answer</b></span> |

---

## 1. <span style="color:#0969da"><b>UNCLEAR</b></span> What a boundary's folder is called

**In plain words.** You wrote `.ai/docs/rrflowdb` and `.ai/docs/rrflowlsm`. The code for those is in `rrflow/db` and `rrflow/lsm`. You also said the records and the code should "parallel each other in structure". Those two wishes give slightly different folder names.

**The files**

- The code: [rrflow/db/](../../rrflow/db/Cargo.toml), [rrflow/lsm/](../../rrflow/lsm/Cargo.toml).
- The rule for code folders: [the framework](../../docs/architecture/code-structure-and-conventions.md), section 1.1.

**The options**

- **A. The product's name, as you wrote it:** `.ai/docs/rrflowdb`, `.ai/docs/rrflowlsm`, `.ai/docs/rrd-engine`. One level, the name a person says. Each folder's first line gives its code path.
- **B. The code's path, exactly:** `.ai/docs/rrflow/db`, `.ai/docs/rrflow/lsm`, `.ai/docs/rrd/engine`. Two levels, the same shape as the code.

What I would choose: **A**. It is what you wrote, and it is the name used everywhere else in the records.

**Your answer:** <span style="color:#1a7f37"><b>A, the product's name: `.ai/docs/rrflowdb`</b></span> (2026-12-23, asked as a choice).

---

## 2. <span style="color:#0969da"><b>UNCLEAR</b></span> The three files every boundary must have

**In plain words.** The pattern needs a small number of files that every boundary has, so that an agent always knows where to look. I propose three. Everything else has a fixed name but is only there when there is something to put in it.

**The files**

- [The plan](../plans/boundary-docs.md), "The pattern proposed".

**The options**

- **A. Three, as proposed:** `README.md` (what it is, and where its code is), `boundary.md` (the plumbing: what it owns, what it may use, what comes in and goes out), `status.md` (what is built and what is not).
- **B. One:** `README.md` holds all three parts as headings.
- **C. Other names or another set.** You say which.

What I would choose: **A**. A short `README.md` is what an agent reads first; the plumbing and the status change at different speeds and are read for different reasons.

**Your answer:** <span style="color:#1a7f37"><b>A, three files: `README.md`, `boundary.md`, `status.md`</b></span> (2026-12-23, asked as a choice).

---

## 3. <span style="color:#d1242f"><b>CONFLICT</b></span> What rrflowDB is

**In plain words.** Three records describe rrflowDB, and they do not match.

- Your table says it sits on top and unites everything: documents, graph, relational, text search, vector search.
- The code today is small: a coordinator, backup, archive, and the merge of branches. The big pieces your table gives it (the commit, the repositories, the keys) are still in rrflowKV, and five parts that should be beneath it depend on it.
- The decision of 21 December adds that a project has a context store, an application database and a system catalog.

So before its folder is written: what is inside the line called rrflowDB?

**The files**

- [docs/reference/components/rrflowdb.md](../../docs/reference/components/rrflowdb.md): "The layering is upside down against the table".
- [.ai/decisions/0008-project-context-store-and-application-database.md](../decisions/0008-project-context-store-and-application-database.md).
- The code: [rrflow/db/src/](../../rrflow/db/Cargo.toml).

**The options**

- **A. rrflowDB is the database as a whole, as a caller sees it.** It owns: the system catalog (which stores a project has); the commit across kinds of data; backup, restore and archive; branches and their merge; later the PostgreSQL surface. It does not own: bytes on disk (rrflowLSM), keys (rrflowKV), time and conflicts (rrflowTX), the language (rrflowQL), working memory (rrflowMX), cold history (rrflowCLD). Both stores of a project are rrflowDB databases.
- **B. rrflowDB is only the application database,** the PostgreSQL-compatible one. The project context store is a different part with its own name.
- **C. Something else.** You say what.

What I would choose: **A**. It matches your table, and it gives one owner to the things that need more than one store to be right.

**Your answer:** <span style="color:#1a7f37"><b>A, rrflowDB is the database as a whole</b></span> (2026-12-23, asked as a choice).

---

## 4. <span style="color:#bc4c00"><b>OVERLAP</b></span> Whether the records that exist move

**In plain words.** About 130 records describe components today, filed by kind under `docs/`. If only new records go into the new folders, there will be two places to look for years.

**The files**

- [The plan](../plans/boundary-docs.md), "What would move, and what would not".

**The options**

- **A. Move them, in stages,** one boundary to a pull request, each leaving a pointer behind. The roadmap, the open gaps and the old journals stay where they are.
- **B. Only new records go in the new folders.** The old ones stay and are linked from each boundary's `README.md`.
- **C. Move everything at once.**

What I would choose: **A**, after you have confirmed the pattern on the two example boundaries.

**Your answer:** <span style="color:#1a7f37"><b>A, move them in stages</b></span> (2026-12-23, asked as a choice).

---

## 5. <span style="color:#0969da"><b>UNCLEAR</b></span> Whether the two example folders are the pattern

**In plain words.** Two parts of RRFlow now have a folder written the way you chose: three files each, with links to the code. Before the other parts are written the same way, you look at these two and say whether this is what you want. Nothing else is written until you answer.

**The files**

- [rrflowDB: what it is](../docs/rrflowdb/README.md), [its plumbing](../docs/rrflowdb/boundary.md), [what is built](../docs/rrflowdb/status.md)
- [rrflowLSM: what it is](../docs/rrflowlsm/README.md), [its plumbing](../docs/rrflowlsm/boundary.md), [what is built](../docs/rrflowlsm/status.md)
- [The pattern itself](../docs/pattern.toml)

**The options**

- **A. Yes, this is the pattern.** Write the other parts the same way, one at a time.
- **B. Nearly. Keep the three files, but change what goes in them.** Say what in your own words.
- **C. No. The files or their names should change.** Say what in your own words.

What I would choose: this one is yours; I have no preference to offer.

**Your answer:** <span style="color:#8250df"><b>waiting for your answer</b></span>
