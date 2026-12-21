# Questions for the owner: organization, 2026-12-21

Open this page in the editor's preview (Ctrl+Shift+V) to see the colours. Every path is a link that opens the file.

**The three marks**

- <span style="color:#d1242f"><b>CONFLICT</b></span>: two records or rules say different things.
- <span style="color:#bc4c00"><b>OVERLAP</b></span>: two things do the same job.
- <span style="color:#0969da"><b>UNCLEAR</b></span>: nothing says, or what says it is my own proposal.

| # | Mark | In one line | State |
|---|---|---|---|
| 1 | <span style="color:#bc4c00"><b>OVERLAP</b></span> | Two kinds of record are written for the same work | <span style="color:#1a7f37"><b>answered 2026-12-21: B</b></span> (asked as a choice) |
| 2 | <span style="color:#d1242f"><b>CONFLICT</b></span> | The two files at the top of the repository are much longer than the new rule allows | <span style="color:#1a7f37"><b>answered 2026-12-21: A</b></span> (asked as a choice) |
| 3 | <span style="color:#0969da"><b>UNCLEAR</b></span> | How many pull requests may be open at once | <span style="color:#1a7f37"><b>answered 2026-12-21: show both first</b></span> (asked as a choice) |
| 4 | <span style="color:#0969da"><b>UNCLEAR</b></span> | One store or two for "building" and "serving" a project | <span style="color:#1a7f37"><b>answered 2026-12-21: research first</b></span> (asked as a choice) |
| 5 | <span style="color:#d1242f"><b>CONFLICT</b></span> | "Pure Rust" is written down, and the build uses C libraries | <span style="color:#1a7f37"><b>answered 2026-12-21: storage and query code only</b></span> (asked directly) |
| 6 | <span style="color:#d1242f"><b>CONFLICT</b></span> | Your words are to be recorded as typed, and a test forbids one word you used | <span style="color:#8250df"><b>waiting for your answer</b></span> (asked directly) |
| 7 | <span style="color:#d1242f"><b>CONFLICT</b></span> | Three statements say what rrflowMX is | <span style="color:#8250df"><b>waiting for your answer</b></span> (asked directly) |
| 8 | <span style="color:#0969da"><b>UNCLEAR</b></span> | Which cold storage format: Parquet, Vortex, or a mix | <span style="color:#57606a"><b>no answer needed now</b></span> |

---

## 1. <span style="color:#bc4c00"><b>OVERLAP</b></span> Two kinds of record are written for the same work

**In plain words.** Every change already gets a "journal": a page that says what was changed and how it was proven. There are 1,481 of them. Today I also started a "session record": one page a day that says what you asked, which pull requests and files changed, and what is open. The two repeat each other.

**The files**

- The rule that requires a journal: [AGENTS.md](../../AGENTS.md), lines 191 and 247.
- The journals: [docs/evidence/change-journals/](../../docs/evidence/change-journals/README.md).
- The session records: [.ai/sessions/](../sessions/2026-12-21-workers-fold-restore.md).
- Where this was already listed as undecided: [the framework](../../docs/architecture/code-structure-and-conventions.md), section 5, item 1.

**The options**

- **A. Keep both.** A journal for each change, a session record for each day. Most writing, most detail.
- **B. The session record replaces the journal for new work.** The 1,481 old journals stay as history. The proof of a change goes in its pull request.
- **C. Keep journals only.** Drop the session records.

**Your answer:** <span style="color:#1a7f37"><b>B, the session record replaces the journal for new work</b></span> (2026-12-21, asked as a choice). Not yet carried out: the rule in `AGENTS.md` and the checks that expect a journal change in their own pull request; until then a change still gets its journal.

---

## 2. <span style="color:#d1242f"><b>CONFLICT</b></span> The two files at the top of the repository are much longer than the new rule allows

**In plain words.** You said the top `README.md` and `AGENTS.md` should be short lists of links. The rule I wrote says at most 60 and 40 lines. Today they are 519 and 282 lines, and `AGENTS.md` holds the rules every AI session follows. Shortening it means moving each rule into the record that owns its subject, and linking to it.

**The files**

- [README.md](../../README.md) (519 lines) and [AGENTS.md](../../AGENTS.md) (282 lines).
- The new rule: [the framework](../../docs/architecture/code-structure-and-conventions.md), section 1.7.

**The options**

- **A. Shorten both.** First I show you a table: each rule, and the record it would move to. Nothing moves until you have seen it.
- **B. Shorten `README.md` only.** Leave `AGENTS.md` as it is for now.
- **C. Leave both.** The limits apply to the other boundaries, not to the top of the repository.

**Your answer:** <span style="color:#1a7f37"><b>A, shorten both, and show the table first</b></span> (2026-12-21, asked as a choice). The table is the next page in this folder; nothing moves before you have seen it.

---

## 3. <span style="color:#0969da"><b>UNCLEAR</b></span> How many pull requests may be open at once

**In plain words.** The written rule says there is no limit. My own notes hold a statement of yours from 16 December, "one PR open at a time", which is in no record. Today I had four open at once, each built on the one before. They all merged, but I acted without a clear rule.

**The files**

- The written rule: [AGENTS.md](../../AGENTS.md), line 215 ("not limited", 2026-12-08).
- The statement of 16 December: in no file of the repository.

**The options**

- **A. Several at once is fine,** each built on the one before, when each is one subject.
- **B. One at a time, always.** The next starts when the last has merged.
- **C. One at a time for code; several for records and documents.**

