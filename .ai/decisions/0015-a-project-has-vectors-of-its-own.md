# ADR-0015: A project has vectors of its own, made by arithmetic from its words, its links and its time

**Status:** proposed architecture decision; waits for the owner's answer to [question 1](../questions/2027-01-01-the-project-baseline.md). Not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0015-a-project-has-vectors-of-its-own`
**Owner:** which vectors the engine makes itself, from what, and how they stay apart from vectors supplied from outside
**Decision date:** 2027-01-01

## Context

Three directions of the owner meet here:

| When | Direction |
|---|---|
| 2026-12-27 | The engine holds no model. Embeddings are made outside it and passed in as raw float arrays |
| 2026-12-29 | A project's vector store is built from its relations and its time, and improves with use. That it stays empty until an endpoint supplies arrays was refused |
| 2027-01-01 | Minutes after a project is added, Connectome shows its vectors |

The first and the others agree if the engine makes vectors by fixed arithmetic over what it already stores, with no model. That reading is the session's, and the question page asks the owner to confirm it.

What exists: exact search, HNSW and compact codes over supplied arrays; a seeded projection in `rrflow/vector/src/qjl.rs`; no vector of any loaded project.

## Decision

1. **Two kinds of collection, one way to ask.** A *supplied* collection holds arrays from outside, as before. A *derived* collection is made by the engine from the project's own records. `NEAREST` reads both.
2. **Derived means arithmetic.** No weights, no training, no download, no inference process. The same records give the same vectors on every machine, because only operations that every processor rounds alike are used: addition, subtraction, multiplication, division and square root, in a fixed order. The platform's own logarithm and exponential, and the wide registers of a processor, are not.
3. **A derived vector has three parts, side by side:**
   - *words*: the words and the parts of identifiers in the file, hashed into a fixed width and weighted by how rare each is in the project;
   - *links*: a fixed random sign vector for each record, averaged over its neighbours two or three times, so that records with the same neighbours come out near each other;
   - *time*: each set of files that changed together leaves one fixed random vector on all of them, fading with age. The sets come from the project's Git history and from every edit the engine sees afterwards; the first load is not such a set. Age is counted from the newest change and not from the clock, so that a rebuild gives the same bytes.

   A file with no word and no link gets a fixed vector of its own, so that none is empty.
4. **Nearness can be explained.** Because the parts stay apart, an answer says how much of it came from words, from links and from time.
5. **It is an index, not data.** It is held in a file beside the other indexes, in a collection named `source-files`, names the cursor it was made from, and can be made again at any time from the project's records and files. No edit adds a record, an object or a catalogue entry for it, and it is not in the change log. A search answers from the state it was made from and says which that is. The format is the memory-mapped vector file that exists (`rrflow/vector/src/compact.rs`); its provenance names the method, its revision and its weights where a supplied collection names a model.
6. **Files, folders and tables have vectors first.** Definitions and pieces of text may follow; for text, supplied embeddings say more.
7. **Each vector has a place on a map,** two coordinates made from its nearest neighbours by the engine, so that every client draws the same map.

## Consequences

- A project has a vector view without any endpoint. Supplying embeddings adds a second collection and replaces nothing.
- It improves with use in two ways that can be measured: every edit adds to the time part, and every new link to the links part.
- What it cannot do is stated where it is shown: it knows no synonyms. Two files that say the same thing in different words, with no link and no common change, are not near.
- The links part is a published method (fast random projection) that needs no training and repeats exactly with a fixed seed ([the vendor's description](https://neo4j.com/docs/graph-data-science/current/algorithms/fastrp/)). Joining it with words and time, and the widths and weights, is the session's judgement and is settled by the measurement below. No code of any product is used.

**What proves it.** On a real project a tenth of the links is held back before the vectors are made. The nearest neighbours must find the held-back links clearly more often than words alone and than chance; the figures are published with the collection. A part that adds nothing gets no weight.

## Rejected alternatives

- **Waiting for an endpoint.** The view stays empty, which the owner refused.
- **A small embedding model inside the engine.** It contradicts the direction of 2026-12-27.
- **Embeddings learned on the project's graph.** They need training, do not repeat, and cannot say why two things are near.

## Links

- [The baseline plan](../plans/project-baseline.md), package 3; [ADR-0014](0014-a-project-of-any-size-loads.md)
- [Gate E](../../docs/roadmap/rrflow-1.0/gate-e.md), E-04 to E-06; [Gate D](../../docs/roadmap/rrflow-1.0/gate-d.md), D-05
