# Engine structure and the development framework: owner direction of 2026-11-24 to 2026-11-29

**Status:** active owner direction record; not an accepted decision, plan or status
**Coordinate:** `rrflow://rrflow-instance/data/work-package/engine-structure-owner-direction`
**Owner:** records what the repository owner said from 2026-11-24 to 2026-11-29, the earlier direction that no record held, and the conflicts between owner statements that only the owner can settle; maps each to where it now lives. The [roadmap](rrflow-1.0.md) and [POA&M](../poam/rrflow-1.0-alpha.md) keep status authority
**Verified against:** `main` at `edb5e62a8` on 2026-11-29, by reading the named files

## How this record was made

The owner asked on 2026-11-29 that "my prompts are actually being captured and updating anything existing that conflicts". Every prompt in the five session transcripts kept on the owner's machine (535 prompts, 2026-09-23 to 2026-11-29) was extracted; those from 2026-11-09 to 2026-11-29 were compared with the session memory and with this repository's records, and each quotation below was checked against the extracted text. The prompts themselves are kept on the owner's machine in `.ai/chats/` (see [.ai](../../.ai/README.md)); they are not published.

Quotations keep the owner's typos. Profanity and words aimed at the assistant are left out and marked […]. The owner's notification address is not repeated in this public record.

## The owner's words, 2026-11-24 to 2026-11-29

