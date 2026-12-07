# rrflowQL MATCH ALL ranks only the documents holding every word

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/match-all-in-rrflowql-20261205`

**Owner:** E-03 lexical access in [Gate E](../../../roadmap/rrflow-1.0/gate-e.md) and the text part of [POAM-066](../../../poam/rrflow-1.0-alpha/poam-066.md); increment I10 of the rrflowQL constraint and graph work directed in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** branch `claude/project-thread-iuckna` at `91e76ff`.

## Why

- Owner, 2026-12-05: SurrealQL "is constraints/graphing that is what rrflowQL is suppose to be", then "fix it now"; the coverage list is to show rrflowQL "fully established to compete".
- POAM-066 closes when "multi-word MATCH with explicit AND and OR is native". Its observation of 2026-11-08: a MATCH of several words means any of them, so a three-word question finished in the client.

## Finding

A MATCH of several words was already accepted and ranked: both BM25 paths analyse the whole query and sum the contributions of every term a document holds. The reference pages and the coverage list said "one word only", which was wrong. What was missing is the rule that a document must hold every word. This increment adds that rule and names the existing one.

## Files read

- **Syntax:** `rrflow/ql/src/syntax/{ast,parser}.rs` (`ComparisonOperator`, `comparison`).
- **Planning:** `rrflow/ql/src/plan/{commit_index,fields,types,binding,planner,sources}.rs`.
- **Execution:** `rrflow/ql/src/execute/{bm25,read_path,run}.rs`, `rrflow/ql/src/fusion.rs`, `rrflow/ql/src/physical/graph.rs`, `rrflow/ql/src/bm25.rs` (the artifact BM25 over a scanned snapshot).
- **Storage:** `rrflow/db/src/lexical.rs` (the one analyser and BM25 equation), `rrflow/db/src/access/lexical_index.rs` (BM25 over postings kept at commit).
- **Engine:** `rrd/engine/src/engine/context/{lexical,assemble}.rs` (context assembly uses both searches), `rrflow/ql/src/graphql/lowering.rs`.

## Change brief

| | |
|---|---|
| Current behaviour | `MATCH "a b"` ranks every document holding `a` or `b`; no way to require both |
| Target behaviour | `MATCH ALL "a b"` ranks only documents holding every distinct analysed term, with the same scores and order; `MATCH ANY` names the existing rule; GraphQL `MATCH_ALL` lowers to the same query |
| Failure oracle | the postings search equals a from-scratch BM25 restricted to documents holding every term, for the whole ranking and for a cut of one, through backfill, edit, retirement and reopen on rrflowMX and rrflowKV; the commit-index read and the scan return the same rows for `MATCH ALL`, each holding every term |
| Stop conditions | no change to a plain `MATCH`'s rows or scores; one analyser; the narrowing happens before the top-k cut on both paths |

## Implementation

- **Rule.** `TermMatch { Any, All }` in `rrflow/db/src/lexical.rs`, beside the analyser both paths share, with `admits(matched, terms)`. Distinct terms count: `beta beta alpha` is two terms.
- **Search.** `LexicalQuery` (postings) and `Bm25Artifact::search` (scan) take the rule and drop documents before sorting and the top-k cut, so `LIMIT k` keeps k admitted documents. The postings search reports `candidates` after the narrowing.
- **Language.** `ComparisonOperator::MatchAll`, written `MATCH ALL`; `MATCH ANY` parses to the plain `MATCH`, and canonical text drops `ANY`. `is_match` covers both, so every existing MATCH rule (one per query, top-level `AND` only, no `ORDER BY`, only `COUNT(*)`) holds for `MATCH ALL`. `term_match()` gives the rule to the commit-index probe and to the scan's scoring.
- **GraphQL.** Comparison `MATCH_ALL`.
- **Context assembly** keeps `Any`: its questions are free text.

## Changed paths

- `rrflow/db/src/lexical.rs`, `rrflow/db/src/access/lexical_index.rs`, `rrflow/db/tests/lexical_postings.rs`
- `rrflow/ql/src/bm25.rs`, `rrflow/ql/src/lib.rs`, `rrflow/ql/src/syntax/{ast,parser}.rs`, `rrflow/ql/src/plan/{commit_index,fields,types}.rs`, `rrflow/ql/src/execute/{bm25,read_path}.rs`, `rrflow/ql/src/fusion.rs`, `rrflow/ql/src/physical/graph.rs`, `rrflow/ql/src/graphql/lowering.rs`
- `rrflow/ql/tests/{commit_index_read,graphql_equivalence,syntax_parser}.rs`
- `rrd/engine/src/engine/context/{lexical,assemble}.rs`
- `docs/reference/query/multi-model.md`, `docs/reference/components/rrflowql.md`, `docs/reference/components/capability-coverage.json`, `docs/poam/rrflow-1.0-alpha/poam-066.md`

## Verification

| Command | Result |
|---|---|
| `cargo test -p rrflow-db --test lexical_postings` | 2 passed. The oracle now restricts to documents holding every term and the test checks both rules at top 10 and top 1, after adding documents where the best document for either word lacks the other |
| Same, with the narrowing removed | failed: `All ranking for "how does the planner choose the exact scan", top 10` |
| Same, with the narrowing moved after the cut | failed: `All ranking for "rare common", top 1`. The first version of the test passed this mutation because its documents never put a one-word document first; the added documents do |
| `cargo test -p rrflow-ql --lib bm25` | 8 passed, including `every_term_narrows_the_documents_but_keeps_their_scores`; it fails with the narrowing moved after the cut |
| `cargo test -p rrflow-ql --test commit_index_read` | 2 passed: three `MATCH ALL` and `MATCH ANY` queries added to the index-versus-scan comparison, and `match_all_keeps_the_documents_holding_every_word_in_their_any_order` |
| Same, with `MATCH ALL` mapped to the any rule | both tests failed |
| `cargo test -p rrflow-ql --test syntax_parser match_` and `--test graphql_equivalence` | passed, including `match_all_and_match_any_name_which_documents_a_ranking_admits` and `graphql_match_all_binds_to_the_rrflowql_match_all` |
| `cargo test -p rrflow-ql -p rrflow-db` | every target passes |
| `cargo test -p rrd-engine --lib` | 535 passed, 10 ignored |
| `cargo clippy -p rrflow-db -p rrflow-ql -p rrd-engine --all-targets -- -D warnings` | no warnings |
| `check_architecture.py`, `check_code_shape.py`, `check_capability_coverage.py`, `check_documentation.py`, `test_capability_coverage.py` | OK |

## Coverage after this step

Counts are unchanged: 21 of 56 built, 15 partial, 18 missing, 2 rejected. `search.full-text` stays partial, now for a different reason: one MATCH per query, so two fields cannot each be matched, and MATCH cannot sit under `OR` or `NOT`. Its note no longer says "one word only".

## Not covered

- More than one MATCH in a query; MATCH under `OR` or `NOT`; phrase and proximity matching; analyser settings named in rrflowQL.
- POAM-066 closes in its ledger only after this branch merges.
