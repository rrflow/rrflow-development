# Internal-build baselines, 2026-12-08

**Status:** active measurement evidence; one machine, one engine build
**Coordinate:** `rrflow://rrflow-instance/data/evidence/console-baselines-20261208`
**Owner:** [the internal build](../../operations/internal-build.md); measurement contract owned by [Gate J](../../roadmap/rrflow-1.0/gate-j.md), J-04

Four storage configurations, each installed fresh with the public `rrflow
install` flow, served, measured three times with the default workload and
stopped, by `rrflow-lab-console baseline --repeats 3`. The twelve run files are
in [`runs/`](runs/); the suggestion worked out from them is
[`suggested-defaults.json`](suggested-defaults.json). Render the panels from
them with:

```sh
rrflow-lab-console serve --runs docs/evidence/console-baselines-20261208/runs \
  --suggestion docs/evidence/console-baselines-20261208/suggested-defaults.json
```

## What ran

- Engine: release `rrflow` built from `main` at `a724c89` (the console's own revision, `4714b32`, is in each run file).
- Machine: Linux x86_64, 4 CPUs, a cloud container. Numbers from it are not a default for another machine.
- Workload, per run: 200 single-record rrflowQL transactions; 20 native commits of 100 records; 300 point reads; 100 each of a filter, an order-and-page and a count over the 2,200 records; 200 BM25 matches; 2,000 vectors of 128 dimensions in 20 batches; 200 exact and 200 category-filtered exact searches for the 10 nearest.
- Every read was checked against the data written; no run returned a wrong answer.

## Results

Median across the three runs of each configuration; p50 / p95 in milliseconds,
measured at the caller on loopback.

| Operation | shipped | no-cold-history | small-memory | large-cache |
|---|---|---|---|---|
| `transport.capabilities` | 2.8 / 3.5 | 2.8 / 3.3 | 3.0 / 3.5 | 2.8 / 3.3 |
| `write.single` | 3.9 / 4.8 | 3.8 / 4.4 | 3.6 / 5.1 | 4.0 / 5.2 |
| `write.batch` (100 records) | 11.1 / 13.0 | 11.1 / 12.2 | 11.7 / 12.9 | 11.6 / 12.9 |
| `read.point` | 3.5 / 4.2 | 3.5 / 4.3 | 3.7 / 4.5 | 3.5 / 4.3 |
| `query.filter` | 100.8 / 107.2 | 101.2 / 115.5 | 107.7 / 122.8 | 101.8 / 107.7 |
| `query.order_page` | 100.8 / 105.1 | 100.9 / 131.2 | 107.0 / 121.9 | 101.6 / 122.0 |
| `query.count` | 100.6 / 113.5 | 100.9 / 109.3 | 108.5 / 127.4 | 100.3 / 109.1 |
| `search.text` | 128.7 / 149.1 | 126.6 / 138.9 | 136.8 / 156.6 | 126.0 / 135.6 |
| `vector.write` (100 vectors) | 42.0 / 45.4 | 41.9 / 44.6 | 46.1 / 294.9 | 42.3 / 43.9 |
| `vector.search` | 88.0 / 103.0 | 86.6 / 92.3 | 100.6 / 116.5 | 88.0 / 97.4 |
| `vector.search_filtered` | 86.8 / 98.8 | 88.0 / 99.5 | 100.6 / 117.3 | 88.0 / 96.6 |
| RRD peak resident memory | 199 MiB | 187 MiB | 163 MiB | 199 to 207 MiB |
| project `.rrflow` on disk | 54 MiB | 51 MiB | 23 MiB | 54 MiB |

## Suggested defaults

Keep the shipped `[storage]` configuration. By the rule in
`suggested-defaults.json`, `no-cold-history` (0.99) and `large-cache` (1.00)
tie with `shipped` (1.00) within 5%, so nothing measured says to change it.
`small-memory` scores 1.28: it saves 36 MiB of memory and 31 MiB of disk but
its vector-batch p95 is 6.5 times the shipped one. A 512 MiB page cache bought
nothing on this workload, which fits in the shipped 64 MiB cache.

## What the numbers say

- **Every request pays about 3 ms before any work.** An unauthenticated GET
  takes 2.8 ms; a 404 takes 1.4 to 2.1 ms; each request writes and syncs an
  audit record. Recorded as [POAM-101](../../poam/rrflow-1.0-alpha/poam-101.md).
- **Queries over 2,200 records take about 100 ms**, filter, page and count
  alike, which points at a full read of the table on each query rather than
  the filter or sort. The engine reports no execution analysis for these
  queries, so the split between scan and transport was not measured.
- **Exact vector search over 2,000 vectors takes about 88 ms**, about 43 µs per
  candidate after the request floor, against the 1.2 to 2.7 µs per candidate
  that [POAM-080](../../poam/rrflow-1.0-alpha/poam-080.md) measured in process.
- **rrflowQL refuses a number literal on an `integer` field**; the workload
  uses an `unsigned` field. Recorded as
  [POAM-102](../../poam/rrflow-1.0-alpha/poam-102.md).

## Not measured

Concurrent clients, data larger than memory, restart and recovery time,
approximate vector indexes, graph traversal, and any machine but this one.