| Subject | The owner's words | Where it lives now |
|---|---|---|
| Components | "rrflowKV is suppose to be properly pulled into this repo and truly be its own A low-level, versioned, embedded, ACID-compliant, key-value database for Rust. rrflowCX (think of this as surrealDS) rrflowMX rrflowLSM rrflowCLD rrflowQL rrflowTX is TT transaction time" (11-25) | [Framework](../architecture/code-structure-and-conventions.md) 1.2; `rrflow-tx` and `rrflow-kv` are not crates yet |
| The engine as one binary | "should be a binary in the end that wraps and properly has a true database port running the ability to create new instances new ports while having it optimzied acid, concurrent writes, dynamically triggers bm25, ANN, turboquant, reasoning is fast and integrates with swag and lfg while also working on its own" (11-25) | No single record held it; now here. Instances and ports: [instance topology](../architecture/instance-topology.md). ACID proof: framework 4, package 11 |
| rrflowCX | "CX is connections distrubuted services so we can scale have it on our cloud hosted solution that we offer free and paid tiers for eventually" (11-25) | [System overview](../architecture/system-overview.md), framework 1.2 |
| rrflowMX | "MX was never folded into KV a memory and knowledge layer for AI agents that runs on the same underlying engine as the rrflowDB database platform" (11-25) | **Open conflict 1** below |
| Patterns | "properly pulling each module into the engine per strict real world platform industry file and folder patterns properly nesting and grouping them canonically aligned naming […] that lead to boring predictable patterns" (11-25) | Framework 1 |
| Processes | "separate clean processes and ability to pause services to patch or stop clearly" (11-25) | Framework 1.6; not built ([POAM-088](../poam/rrflow-1.0-alpha/poam-088.md)) |
| Development code | "dev/trace/debugging code gets authored for our internal build is properly captured" (11-25) | Framework 1.3 (`dev/`); no crate has it yet |
| Golden patterns | "golden patterns for our services, and utils and app wide for feature specific having it all properly colocated and hypermodular", enforced "with our devtool that will allow us to easily create hard errors" (11-25) | Framework 1.3 and 3 |
| Repositories | "we will keep it a monorepo for now however have clear workspaces defined for each" (11-25) | Framework 7 |
| Boundaries and order | "when I say rrflowDB i am expecting boundaries/domains to actually reflect rrflowDB rrflowKV rrflowTX rrflowCX rrflowQL rrflowMX"; "rrflow runinning is represented by RRD reason ready Daemon"; "first i need to prove i have acid and all finally captured and every capability of surreal is rpresented faithfully in my engine to then fix the file and folder structure of connectome to properly parallel rrflow" (11-25) | Framework 1.2 and 4; [roadmap](rrflow-1.0.md) |
| Connectome products | "I am expecting connectomeML connectomeSTUDIO where we have it built properly" (11-25) | No record held it; now here. Not built |
| macOS | "mac is not being built correctly the source needs to be built properly and tested we might want to halt until i get my macbook up or properly have the public available CI triggering mac properly" (11-25); "that macOS code is not right and you have never gotten that runner to run focus on it after" (11-26) | Framework 4, package 13 |
| Lexicons | "a proper lexicon/dictionary for the AI and this project properly taking terms and having a separate one for the dedicated second brain/DevUniverse" (11-25) | [POAM-095](../poam/rrflow-1.0-alpha/poam-095.md) |
| New code allowed | "add the new code while getting our foundation faithfully established. I should be able to have rrflowKV rrflowQL rrflowDB work so they then properly take the rrflowTX rrflowLSM rrflowCLD these all trigger in ms" (11-26) | Lifts the 11-24 freeze; system overview corrected here |
| Pre-release | "STOP TREATING THIS LIKE ITS A […] PRODUCT I HAVE NO RELEASE NO […] REASON TO HAVE COMPATIBILITY" (11-26) | `AGENTS.md`, [lessons](../../.ai/lessons.md) |
| The component table | pasted by the owner on 11-26, quoted in full below | Framework 1.2, `architecture.toml` |
| No kernel | "there is no kernel only rrd-engine […] RRD is my daemon running service for rrflow. Like you see engine.exe that is the running daemon" (11-26) | Layout of 2026-11-27; system overview term corrected here |
| Self-describing names | "i wanted self-describing folder names clear […] and core should be monitored to avoid being a dumping ground" (11-26) | `architecture.toml` `[core]`, framework 1.3 |
| The plan | "get it […] fully planned out properly in a plan properly under .ai folder […] i want errors to surface after rename so align and fix no compatibility […] Use surrealDB github scaffolding for inspiration" (11-26) | [`.ai/plans/engine-restructure.md`](../../.ai/plans/engine-restructure.md) |
| The framework | "truly boring predictable platform industry folder and file names over and over patterns repeated framework being built opinionated so we have this scale schemas are minimam requiremetns defined" (11-27) | Framework |
| rrflowTX | "TX should be our time transaction so in as fast as fast as fast as possible stressing fast we are doing hudnreds thousands of questios right, while then having it default rulings we can over i.e the ability to have our reasoning get optimized and tuned with our devtools built for bvisual quality of life and social content that will help get it picked up" (11-28) | No record held it; now here and framework 1.2. Not built |
| Authoring before measuring | "wait on the benchmark it is more important you have thi truly authored […] we have confogiruations [properly grouped and we are repeating boring predictable patterns that are allowed to go 4 deep for now" (11-28) | Framework 1.3 and 1.4; `limits.depth` and the `config` rule in `check_code_shape.py` |
| Review first | "If you disagree before any new code the documentation and the github repo and connectome needs tobe reviewed […] I wanted the ability to mindmap […] a true reasoning bi-tempolar capable reasoning system […] the capabilities and efficiency of qdrant properly leveraged to enhance our vector and other code as I am an ambassador and have full permission to use their code" (11-28) | Framework 6 and 8; [workspace map](../architecture/workspace-map.md) |
| Instructions | "a way to update your instructions if necessary if that is what you see everytime you start planning or if there is a way to inject on start of reasoning" (11-28) | `AGENTS.md` (read at every session start); the prompt hook below |
| Capture | "ensure all branches are absorbed and that my prompts are actually being captured and updating anything existing that conflicts" (11-29) | This record; `.ai/chats/` |

The component table, as the owner pasted it on 2026-11-26:

