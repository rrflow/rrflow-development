# Questions for the owner: choices made while writing the PostgreSQL profile's cases

**Status:** Open
**Coordinate:** `rrflow://rrflow-instance/data/question/postgresql-profile-cases-20261225`
**Owner:** [RRFlow owner](../../README.md)

You said "so do it" to starting the first PostgreSQL package. Writing its test cases meant choosing where [the contract](../../docs/reference/protocol/postgresql.md) does not say. Each choice below is in the cases today and is easy to change: the cases are definition files, not code.

| # | Mark | In one line | State |
|---|---|---|---|
| 1 | <span style="color:#0969da"><b>UNCLEAR</b></span> | The numbers for the 15 resource limits | <span style="color:#8250df"><b>waiting for your answer</b></span> |
| 2 | <span style="color:#0969da"><b>UNCLEAR</b></span> | What a refused feature answers with | <span style="color:#8250df"><b>waiting for your answer</b></span> |
| 3 | <span style="color:#0969da"><b>UNCLEAR</b></span> | Whether a subquery that does not look at the outer row is in | <span style="color:#8250df"><b>waiting for your answer</b></span> |
| 4 | <span style="color:#d1242f"><b>CONFLICT</b></span> | A reference for the vector type | <span style="color:#8250df"><b>waiting for your answer</b></span> |

---

## 1. <span style="color:#0969da"><b>UNCLEAR</b></span> The numbers for the 15 resource limits

**In plain words.** The contract says the first harness "freezes numeric defaults and hard caps" for connections, statement size, memory, time and so on. It gives no numbers. I wrote numbers so the limits have case identities. They are a starting point, not a measurement.

**The file:** [the limits](../../eval/compatibility/postgresql-core-1/allowlists/limits.toml). Examples: 64 connections by default and at most 1,024; a statement runs 30 seconds by default and at most one hour; one statement uses 256 MiB of memory by default and at most 8 GiB.

**The options**

- **A. Keep these as the defaults** and let an operator change them in the settings, up to the hard cap.
- **B. You give the numbers.**
- **C. Leave them marked provisional** until the listener exists and they can be measured.

What I would choose: **C**, with these numbers as the provisional values.

**Your answer:**

---

## 2. <span style="color:#0969da"><b>UNCLEAR</b></span> What a refused feature answers with

**In plain words.** The contract says a deliberately unsupported feature answers with the code `0A000` ("feature not supported"). I used that code for every refusal, with two exceptions: a catalogue table the profile does not promise answers "no such table" (`42P01`), because the contract says nothing is fabricated; and the case that the server never asks for a weak password names `28000`.

**The files:** every case marked `denied` under [the cases](../../eval/compatibility/postgresql-core-1/cases/ddl.toml).

**The options**

- **A. As written.**
- **B. `0A000` everywhere**, also for a catalogue table that is not offered.

What I would choose: **A**.

**Your answer:**

---

## 3. <span style="color:#0969da"><b>UNCLEAR</b></span> Whether a subquery that does not look at the outer row is in

**In plain words.** The contract defers "lateral/correlated subqueries". It does not say whether a plain subquery is in: one that stands alone, such as "the row whose id is the largest id". I wrote cases that require it (`PG1-SELECT-014`) and a case that refuses the correlated kind (`PG1-SELECT-020`).

**The options**

- **A. Plain subqueries are in** (as written).
- **B. No subqueries in profile 1**; the two cases become refusals.

What I would choose: **A**. Most application queries and every driver's own start-up queries use them.

**Your answer:**

---

## 4. <span style="color:#d1242f"><b>CONFLICT</b></span> A reference for the vector type

**In plain words.** The reference is the official PostgreSQL 18.6 image, and it has no vector type. The contract names the pgvector project as "the vector SQL comparison input". So the four vector cases are written and cannot be recorded: there is nothing locked to ask.

**The options**

- **A. Lock a second reference image that adds pgvector**, used only for the vector cases, when the vector package (H-08f) starts.
- **B. Lock it now.**
- **C. No reference for vectors:** the profile's own expected values are written by hand in the cases.

What I would choose: **A**.

**Your answer:**
