# Questions for the owner: adapters, PostgreSQL in the alpha, and three phrases

Open this page in the editor's preview (Ctrl+Shift+V) to see the colours. These come from your message of 21 December that begins "pure rust should only be for database storage and query code". Everything else in that message I understood and recorded; these five I did not want to guess.

| # | Mark | In one line | State |
|---|---|---|---|
| 1 | <span style="color:#d1242f"><b>CONFLICT</b></span> | rrflowLSM "needs to truly be an adapter", and it is the store everything runs on | <span style="color:#1a7f37"><b>answered 2026-12-21: A</b></span> (asked as a choice) |
| 2 | <span style="color:#0969da"><b>UNCLEAR</b></span> | Does the alpha leave PostgreSQL out | <span style="color:#1a7f37"><b>answered 2026-12-21: it stands; not the focus now</b></span> (asked as a choice) |
| 3 | <span style="color:#0969da"><b>UNCLEAR</b></span> | The query code brings in two C compressors through an outside library | <span style="color:#1a7f37"><b>answered 2026-12-21: keep it; experiment with a view</b></span> (asked as a choice) |
| 4 | <span style="color:#0969da"><b>UNCLEAR</b></span> | "devforge" | <span style="color:#1a7f37"><b>found 2026-12-22</b></span> (not asked) |
| 5 | <span style="color:#0969da"><b>UNCLEAR</b></span> | "have it so they reserve the last few internal" | <span style="color:#8250df"><b>waiting for your answer</b></span> |

---

## 1. <span style="color:#d1242f"><b>CONFLICT</b></span> rrflowLSM as an adapter

**In plain words.** An adapter is a thin piece that lets one thing be swapped for another. rrflowLSM is not thin: it is RRFlow's own storage engine, about 80 files, and every other part sits on it. You have also said it is "our short term and long term". So "adapter" can mean two different things here.

**The files**

- The code: [rrflow/lsm/src/](../../rrflow/lsm/Cargo.toml).
- Its notes today: [lineage](../../docs/architecture/rrflowlsm-lineage.md), [component page](../../docs/reference/components/rrflowlsm.md), [parity with the reference store](../../docs/reference/storage/rrflowlsm-fjall-parity.md).
- Your earlier words: [docs/roadmap/engine-identity-owner-direction-20261130.md](../../docs/roadmap/engine-identity-owner-direction-20261130.md), the section of 2026-12-21.

**The options**

- **A. The rest of the engine reaches storage only through one narrow, named interface.** rrflowLSM is the one thing behind it today, and stays RRFlow's own code. "Adapter" means the interface, so that the store can be reorganised, or another put behind it, without touching the rest.
- **B. rrflowLSM becomes a thin wrapper around a storage library written by someone else.** RRFlow's own storage code goes away.
- **C. Both stand side by side:** RRFlow's own store and one or more others behind the same interface, chosen by a setting.

What I would choose: **A**. It matches "pure Rust for storage" and "no other product's code", and it is what makes the folder clean-up you asked for possible.

**Your answer:** <span style="color:#1a7f37"><b>A, a narrow interface in front</b></span> (2026-12-21, asked as a choice). rrflowLSM stays RRFlow's own code behind one small named interface.

---

## 2. <span style="color:#0969da"><b>UNCLEAR</b></span> PostgreSQL in the alpha

**In plain words.** You wrote: "we are working out a true alpha that allows us to understand that we do not need to waste resources for postgres". Earlier the same day you said rrflowDB should clearly have PostgreSQL compatibility, and I wrote that down as a decision.

**The files**

- [.ai/decisions/0007-rrflowdb-postgresql-compatibility.md](../decisions/0007-rrflowdb-postgresql-compatibility.md).

**Since 2027-01-01** the baseline asks for tables and columns first: those a loaded project already declares, and rrflowDB's own inside the program, without the PostgreSQL network surface. [ADR-0016](../decisions/0016-the-application-database-comes-first-as-a-library.md) and [ADR-0017](../decisions/0017-a-projects-existing-tables-are-found.md) hold that order; whether it changes the answer below is card 2 of [the project baseline](2027-01-01-the-project-baseline.md).

