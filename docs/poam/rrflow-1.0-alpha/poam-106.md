# POAM-106 — a very large project cannot be loaded

**Status:** active parent-owned POA&M detail
**Coordinate:** `rrflow://rrflow-instance/data/poam/rrflow-1.0-alpha/poam-106`
**Owner:** [RRFlow 1.0 alpha POA&M](../rrflow-1.0-alpha.md)

This detail is governed by the parent ledger; it cannot independently change
priority or closure status.

## Observed deficiency

Observed on 2027-01-01 with the release engine built at 13:52 that day, on Windows 11 with 24 cores and 63 GB, on clean clones outside this repository. The paths are of `be6783d08`; `~` is `rrd/engine/src/engine`.

| # | What happens | Measured or read |
|---|---|---|
| 1 | Kubernetes at `3d1b70f3` (32,134 files, 290 MB, 6,191 folders) is refused: "Git input observation bound exceeded" | after 193 seconds of `rrflow install plan`. One observation is kept for each folder, also where there is no ignore file, against `ignore_sources: 4096` (`~/installation/inventory/git_inputs.rs:327`). So every project with more than about 4,097 folders is refused |
| 2 | With folders taken out until that limit is met (25,015 files outside `vendor`, 228 MB, 4,018 folders), installing takes 13 minutes, and the load never ends | plan 189 s, apply 572 s, and 32 s more until the engine listens. 43 minutes later the first step of the load is done and refused: "attunement worker lease is stale, expired or foreign". It had worked under a lease of 60 seconds (`~/attunement/follow.rs:24`) that is not renewed while a step runs. The follower then begins again. No file was visible in the 57 minutes observed; memory stayed under 80 MB and one core was used in part (1,192 s of processor time) |
| 3 | The tree is scanned about ten times in a first load, by one thread | each scan looks at a file about eight times and opens all folders above it each time (`~/installation/inventory/{walk,scan}.rs`, `rrflow/lsm/src/filesystem/source.rs:254`) |
| 4 | The file list must fit one change set and one last commit | read, not run: the whole is checked against 64 MiB before it is split, the last commit holds every path and must fit 16 MiB. The estimate is about 12,500 entries (`~/attunement/inventory.rs:240`, `inventory/publication.rs:367`) |
| 5 | On a clone of this repository (4,194 files, 52 MB) the engine listens after 120 s, has listed the files after 190, shows the first parsed one after 280, and ends after 550 with 1,693 files parsed | about 7 files and 500 records a second, on one core of 24 |
| 6 | Half of the loading thread's time is not writing | of 29.9 s of processor time in a 25-second sample: publishing 21.0%, reading the whole inventory again 10.6%, trial commits that only measure a size 9.4%, reading file states again 2.7% (`~/attunement/parse/step.rs`, `batch.rs`) |
| 7 | Loading and the store's upkeep take turns | 47% and 45% of the same sample. A step of upkeep holds the lock of the whole store until it is done (`rrflow/kv/src/hot/store.rs:241`) |
| 8 | Cold history is exported while the project loads | 13.7% of the sample |
| 9 | Spans are stored and indexed, and nothing reads them | `~/attunement/parse/records/facts.rs:184`; about a quarter of this repository's records, by arithmetic |
| 10 | Seven of ten symbol records are mentions of a name and not definitions | 60 files counted: 776 definitions, 1,795 mentions |
| 11 | An engine with nothing to do uses about a quarter of a core | 8.1 of 30 seconds, in opening files: the tree is walked every 5 seconds |
| 12 | No statement can ask which files were left out, or whether an entry is a file or a folder | the entry keeps this in a field `kind`; asked for `kind`, a statement answers with the name of the table. 1,280 entries of this repository asked, 1,280 times `source-tree-entry` |
| 13 | A folder named `build/`, `dist/`, `target/` or `coverage/` is left out also when it holds files that Git tracks | the default rules go by the name alone; in Kubernetes 33 tracked files under `build/` |
| 14 | Files that hold secrets are kept out by six patterns of names only | read, not run: `default-profile-v3.json` has `.env`, `.env.*`, `*.env`, `*.key`, `*.pem` and `*.p12`. Names such as `id_ed25519`, `.npmrc`, `.netrc`, `*.pfx` or `*.tfstate` are not covered, and the content is never looked at. Today the text of such a file is not read, because only Rust, Python and Go are; it can be picked and given to an outside worker. It must be closed before the text of every file is read ([ADR-0014](../../../.ai/decisions/0014-a-project-of-any-size-loads.md), decision 11) |
| 15 | A finished job can be followed by another only if it ran no stage after the links between names | read, not run: `rrd/contract/src/attunement/replan.rs:143` and `~/attunement/replan.rs:166` name the stages that may be followed. With a new stage in the plan the next edit would be refused at every round |
| 16 | After the process is killed the load does not go on where it was | read, not run: an unexpired lease is waited for, up to 60 seconds (`~/attunement/follow.rs:328`), then the job is replaced by one that begins at its first stage (`replan.rs:400`). Within a job any other commit sets the position back to the beginning (`inventory/publication.rs:270`) |

## Impact

The product's first step, adding a project and seeing it, fails for a large project and takes minutes for a small one. Everything that builds on a loaded project, context for AI sessions, links, vectors and tables, cannot be shown on one.

## Remediation

[The baseline plan](../../../.ai/plans/project-baseline.md), packages 2, 5 and 6, under [ADR-0014](../../../.ai/decisions/0014-a-project-of-any-size-loads.md) and [ADR-0018](../../../.ai/decisions/0018-upkeep-beside-the-writer.md): no limit that counts the project, one read of each file, pages, several parsers and one writer, no trial commit, upkeep beside the writer, and edits learned from the operating system. What [POAM-105](poam-105.md) says about single steps of loading stays there.

## Owning gates

D-03 owns the inventory, D-04 the parsing, D-05 the links and indexes, C-07 the store's upkeep, I-01 the event that the notice of an edit is carried by.

Roadmap owners: [Gate D](../../roadmap/rrflow-1.0/gate-d.md), [Gate C](../../roadmap/rrflow-1.0/gate-c.md), [Gate I](../../roadmap/rrflow-1.0/gate-i.md).

## Closure evidence

None yet. Closure needs `scripts/dev/real_project/load_proof.py` to meet every loading target of the plan on Kubernetes at the named commit and on this repository, and the same seen in Connectome.