| Crate | Role | Depends on |
|---|---|---|
| rrflowLSM | Hot disk persistence (custom LSM-tree, segment v6, compaction). | None (Leaf crate) |
| rrflowCLD | Cold/warm columnar storage (Vortex/Arrow segments, object store). | None (Leaf crate) |
| rrflowMX | In-memory working state, volatile buffers, vector/BM25 memory indexes. | None (Leaf crate) |
| rrflowTX | Distributed/local MVCC timestamps, ReadStamp, two-phase commit, conflict resolution. | rrflowLSM, rrflowMX |
| rrflowKV | Unified key-value abstraction routing reads/writes across memory, hot LSM, and cold columnar tiers. | rrflowTX, rrflowLSM, rrflowCLD, rrflowMX |
| rrflowCX | Distributed cluster transport, consensus, node routing, shard replication, and wire serialization. | rrflowKV, rrflowTX |
| rrflowQL | Lexer, parser, AST, DataFusion logical/physical planner, and graph/relational query execution. | rrflowKV, rrflowTX, rrflowMX |
| rrflowDB | Top-level multimodal coordinator uniting document, graph, relational, BM25, and ANN/TurboQuant engines. | All crates above |

No assistant message in the transcripts contains this table before the owner's paste.

## Earlier direction that no record held

Found by the 2026-11-29 audit; each is now recorded here. None is built unless the right column says so.

| Date | The owner's words | State |
|---|---|---|
| 11-09 | "can I create a dev tool agenthub factory board […] it uses rrflowDB […] so we can then have it shared state so AI can work together on the project properly" | No record, not built |
| 11-09, 11-11 | "i want the chats to be properly getting saved to the project under .ai folder I am suppose to have these skills and workflows"; ".ai folder is suppose to demand journaling my […] chats get saved my […] skills and workflows my docs my philosphy" | Chats: saved from 2026-11-29 in `.ai/chats/`, local. Skills, workflows and philosophy: not built |
| 11-10 | "I wont ever beat qdrant at first […] but i should be competitive and producing insane accuracy and rich planning" | Framework 5, decision on Qdrant code |
| 11-13 | "THIS NEEDS TO GROW OVER TIME […] KNOWLEDGE GROWING CODE GROWING VEVCTORING AUTOMATICALLY" | Follow-and-relearn is opt-in today |
| 11-14 | "im starting with 14b llm for swag and testing" | No record named a model size |
| 11-14 | "a plugin will/connector will be available via the catalog/marketplace for Claude/chatGPT/grok any frontierAI, as well as visual studio" | Narrowed elsewhere to an MCP connector |
| 11-14 | "I have an entire server what runners can I create to expedite this process so we can improve CI time" | Not answered; relevant to macOS (framework 4, package 13) |
| 11-17 | "[…] GITHUB DOES NOT EVEN CLEARLY STATE ITS A […] DYNAMIC BI TEMPORAL […] REASONING ENGINE" | `README.md` corrected here |
| 11-17 | "[the notification address] is for us to have the […] alarms and emails for the PR and if it passes or fails loudly" | Not built: alarms are GitHub issues ([CI operations](../operations/ci.md)) |
| 11-17 | "I should be able to fully control it like pgadmin for postgres, but layman friendly UI" | No record, not built |
| 11-17 | "the dynamic reasoning to 98% of the time hit the right toolcall or boundary/domain" | No record held the target; the classifier measured 54.5% ([DevWorld direction](devworld-owner-direction-20261116.md)) |
| 11-17 | "once canonical patterns are established and once they are in the codebase we have nudges dynamic behavioral state adapts and then tells AI to adhere to these" | Partly in the [DevAssist direction](storage-and-devassist-owner-direction-20261116.md) |
| 11-18 | "connectome and rrflow which need to support linux arm win macos" | ARM was dropped from the session memory; recorded here |
| 11-15 | The owner named rrflowLSM as the engine its earlier internal name belongs to; the words are quoted in the lineage record, the one place that name may appear | [Lineage record](../architecture/rrflowlsm-lineage.md) corrected here |
| 11-20 | "make sure we we replace the costar" | The [kernel contract](kernel-contract.md) says no record held COSTAR; Connectome's archived plans (`.agents/archive/2026-09-16/`) do |

