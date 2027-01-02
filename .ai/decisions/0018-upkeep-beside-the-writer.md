# ADR-0018: The store's upkeep runs beside the writer, and a version's content is written once

**Status:** proposed architecture decision of the session, 2027-01-01, needed for the times that [ADR-0014](0014-a-project-of-any-size-loads.md) aims at; work goes on with it until the owner changes it. Not built
**Coordinate:** `rrflow://rrflow-instance/data/decision/0018-upkeep-beside-the-writer`
**Owner:** what the store's upkeep may hold while it works, and how often the content of one version is written
**Decision date:** 2027-01-01

## Context

Sampled on 2027-01-01 while this repository was loading: the store's upkeep takes 45% of the time and the loading step 47%, and together they fill one core of 24. The code shows why. The whole store is behind one lock (`rrflow/kv/src/hot/store.rs`). A commit takes it to write, and a step of upkeep takes it for as long as it needs to read segments, merge them and write the result. Every other reader and writer waits.

The second cause is how much is written. A record's content is written three times as text: in the change log, in its history entry, and in its current copy. A relation's is written seven times, because both directions hold it too, each as history and as current. 228 MB of store for the first 1,048 parsed files is the result.

## Decision

1. **Upkeep prepares without the lock.** Writing a full memory table out, merging segments and exporting cold history each pin what they read, work beside readers and the writer, and take the lock only to put the finished result in place. The step that puts it in place checks that the segments it read still stand, and applies its change to the newest list of segments; a flush in between does not throw a merge away. What a running step writes is registered from the start, so that cleaning up does not remove it. A commit never merges or flushes by itself; it waits only when a hard limit is reached. While a full memory table is being written out a second log takes the next commits, and recovery replays both in order.
2. **A version's content is written once,** in the change log. The history entry names the change by its cursor and does not repeat it. A direction entry of a relation holds what a traversal needs: the other end, the kind, the relation's identity and its times. From then on the change log is the only place of a version's content: no part of it is ever removed while a history entry names it, and this decision removes none.
3. **The current copy stays a full copy,** because answers about the present read it ([the plan](../plans/answers-at-project-size.md), package 1).
4. **Cold history waits for a load to end.** It is exported from a snapshot when the writer has been quiet. Exporting frees no log.
5. **Commits keep their one order.** One writer at a time, and a commit is visible when its log entry is written, as today. How commits are prepared in parallel, or share a flush, is not decided here.

## Consequences

- The store's format changes. A store of an earlier build is refused by name and made again; there is no migration.
- A question about the past reads one more value for each version it returns. A question about the present does not.
- The memory for segments that a running merge has pinned counts against the store's limits.

**What proves it.** The crash tests of rrflowLSM run with a failure placed at every new step, among them between writing a merged segment and putting it in place. A commit measured while a large merge runs takes no longer than one measured without. Bytes written for each record and each relation are published before and after.

## Rejected alternatives

- **Smaller steps of upkeep under the same lock.** Shorter pauses, the same one core.
- **Turning upkeep off while loading.** Reads get slower with every segment, and the work comes due all at once.

## Links

- [The baseline plan](../plans/project-baseline.md), package 5
- [The commit path research](../docs/rrflowlsm/research/commit-path-architecture-research.md); [the relational store research](../docs/rrflowdb/research/relational-store-architecture-research.md), second place
- [Gate C](../../docs/roadmap/rrflow-1.0/gate-c.md); [POAM-077](../../docs/poam/rrflow-1.0-alpha/poam-077.md)
