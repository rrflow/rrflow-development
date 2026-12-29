# 2026-12-29: the files of a loaded project are linked by what they use of each other

## Asked

- "we are suppose to have it built by relationships, time ... GET MY ... CODE AXCTUAllzy doing it" (2026-12-29)
- "have a vectordb built from relationships, time, and improve over time with soaks" (2026-12-29)

Both are in [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), with the two owner statements on where vectors come from that stand side by side. This package is the part both readings need: the relationships, with their time.

## Change brief

| | |
|---|---|
| Outcome | [POAM-105](../../docs/poam/rrflow-1.0-alpha/poam-105.md) item 16 and closure evidence item 1 ("parsed, linked") |
| Before | the contract named eleven steps for loading a project; Connect, Inventory and Parse had code. Nothing joined what one file refers to with the file that defines it |
| After | EntityLink runs after Parse and writes `source-uses` relations between files |
| Failure oracle | a link the recorded names do not support; a link kept after the use is gone; a link not readable at the time it held; a load that no longer reaches its end |
| Research | none new. The rule is the plainest one the recorded names allow, and each tightening came from the run below |
| Trace and debug | `metrics-read` holders `LinkPrepare` and `LinkCommit` |
| Stop conditions | any existing attunement test failing for a reason other than the plan being one step longer; a model, a clock or an order of arrival entering the result |

## What changed

| Where | What |
|---|---|
| `rrd/engine/src/engine/attunement/link.rs` | the step. `links()` is pure: from each file's recorded names to the set of links. `difference()` gives what to write and what to retire. `execute()` holds the writer to add the relation table and to commit, and reads and joins with no writer held; under the writer it checks the job, the files' states and the stored links again |
| `attunement/evidence.rs` | EntityLink is executable where Parse is, so a derived plan selects it |
| `attunement/control.rs`, `inventory.rs` | a Step in EntityLink goes to the step; its two holds of the writer are named |
| `attunement/replan.rs` | a job with an EntityLink checkpoint may have a successor: links are a function of what Parse holds, and a successor writes only what differs |
| `attunement/parse/publish.rs` | publishes a batch for either phase; a commit that retires anything also retires the relations that go with it, so a file that leaves takes its links in the same commit |
| `attunement/parse/step.rs` | a Step with nothing to write no longer asks the store to measure an empty commit (a fault that was there before this package) |
| `attunement/parse/records*` | what the step reads of Parse's records is visible to it |
| tests | six of the joining rules in `link.rs`; `tests/attunement/entity_link.rs`, one installed project followed through a load, an edit, a change to a file no grammar reads, and a deletion; `derivation.rs` takes the plan's fourth step |

## The rule

File A uses file B when A refers to a name that exactly one file of A's language defines, and that file is B and not A. Each pair is one relation from A's `source-parse` record to B's, with the number of distinct names, the number of uses and the first eight names. Nothing else decides a link: not a model, not the time, not the order files were read.

## What the run on this repository showed

A fresh clone (1,659 parsed files), debug build, Windows. The machine ran short of memory twice and the session's guard stopped the engine; the load carried on from what was stored each time.

| | |
|---|---|
| Steps run | Connect, Inventory, Parse, EntityLink; the job succeeded with four checkpoints |
| Links | about 6,500. The count is refused by the query layer (POAM-105 item 36); the number is the refusal's 78,228,000 bytes at its 12,000 a link |
| `engine/transaction_admission.rs` | used by 25 files, uses 6; both read by traversal in about 70 ms |
| `engine/memory.rs` | uses 10 files |
| An edit | one file edited: the follower made a successor job, which parsed that file, re-linked and succeeded |
| Writer held to commit links | nine holds, 80 s in all, 15 s the longest, at 2,000 changes a Step. The batch is 500 since; not measured at 500 |

## Corrected because of the run

1. **Links across languages.** A Python file was linked to a Rust file through `Counter`. 551 such pairs. Names now join within one language; the next pass retired all 551.
2. **Links that were guesses.** A name up to four files defined was joined to each. `engine/memory.rs` "used" 41 files, and the store held about 22,000 links. A name now joins only its one definer: 10 files, about 6,500 links.
3. **Parse and the empty commit.** After a restart during linking, every successor job failed in Parse with `runtime commit must contain at least one mutation` and was replaced, again and again. The test for it fails with the correction switched off and passes with it on.

## Not done

- POAM-105 items 36 to 42: a filter or count over the links is refused above about 5,500; a type's use is not a reference, so a file of types is linked to nothing; a name with two definers joins neither; the writer hold of a link commit at 500 is not measured; failed jobs are left behind; a changed rule does not re-run on unchanged files; one serving test failed once in seven runs.
- No view in Connectome shows the links by name. Its graph view was not opened on this store.
- No release build.
- Seven of the eleven steps have no code: Normalize, LexicalIndex (the text index is built by Parse's own indexes instead), Embed, VectorIndex, Graph, Ground, Verify.
- Whether vectors are to be computed by the engine from links and time, or supplied from outside, is asked of the owner and not answered.

## Checks

- `cargo test -p rrd-engine --lib`: 597 passed, 12 ignored (a second full run; the first had the one serving failure of item 42)
- `cargo clippy -p rrd-engine --all-targets -- -D warnings`: clean
- `cargo fmt --check`, `check_code_shape`, `check_architecture`, `check_generated_surfaces`, `check_selected_tests`, `check_documentation`: pass
- Not run: `rrflow-cli`'s installed lifecycle tests, which step a derived plan; read, and they assert only that the plan contains Parse.
