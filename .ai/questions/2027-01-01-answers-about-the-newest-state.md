# Questions for the owner: answers about the newest state

**Status:** Open
**Coordinate:** `rrflow://rrflow-instance/data/question/answers-about-the-newest-state-20270101`
**Owner:** [RRFlow owner](../../README.md)

Two points came up while planning [answers at the size of a real project](../plans/answers-at-project-size.md), package 1. The work goes on with the choice named under each one. Both can be changed afterwards without making a store again.

| # | Mark | In one line | State |
|---|---|---|---|
| 1 | <span style="color:#0969da"><b>UNCLEAR</b></span> | What a count or a total must prove | <span style="color:#8250df"><b>waiting for your answer</b></span> |
| 2 | <span style="color:#d1242f"><b>CONFLICT</b></span> | Whether a statement may leave out the time | <span style="color:#8250df"><b>waiting for your answer</b></span> |

---

## 1. <span style="color:#0969da"><b>UNCLEAR</b></span> What a count or a total must prove

**In plain words.** Each commit keeps two things for a row: its full history, which is sealed so that any change to it is noticed, and one copy of the row as it is now, which is not sealed. Today every answer is worked out from the sealed history of every row in the table. That is why counting this repository's 74,493 symbols is refused. Reading the copies takes about a sixth of the work.

Each row you get back is still checked against its sealed history, whatever you choose. The question is only about the rows you do not see: those behind a count, a sum or a group, and those a filter passed over.

**The files:** [the research](../docs/rrflowdb/research/relational-store-architecture-research.md), which leaves this to you; [the plan](../plans/answers-at-project-size.md), decision 3.

**The options**

- **A. Totals come from the copies, and the plan of the answer says so.** A pass over a whole table also checks that it met as many copies, and as many bytes, as the commits say there are. `rrflow verify --level full` counts every table again from its sealed history whenever you ask.
- **B. As A, and each commit also keeps a fingerprint of the whole table.** A pass over the whole table compares it, so a single altered copy is noticed. It costs one more hash for each row written and each row read.
- **C. Every row behind a total is checked against its sealed history.** This is today's rule. A count over more than roughly 8,000 rows stays refused with the default limits.

What I would choose: **A** now, and B when a row gets its own storage format. The work goes on with **A**.

**Your answer:**

---

## 2. <span style="color:#d1242f"><b>CONFLICT</b></span> Whether a statement may leave out the time

**In plain words.** Every statement must say which moment it asks about: `FROM record:task AT VALID 1767225600000 KNOWN HEAD`. Seven records say so, among them [the README](../../README.md) and [the language's page](../../docs/reference/components/rrflowql.md). You asked for a program that is used like the reference database, and there a statement without a time simply means now.

From package 1 on, a statement can say `AT VALID NOW KNOWN HEAD`, and the engine fills in the time itself. That contradicts no record. Leaving the whole clause out does.

**The options**

- **A. Write `AT VALID NOW KNOWN HEAD`.** Every statement goes on naming its moment.
- **B. Leaving the clause out means the same.** The answer still says which moment it used. The seven records are corrected.

What I would choose: **B**, because it is how a person types a question, and nothing that works today changes its meaning. The work goes on with **A** until you say so; B is then a small addition.

**Your answer:**
