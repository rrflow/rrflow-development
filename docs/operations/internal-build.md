# RRFlow internal build: measurement panels

**Status:** active development tool; lab crate, never in the signed distribution
**Coordinate:** `rrflow://rrflow-instance/data/operations/internal-build`
**Owner:** `lab/console` (`rrflow-lab-console`); measures the product from outside, as `architecture.toml` requires of a lab crate

The internal build is `rrflow-lab-console`. It shows four panels on one page,
each switched on or off with its own box; the choice is kept in the browser.

| Panel | What it reads | What it shows |
|---|---|---|
| Coverage | [`capability-coverage.json`](../reference/components/capability-coverage.json) | per component: rows built, partial, missing and rejected, by group, and every row |
| Latest run | the newest saved run | p50, p95, p99 and throughput per operation, RRD memory, bytes on disk |
| Run history | every saved run with the same label and workload | the latest run against the one before it, and each operation's p95 over time |
| Baselines and suggested defaults | runs of the baseline configurations and `suggested-defaults.json` | each configuration's score against the shipped one and the suggested `[storage]` values |

The coverage panel only counts the record; the record stays the authority, and
`scripts/ci/check_capability_coverage.py` keeps it honest. No number on the page
is typed in by hand.

## Measure a running RRD

```sh
cargo build --release -p rrflow-cli -p rrflow-lab-console
target/release/rrflow serve --project <project> &
target/release/rrflow-lab-console measure --project <project> --label <name>
target/release/rrflow-lab-console serve        # panels at http://127.0.0.1:9479/
```

`measure` signs in with the project's local operator credential, writes into a
table of its own (`console_<time>`), and times, at the caller:

- `transport.capabilities`: an unauthenticated GET, the floor every request pays;
- `write.single`: one record per rrflowQL transaction; `write.batch`: 100 records per native commit;
- `read.point`, `query.filter`, `query.order_page`, `query.count`: rrflowQL reads;
- `search.text`: BM25 `MATCH`;
- `vector.write`, `vector.search`, `vector.search_filtered`: exact search through the vector API.

Every read is checked against the data the console wrote (row counts, and the
brute-force nearest neighbours for exact vector search); a wrong answer fails
the run instead of being recorded. A run is saved as one JSON file under
`.rrflow/dev/console/runs/` (ignored by Git) and is never rewritten.
`--smoke` runs a small workload for a quick look; it is never a source of a
default.

The console finds the checkout from the folder it is started in, or above it, and
otherwise from the checkout it was built from; `--repository DIR` overrides both.
Until this machine has runs of its own, `serve` and `panels` show the baseline
runs committed under
[`docs/evidence/console-baselines-20261208/runs/`](../evidence/console-baselines-20261208/README.md),
and say so when they start. New runs are always saved to the local folder, never
to the evidence.

## Baselines and suggested defaults

```sh
target/release/rrflow-lab-console baseline --rrflow target/release/rrflow --repeats 3
```

`baseline` installs a fresh project for each configuration with the public
`rrflow install` flow, sealing a `[storage]` configuration made from the bundled
`rrd/engine/assets/install/default-engram-configuration-v3.toml`, serves it on
`127.0.0.1:9478`, measures it and stops it. The configurations are in
`lab/console/src/baseline.rs`: `shipped`, `no-cold-history`, `small-memory`
and `large-cache`. A setting that is not already in the bundled file is
refused, not added.

It then writes `suggested-defaults.json`: for each configuration, the
geometric mean of its median p95 per operation divided by the shipped
configuration's, lowest first. Scores within 5% of the best are a tie; a tie
that includes the shipped configuration keeps it, because nothing measured says
to change it, and any other tie goes to the lower peak resident memory. The file names the runs, the machine and the rule. It is a suggestion
and changes no installed or bundled configuration.

Measured baselines are kept as evidence under `docs/evidence/` with the machine
they ran on; numbers from one machine are not a default for another.