**The options**

- **A. The decision stands, and it is not alpha work.** The alpha is the reasoning and developer engine. PostgreSQL comes after.
- **B. PostgreSQL is dropped.** The decision is withdrawn.
- **C. A small part is in the alpha,** and you say which.

What I would choose: **A**. Nothing of it is built, so nothing has to stop.

**Your answer:** <span style="color:#1a7f37"><b>it stands, and it is not the focus now</b></span> (2026-12-21, asked as a choice). Your words: "it stands right now the focus is more on having transactions recorded clearly with strong metadata from the signals establishedl.  We need to work out the plumbing so we can have modern bleeding edge concepts that set us up to extend and optimize for supporting local/internal pooling for clean absorption and catamorphism.  The fact that we are forced to funnel the sessions to a single ultimately works out beautifully for AI because we can have them have their internal process dynamically generated from our code, templates, instructions where we have branching and true internal builds that allow us to see different versions of this and maybe a slight tweak for when it is this or that layer or maybe truly even have at times true branches created that offer 2-3 truely thoughtout concepts"

---

## 3. <span style="color:#0969da"><b>UNCLEAR</b></span> The query code brings in two C compressors

**In plain words.** You answered that pure Rust covers the database's storage and query code. I checked each part of the build:

- **Storage is clean.** rrflowLSM, rrflowKV, rrflowTX, rrflowMX and rrflowDB link no C code at all.
- **The query code is not.** rrflowQL uses an outside query library written in Rust (DataFusion), and that library brings two C compressors with it (zstd and lzma), for reading compressed files.
- **The cold store** (rrflowCLD) links the zstd compressor for its file formats.
- The other two C pieces, the runtime for stored functions and the source-code parsers, are outside storage and query, so your answer already covers them.

**The files**

- [rrflow/ql/Cargo.toml](../../rrflow/ql/Cargo.toml), where the query library is named.
- [rrflow/cld/Cargo.toml](../../rrflow/cld/Cargo.toml).

**The options**

- **A. Switch off the compression part of the query library.** If nothing in RRFlow reads compressed files through it, the C code leaves the query code with one line changed. I check first, and say what I found.
- **B. Accept it for the alpha** and write it down as a known exception.
- **C. The query code must not depend on an outside query library at all.** That is a large piece of work: RRFlow's own execution in place of the library.

What I would choose: **A** now. Whether to go to C later is a separate decision; your rule that no other product's code enters was written about competitors and reference systems, and this library has been in the build all along.

**Your answer:** <span style="color:#1a7f37"><b>keep the library for now; build a view to experiment with replacing it</b></span> (2026-12-21, asked as a choice). Your words: "we want to be able to test and and have internal UI that will allow us to experiment with making it native datafusion eventually in the future based off our internal research and taking the time to have internal UI for helping us get this polished and built fore a true alpha". So the C compressors stay for the alpha as a known exception, written down, and nothing is switched off without a measurement.

---

## 4. <span style="color:#0969da"><b>UNCLEAR</b></span> "devforge"

**In plain words.** You wrote "vscode/devforge integration". I do not know what devforge is. It is in no record of this repository.

**The direct question.** Is devforge a product of yours, an existing tool, or another name for the editor extension?

**Your answer:** <span style="color:#1a7f37"><b>found, not asked</b></span> (2026-12-22). On your machine, `devforge` is your fork of the editor (Visual Studio Code), with your own `devpulse-*` extensions in it. I read its README to learn that. If you meant something else by the word, say so.

---

## 5. <span style="color:#0969da"><b>UNCLEAR</b></span> "have it so they reserve the last few internal"

**In plain words.** The sentence is: "the reasoning graphs also get biome/gritQL, have it so they reserve the last few internal". I understand the first half: the tools that check and search code feed what RRFlow knows about the project. I do not understand what is reserved, or the last few of what.

**The direct question.** What should be kept back, and for whom?

**Your answer:** <span style="color:#8250df"><b>waiting for your answer</b></span>