**Your answer:** <span style="color:#1a7f37"><b>neither yet</b></span> (2026-12-21, asked as a choice). Your words: "views for both so we can decide on what to have as our default". A page comparing the two ways on this week's real pull requests comes next; until then I open one pull request at a time for code.

---

## 4. <span style="color:#0969da"><b>UNCLEAR</b></span> One store or two for "building" and "serving" a project

**In plain words.** You said memories and notes are for building the project, and the PostgreSQL side is for serving it. I wrote that down and proposed how: two separate stores inside one project, so that each has its own access, backup and removal. The requirement is yours. The names and the "two stores" are mine.

**The files**

- [docs/decisions/0008-project-context-store-and-application-database.md](../../docs/decisions/0008-project-context-store-and-application-database.md).

**The options**

- **A. Two stores,** as proposed: "building store" and "serving database".
- **B. One store with two areas inside it.** Simpler; one backup covers both.
- **C. Two stores, other names.** You give the names.

**Your answer:** <span style="color:#1a7f37"><b>research first</b></span> (2026-12-21, asked as a choice). Your words: "correct me if necessary and lets do some deep research first so I can truly get this bleeding edge grounded and authored as a real world AI engineer senior dev would that cares about boring predictable file and folder structure. Code design that lends itself demonstrating 10x engineer foresight and how to develop for a fast paced growing environment like AI taking the time to understand the semantics and context and fixing my terminolgy and ensuring that we are both building this to the very besdt of our aiblities to result in something truly modern that can be fixed and extended on over time has measurements rbac enforced feature flags for dev and staff properly understanding this is bleeding edge development and needs to anticipate things will go wrong but scope should always be provided settings and then baseline option developed". ADR-0008's mechanism and names stay a proposal. The research is written: [project data separation](../../docs/research/project-data-separation-architecture-research.md). It recommends other names (a merge, a branch, the application database, the project context store, and a third thing, the system catalog) and two stores; **Adopted by you on 2026-12-21: "Adopt all of it".** [ADR-0008](../../docs/decisions/0008-project-context-store-and-application-database.md) and [ADR-0009](../../docs/decisions/0009-agent-branches-and-merge.md) now use these terms.

---

## 5. <span style="color:#d1242f"><b>CONFLICT</b></span> "Pure Rust" is written down, and the build uses C libraries

**In plain words.** The record says RRFlow's database is "pure Rust". The program as built today also contains four pieces written in C: the runtime that runs stored functions (QuickJS), two compressors (zstd, lzma), and the parsers that read source code (tree-sitter).

**The files**

- Where "pure Rust" is written: [docs/reference/protocol/postgresql.md](../../docs/reference/protocol/postgresql.md), line 19.
- Where the C pieces come in: [rrd/engine/Cargo.toml](../../rrd/engine/Cargo.toml) (`rquickjs`), and the compressors and parsers through other crates.

**The direct question.** Does "pure Rust" mean the whole program, or the database's own storage and query code? If the whole program: which of the four should be replaced first?

**Your answer:** <span style="color:#1a7f37"><b>the database's storage and query code only</b></span> (2026-12-21, asked directly). Your words: "pure rust should only be for database storage and query code specifically". Whether the two compressors are storage code is item 3 of [the next page](2026-12-21-adapters-and-decisions.md).

---

## 6. <span style="color:#d1242f"><b>CONFLICT</b></span> Your words are to be recorded as typed, and a test forbids one word you used

**In plain words.** One rule says your directions are written down in your own words. Another, enforced by a test, forbids the engine's earlier product name everywhere except four history pages. Your message of this morning used that name. The test failed and an alarm opened. I replaced the name in the quote with "[the engine's earlier name]" and noted it.

**The files**

- The quote: [docs/roadmap/engine-identity-owner-direction-20261130.md](../../docs/roadmap/engine-identity-owner-direction-20261130.md), line 891.
- The test and its list of history pages: [rrd/engine/tests/workspace_architecture/retired_and_inputs.rs](../../rrd/engine/tests/workspace_architecture/retired_and_inputs.rs), line 170.

**The direct question.** Keep the bracketed replacement, or add this record to the list of history pages so your words stand exactly as typed?

**Your answer:** <span style="color:#8250df"><b>waiting for your answer</b></span>

---

## 7. <span style="color:#d1242f"><b>CONFLICT</b></span> Three statements say what rrflowMX is

**In plain words.** You have described rrflowMX three ways: "a memory and knowledge layer for AI agents" (25 November), the in-memory working state in your component table (26 November), and "our vectorDB MX" (30 November). The code follows the table.

**The files**

- [docs/architecture/code-structure-and-conventions.md](../../docs/architecture/code-structure-and-conventions.md), section 1.2, and section 5, item 5.
- [docs/roadmap/engine-structure-owner-direction-20261129.md](../../docs/roadmap/engine-structure-owner-direction-20261129.md), line 21.
- The code: [rrflow/mx/](../../rrflow/mx/Cargo.toml).

**The direct question.** Which is rrflowMX: the in-memory working state, the memory layer for agents, or the vector store? If more than one, which crate holds the others?

**Your answer:** <span style="color:#8250df"><b>waiting for your answer</b></span>

---

## 8. <span style="color:#0969da"><b>UNCLEAR</b></span> Which cold storage format

**In plain words.** You said on 21 December that this is still being worked out ("as we figure out if we are going to do some bastardization of vortex and paraquet"). Both stay behind one adapter until you decide. Nothing is blocked.

**The files**

- [docs/roadmap/engine-identity-owner-direction-20261130.md](../../docs/roadmap/engine-identity-owner-direction-20261130.md), lines 129 and 139.

**Your answer:** <span style="color:#57606a"><b>no answer needed now</b></span>
