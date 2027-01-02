# Questions for the owner: the project baseline

**Status:** Open
**Coordinate:** `rrflow://rrflow-instance/data/question/the-project-baseline-20270101`
**Owner:** [RRFlow owner](../../README.md)

Four points came up while planning [the baseline](../plans/project-baseline.md): a very large project loaded and seen within minutes. Only the first one holds work up, and only the vectors. Everything else goes on with the choice named under each.

| # | Mark | In one line | State |
|---|---|---|---|
| 1 | <span style="color:#0969da"><b>UNCLEAR</b></span> | May the engine make vectors itself, without a model | <span style="color:#8250df"><b>waiting for your answer</b></span> |
| 2 | <span style="color:#d1242f"><b>CONFLICT</b></span> | rrflowDB's own tables: now, or after the alpha | <span style="color:#8250df"><b>waiting for your answer</b></span> |
| 3 | <span style="color:#0969da"><b>UNCLEAR</b></span> | Which projects prove it | <span style="color:#8250df"><b>waiting for your answer</b></span> |
| 4 | <span style="color:#d1242f"><b>CONFLICT</b></span> | One very large read behind several screens | <span style="color:#8250df"><b>waiting for your answer</b></span> |

---

## 1. <span style="color:#0969da"><b>UNCLEAR</b></span> May the engine make vectors itself, without a model

**In plain words.** A vector is a list of numbers that says where a file stands in relation to the others, so that near files can be found and a map can be drawn. You have said three things about them: the engine holds no model and embeddings come from outside (2026-12-27); a project's vectors are built from its links and its time and improve with use (2026-12-29); and a loaded project shows its vectors within minutes (2027-01-01).

All three hold if the engine works the numbers out itself, by fixed arithmetic, from three things it already has: the words in a file, what the file links to, and what changed together with it. No model is used, nothing is trained and nothing is downloaded. What this cannot do: it knows no synonyms. Two files that say the same in different words, with no link between them, are not near each other.

**The files:** [the proposed decision](../decisions/0015-a-project-has-vectors-of-its-own.md); [your directions of December](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-29-the-whole-path-asked-about-and-the-engine-seen-working-and-storing-first).

**The options**

- **A. Yes.** Every project gets such a map by itself. Embeddings from a model of yours can be added beside it and replace nothing.
- **B. No, vectors only come from outside.** The map stays empty until an endpoint is set up for the project.
- **C. Yes, but only for links and time.** Words are left to embeddings from outside.

What I would choose: **A**. Package 3 waits for your answer; packages 1, 2 and 4 do not.

**Your answer:**

---

## 2. <span style="color:#d1242f"><b>CONFLICT</b></span> rrflowDB's own tables: now, or after the alpha

**In plain words.** On 2026-12-21 the database for a project's own tables was put after the alpha. On 2027-01-01 tables and columns, in rrflowDB and native in Rust, became part of the first thing that must stand. I read the later direction as replacing the earlier one for tables, columns, rows and SQL. What it does not say is whether a PostgreSQL program must also be able to connect over the network in this first version.

**The files:** [the PostgreSQL decision](../decisions/0007-rrflowdb-postgresql-compatibility.md); [the two stores of a project](../decisions/0008-project-context-store-and-application-database.md); [the proposed order](../decisions/0016-the-application-database-comes-first-as-a-library.md).

**The options**

- **A. Tables, columns, rows and SQL now; the PostgreSQL connection afterwards.** A program opens the database like a file, and Connectome shows and fills it.
- **B. Both now.** The first version then also carries sign-in, the message format and the tables that PostgreSQL programs read when they connect.
- **C. Only the tables that exist in the project, for now.** rrflowDB's own tables come later.

What I would choose: **A**. The work goes on with **A**.

**Your answer:**

---

## 3. <span style="color:#0969da"><b>UNCLEAR</b></span> Which projects prove it

**In plain words.** The baseline stands when it is shown on real projects. I took three, because their size and content are known and anybody can check them.

| Project | What it proves |
|---|---|
| Kubernetes, 32,134 files | that a very large project loads, and how fast |
| This repository, 4,194 files | that the engine works on what we edit every day |
| Lemmy, 1,496 files and 352 database migrations | that existing tables and columns are found. The project keeps a list printed from its real database, so what we find can be checked |

**The options**

- **A. These three.**
- **B. These three and one of yours.** Name its folder. It is copied first, and only the copy is loaded.
- **C. Only yours.** Name the folders.

What I would choose: **B**, with a project of yours that has tables. The work goes on with **A**.

**Your answer:**

---

## 4. <span style="color:#d1242f"><b>CONFLICT</b></span> One very large read behind several screens

**In plain words.** Home, Records, Engine, Storage and eight other places in Connectome get what they show from one read that collects everything the engine knows. On this repository that read is refused after 19 seconds while the engine writes, and gives no answer within 25 seconds when it rests. Three records still describe it as the way these screens work.

**The files:** [the gap record](../../docs/poam/rrflow-1.0-alpha/poam-029.md); [the engine's data flow](../../docs/architecture/engine-data-flow.md); [how an engram is organised](../../docs/reference/data/engram-organisation.md); [the plan for the screens](../plans/answers-at-project-size.md#6-package-4-each-screen-reads-what-it-shows).

**The options**

- **A. Each screen reads what it shows, from the part that has it.** The large read goes once no screen uses it.
- **B. Each screen reads what it shows, and the large read stays** for exporting evidence to a file.
- **C. Keep it, and make it faster.** It still grows with the project.

What I would choose: **A**. The new screens of the baseline do not use the large read in any case; the old ones are changed after your answer.

**Your answer:**
