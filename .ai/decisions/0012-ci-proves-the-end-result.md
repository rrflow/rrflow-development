# ADR-0012: CI proves the end result

**Status:** active accepted architecture decision
**Coordinate:** `rrflow://rrflow-instance/data/decision/0012-ci-proves-the-end-result`
**Owner:** what a check in CI is for, what the end result is that the checks answer to, and what a check that answers to nothing becomes
**Decision date:** 2026-12-26

## Context

The owner, 2026-12-26 ([direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md#2026-12-26-sqlite-functionality-natively-in-rust-in-rrflowdb)):

> I am realizing that CI is not being done properly, it is wrong and it is not even properly all about us having this end result

> The goal is to have this become the developer layer for a project so you have AI reliably working wherre we have all of the expected .md files just warp the AI to our DB which should make it incrediblyt optimized our HNSW and graph reasons that have the semantic router, and the UI and plugin for each frontier AI.

> The CI itself and tests yes we need an ADR that will ensure.

What CI is on that day (`.github/workflows/ci-reusable.yml`, 16 jobs): installed lifecycle on two platforms, engram process, verify, the engine suites, SDK conformance, optional features, storage contract, reopen and crash cycles, documentation policy, script tests, the engine fast lane, repository invariants, and the gate that joins them. Each proves that a part behaves or that the repository keeps its shape. None runs the end result: an AI working on a real project through the engine. Since 2026-12-17 the owner's proof is the installed product on this repository itself; that run exists as a script (`scripts/dev/real_project/app_run.mjs`) and is started by hand. CI runs only that script's unit tests.

## Decision

1. **The end result is written down as outcomes**, from the owner's recorded direction where it exists. A person can read each one and say whether it is true of the product.
2. **Every check in CI answers to one outcome, or to an invariant that protects one**, and says which. A test's name already states what it proves; its job states which outcome that serves.
3. **Every outcome has a proof on a real project**, from a run a person starts when one is needed, with answers that can be checked against something outside the engine (the project's own files and history). A proof on a small made-up input counts for a part, never for an outcome.
4. **An outcome with no proof is shown as unproven**, in the same list, not left out. Green CI then means: the outcomes listed as proven are proven. It does not mean the product is done.
5. **A check that answers to nothing is brought to the owner**, who keeps it, moves it or removes it. Nobody removes or weakens a check to make CI pass; that rule stands.

## The outcomes, and where each stands

The list is the session's reading of the owner's words, for the owner to correct. "Looked at" says whether the session examined the code or a run for that line on the day of this record.

| Outcome | Built | Proven on a real project | In CI | Looked at |
|---|---|---|---|---|
| A project's source is read, and stays current as it is edited | yes | by hand, 2026-12-25: 1,617 files in about 25 minutes; an edit learned 941 s later ([POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md)) | no | yes |
| Text search returns the right files | yes | by hand, the same run | parts only | yes |
| Vector search (HNSW) returns the right records | a vector store and search exist | no: no vectors are made from a project's content | parts only | no |
| Graph reasoning follows how records link | relations and traversal exist in rrflowQL | no | parts only | no |
| A semantic router chooses how a question is answered | not found by that name in the product code | no | no | a search by name only |
| Memories are kept, and documents become linked by context | not examined | no | not examined | no |
| The expected `.md` files warp an AI to the database | no: the instruction files link to records in the repository, not to the running engine | no | no | yes |
| Each frontier AI has a plugin | one editor extension for the records under `.ai/`; prompt hooks for one client | no | the extension's tests | yes |
| A UI shows all of it | Connectome; its Home shows the reading since 2026-12-25 | by hand | Connectome's own suite, on a mocked engine | yes |

## What it rules out

- A report that says "CI is green" as if that said the product works.
- A new check with no outcome or invariant named for it.
- Counting a test on a made-up input as proof of an outcome.
- Removing or weakening a check to turn CI green.

## Consequences

- The outcomes move to a file a machine reads, and `check_workflow.py` refuses a job that names none. Not built with this record.
- The real-project run becomes a lane of CI that asserts outcomes. Not built with this record. The owner decided the same day when it runs: "it should be optional and only ran when truly necessary". So it is never part of the gate a pull request must pass and never on a schedule; a person starts it, and a pull request that claims an outcome as proven says which run proved it.
- The lines marked "not examined" are examined before anything is claimed about them.
- The 16 jobs are mapped to outcomes in a first pass, and the ones that answer to nothing are put to the owner on a question page.
