# Agent branches, time travel, filtered vectors and the baselines: owner direction of 2026-12-05

**Status:** active owner direction record; not an accepted decision, plan or status
**Coordinate:** `rrflow://rrflow-instance/data/work-package/storage-features-owner-direction`
**Owner:** records what the repository owner said on 2026-12-05 about branch per agent, time travel, filtered vector search, the rrflowLSM and rrflowCLD baselines and the internal build's visuals, and the conflicts with earlier records that only the owner can settle. The [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority; the plan that follows from it is the [agent branches, time travel and filtered vectors plan](agent-branches-time-travel-filtered-vectors-engineering-plan.md)
**Verified against:** `main` at `bea3c2c` on 2026-12-05, by reading the files named in the plan

## The owner's words

The owner wrote this in their own chat on 2026-12-05, after naming three features: a branch per AI agent, time travel, and first-class filtered vector search. It reached this repository's session relayed word for word. Typos are the owner's and are kept.

> Lets get these fully planned out so they are fully implemented as a true senior dev would where we have an internal build that has quality visuals that make it easy to identify performance and optimizations, so we can get a real baseline put together for the user. We we have rrflowTX for our tt time transactions, we have rrflowMX in memory, we have rrflowLSM LSM code that are aiming to beat fjall first benchmark. rrflowCLD paraquet/vortex interchangeable so we can determine the best one to absorb and make native. So Branch per agent filtered vectors we are suppose to learn from qdrant and absorb these natively into rrflow

The three feature names, as the owner's chat gave them: "branch per AI agent" (a cheap copy per agent session that is thrown away or merged), "time travel" (query or roll back to any moment), and "first-class filtered vector search".

## What this direction says, mapped to the records

| Subject | Owner's words today | Earlier record | Agrees? |
|---|---|---|---|
| rrflowTX | "rrflowTX for our tt time transactions" | crate table of 2026-11-26: TX owns transactions and MVCC ([structure record](engine-structure-owner-direction-20261129.md)); "rrflowTX is our time" (2026-12-05, earlier the same day) | yes; adds that time travel belongs to TX |
| rrflowMX | "rrflowMX in memory" | crate table: memory-only leaf; open conflict 1 asks whether MX is an agent memory layer or an in-memory crate; "will ensure it has all of surrealMX" (2026-12-05) | consistent with the in-memory reading; conflict 1 stays open |
| rrflowLSM | "aiming to beat fjall first benchmark" | "Fjall is the baseline it must capture and beat" ([2026-11-19](engine-baselines-owner-direction-20261119.md)) | yes; adds which benchmark comes first, which is ambiguous (see open question 1) |
| rrflowCLD | "paraquet/vortex interchangeable so we can determine the best one to absorb and make native" | 2026-11-19: "vortex is our baseline for rrflowCLD"; 2026-11-20: "Vortex is a reference module like Parquet and Fjall, not the product format; rrflowCLD is native" ([reference modules record](reference-modules-and-reasoning-fabric-owner-direction-20261120.md)) | partly; see open question 2 |
| Filtered vectors | "learn from qdrant and absorb these natively into rrflow" | Qdrant is the reference for search; none of its code, dependencies or names enters RRFlow (owner, 2026-11-30, in `AGENTS.md`) | yes |
| Branch per agent | a cheap copy per agent session, thrown away or merged | text the owner gave on 2026-12-03: "Agents can branch, test a multi-pass plan, and either commit or roll back a project's state in microseconds" ([identity record](engine-identity-owner-direction-20261130.md)); recorded there as pasted text, not the owner's own words | consistent; today's words are the owner's own |
| Internal build visuals | "an internal build that has quality visuals that make it easy to identify performance and optimizations, so we can get a real baseline" | kernel K12 includes Lab routes in Connectome; the Lab report format is LabReport v1 (`lab/core/src/report.rs`) | yes; first increment designed in the [benchmark dashboard plan](benchmark-dashboard-engineering-plan.md) |

## Open questions for the owner

Each is listed in the plan's [decision list](agent-branches-time-travel-filtered-vectors-engineering-plan.md#8-decisions-the-owner-makes).

1. **Which fjall benchmark is "first".** Two readings: fjall's own first published workload (fjall 3.0 announcement, "eventually durable writes with point reads", YCSB-A-like, 10 million keys), or the benchmark RRFlow already runs against Fjall (`rrflow/db/examples/storage_comparison.rs`, the semantic claim workload). **Answered 2026-12-06**, the owner's words: "fjall's published one". rrflowLSM's first bar is fjall's published workload 1; the semantic comparison stays as a second measurement.
2. **rrflowCLD's formats.** Today's words make Parquet and Vortex interchangeable candidates to absorb; 2026-11-19 said Parquet was "only suppose to be used to test and compare", and 2026-11-20 made both reference modules. Today the product build writes Parquet by default (POAM-090) and both formats are product features of `rrflow-cld`. Whether the losing format leaves the product build once a winner is chosen is the owner's decision.
3. **Fjall as an optional dependency.** `rrflow/db/Cargo.toml` pins `fjall = "=3.1.8"` behind the `fjall-baseline` feature, for comparison only. The 2026-11-30 rule says no reference product's dependency enters RRFlow; that rule names SurrealDB and Qdrant in `architecture.toml`, and does not name Fjall. **Answered 2026-12-06**, the owner's words: "Move it to the Lab". The Fjall comparison arm and its dependency leave `rrflow-db` so no product crate links Fjall; increment B0 of the plan does the move.