## Conflicts only the owner can settle

1. **What rrflowMX is.** On 11-25 the owner called it "a memory and knowledge layer for AI agents"; the table of 11-26 calls it "In-memory working state, volatile buffers, vector/BM25 memory indexes", a leaf crate. `rrflow/mx` was built to the table on 2026-11-28 and holds the in-memory store. The system overview still uses the 11-25 meaning. Both cannot be one leaf crate: persistent agent memory needs storage below it. A reading that keeps both: rrflowMX is the in-memory layer, and the persistent agent memory the owner named "rrflowDB Agent Memory" in the same 11-25 message is a capability of rrflowDB that uses it. Not adopted until the owner says so.
2. **Parquet and Vortex in the product.** On 11-20 the owner said "paraquet was only suppose to be used to test and compare later with the harness" and that Parquet, Vortex and Fjall are "plugnplay modules for testing". A scope update of 2026-11-22 in the [reference-modules direction](reference-modules-and-reasoning-fabric-owner-direction-20261120.md) allows "swappable Vortex and Parquet backends" behind the product's cold-storage port and quotes no owner words. The product still writes Parquet ([POAM-090](../poam/rrflow-1.0-alpha/poam-090.md)).
3. **Second brain and DevUniverse.** [ADR-0006](../../.ai/decisions/0006-scoped-policies-and-preferences.md) calls them historical names. The owner used both as current on 11-17, 11-18 and 11-25. [POAM-095](../poam/rrflow-1.0-alpha/poam-095.md) already records this.
4. **Linux-only pull-request lanes.** The owner approved a light candidate gate on 11-14; on 11-18 the owner asked why the engine runs only on Linux. The light lanes are still Linux-only ([CI operations](../operations/ci.md)).
5. **rrflowCLD: canonical after compaction, or a copy first.** On 11-11 the owner decided that rrflowCLD becomes the canonical copy once compaction moves data into it ([tiered persistence](../reference/storage/tiered-persistence.md)). On 11-14 the owner sent back three proposals word for word: "Make CLD a columnar copy first, rather than a demotion tier? Adopt the borrow-or-build rule, starting with the vector index? Fold MX into KV, keeping the test-only reference". A session read that as accepting all three, and the [kernel contract](kernel-contract.md) records CLD as a columnar copy. The owner later rejected the third ("MX was never folded into KV", 11-25), so the reading of the first is not safe either. Neither record is changed here.
6. **Publishing the prompts.** The owner asked on 11-09 for chats to be saved "to the project under .ai folder". This repository is public, so they are kept locally until the owner says to commit them.

## Records corrected with this record

- [System overview](../architecture/system-overview.md): the freeze of 11-24 is marked lifted; "RRFlow kernel" is `rrflow-core` with no engine alias; the in-memory store's location; conflict 1 noted where rrflowMX is defined.
- [Roadmap](rrflow-1.0.md) and [roadmap index](README.md): the owner's order of 2026-11-25 and 11-26 replaces the kernel contract's package order and the earlier Connectome-first priority.
- [Kernel contract](kernel-contract.md): its order is marked superseded; the Lab is at `lab/`.
- [Lineage record](../architecture/rrflowlsm-lineage.md): the earlier internal name belongs to rrflowLSM, not the whole engine; MX was never folded.
- `README.md`: says what RRFlow is in the owner's words.
- [Framework](../architecture/code-structure-and-conventions.md): the owner's definitions in 1.2, processes in 1.6, the three kinds of code in 1.3, and the conflicts above in 5.
- [`.ai/README.md`](../../.ai/README.md) and `AGENTS.md`: where prompts are kept and how direction is recorded.
