# RRFlow comparison lab

**Status:** active evaluation tool; results are diagnostic and qualify no release gate
**Coordinate:** `rrflow://rrflow-instance/data/reference/evaluation/comparison-lab`
**Owner:** maintained comparisons of RRFlow against other systems, and the report any lab test writes

The lab shows RRFlow beside other systems on one frozen workload, so that
optimization work starts from a measured gap instead of a guess. It runs one
typed test package against RRFlow, Qdrant, SurrealDB, Milvus, Lance, or any custom
system. It belongs to the evaluation boundary of
[J-04](../../docs/roadmap/rrflow-1.0/gate-j.md#qualification-packages-and-optimization-decisions).

A lab result is not J-04 acceptance, and it supports no parity or superiority
claim. Gate J owns those requirements. The report has no winner field: it holds
measurements, declared questions and their answers, and its limits.

## What keeps a comparison honest

| Rule | How it is enforced |
|---|---|
| No system grades itself. | The harness computes exact answers before contacting a system and scores every reply against them. |
| Every system faces the same data. | The corpus uses arithmetic that IEEE 754 fixes exactly, and its digests match across x86 and ARM. `combine` refuses runs with different inputs or a different manifest. |
| Speed counts only at matched quality. | Queries per second at the target recall exists only for error-free cases that met the target declared before running. A system that never met it has no value, and a reader can see that. |
| Failures stay visible. | A system that fails, could not run, or lacks a capability appears with its reason. It cannot have results, and it cannot read as a pass. |
| Each system runs alone. | `run_system.sh` starts one system fresh on the same cores and disk, measures it, then removes it. It refuses to start if a stale server is answering on that port. It also keeps `SYSTEM.host.csv` beside the run, and warns if the GPU was busy. Those samples can show that other work was running, but they cannot prove a host was quiet. |
| Versions are pinned. | Images are pinned by digest in the manifest, and each run records what the server itself reports. |
| Secrets stay out of files. | Manifests name environment variables only, and unknown fields are rejected, so a report can be published with its manifest. |

## Run a comparison

[`run_all.sh`](run_all.sh) does the steps below from the installed definitions, using
whatever is turned on. See [Definition packs](#definition-packs). This is the same thing by hand.

Build in release mode, because a debug build would misrepresent RRFlow:

```bash
cargo build --locked --release -p rrflow-lab-runner --bin rrflow-lab -p rrflow-cli --bin rrflow
export RRFLOW_LAB_BIN=$PWD/target/release/rrflow-lab RRFLOW_BIN=$PWD/target/release/rrflow
export RRFLOW_LAB_CPUSET=5-9,15-19 RRFLOW_LAB_CLIENT_CPUSET=0-4,10-14 TMPDIR=$HOME/lab-tmp
mkdir -p "$TMPDIR"
for system in qdrant milvus surrealdb custom-reference rrflow-exact rrflow-hnsw rrflow-turboquant; do
  eval/lab/run_system.sh "$system" runs/vector-small
done
"$RRFLOW_LAB_BIN" combine --manifest eval/lab/vector-small.json --in runs/vector-small \
  --out runs/vector-small/report.json
```

The core sets above fit an NVIDIA GB10: its ten fast cores serve and the rest
drive the load. Use your host's topology. `TMPDIR` must be on the disk under
test, since a RAM-backed `/tmp` would flatter whatever stores its data there.
Keep the run directory: it holds every latency and recall sample, and the report
binds those files by digest.

### In a pod

Set `RRFLOW_LAB_POD` to the name of the container `run_system.sh` runs inside, and each system
container joins that container's network, the way containers share one in a Kubernetes pod.
Every endpoint is then the pod's own loopback, so RRFlow's client still connects only to
`127.0.0.1`, and nothing is published on the host. Each system's data goes to a named volume the
run creates and removes. Its container name begins with the pod's, so two runs on one host do not
collide, and probes measure the container and volume this run created.

A pod maps no ports, so a system must listen on the port its endpoint names. Qdrant and SurrealDB
are set to. A system that listens elsewhere, such as Milvus's health port, is refused in a pod and
says why. Without `RRFLOW_LAB_POD` nothing changes.

[`pod.sh`](pod.sh) does all of it on any host whose Docker daemon the shell can reach, Docker
Desktop on Windows included, with nothing else installed:

```bash
eval/lab/pod.sh vector-small runs/vector-small qdrant surrealdb-4 rrflow-hnsw rrflow-turboquant
```

It builds the `lab` target of [`.devcontainer/Containerfile`](../../.devcontainer/Containerfile), the
development container's pinned toolchain plus the Docker CLI, and starts it as the pod. Inside,
[`pod_run.sh`](pod_run.sh) builds `rrflow-lab` and `rrflow` in release mode from this checkout,
which is mounted read-only, runs each system alone, and combines the report into the run
directory. Before each system it records what else the Docker host is running, as
`SYSTEM.neighbors.csv`, because a shared host is a condition to state, not to hide. The runner
gets the host's Docker socket, which is control of that daemon. That image's toolchain is amd64
only, so on an ARM host use `run_system.sh` directly for now.

RRFlow's arms run as processes inside the runner, so they share its cgroup and report resident
memory, while every other system is its own container with cgroup memory. Server limits are not
yet declared for either.

The lab prints transient JSON progress events on stderr for prepared
collections, started and completed ingest batches, index build, and search
cases. Completed batch counts mean the adapter call returned successfully;
they do not establish durable recovery or search readiness. Progress output is
not an audit record or a completed report. Capture stderr explicitly if it is
needed later, and review server error text before sharing it. Progress output
occurs outside query-case timing, but a slow stderr consumer can delay the
run and affect ingest or index timing and the overall host environment.

Container cleanup uses the ID returned by a successful Docker creation. A
name conflict or invalid response fails without deleting a pre-existing named
container. If Docker creates a container but its response is lost or invalid,
the launcher cannot prove ownership and may leave it for an operator to inspect.

Run on a host with nothing else working. On a GB10 the CPU and GPU share memory and
power, so GPU work can slow a search without showing as CPU load. Repeat a run before
trusting a surprising number: a single run cannot tell a slow system from a busy host.

## Bring something in

| To bring in | How | Example |
|---|---|---|
| A system | Reached over a network: one definition file with its connector, no source change. A library: a thin adapter beside its definition ([ADR-0013](../../.ai/decisions/0013-adapters-for-outside-systems.md); not built) | [`systems/qdrant.json`](systems/qdrant.json) |
| A dataset | [`import_corpus.py`](import_corpus.py), then a manifest pinning its digests | [`vector-coco-i2i.json`](vector-coco-i2i.json) |
| Another harness's results | `rrflow-lab import`, which labels them as imported | VectorDBBench |
| Awareness of what is new | [`sources.json`](sources.json) and [`check_sources.py`](check_sources.py) | Every suite and system here, and the REA list |

A system is one file in [`systems/`](systems), with its pin and how it starts. A test is one file in
[`tests/`](tests), with its data and workload, the systems it uses, and only what differs for it. The
`vector-*.json` manifests are generated from those by `rrflow-lab resolve-all`, and a test holds them
equal, so moving to a newer release means changing one file.

Adding a system keeps the runs already made, because a report's runs share the test and not the
whole manifest. Changing a system's binding means rerunning that system.

### A dataset

The lab reads real vectors from files named by their own digest, which stay outside the
repository. Install from the locked requirements, convert a dataset from
[ANN-Benchmarks' table](https://github.com/erikbern/ann-benchmarks#data-sets), and point
the lab at the directory:

```bash
python3 -m venv ~/lab-import && ~/lab-import/bin/pip install --require-hashes -r eval/lab/import-requirements.txt
~/lab-import/bin/python eval/lab/import_corpus.py coco-i2i-512-angular.hdf5 ~/lab-corpora
export RRFLOW_LAB_CORPUS_DIR=~/lab-corpora
```

The conversion refuses a file whose published neighbors disagree with an exact search, and
the lab refuses a file that does not match its digest. Check a dataset's terms before using
it. Such a dataset has no filter field, so its categories are assigned from a seed.

### Another harness's results

`run_system.sh` can drive a pinned Qdrant, Milvus or Lance with VectorDBBench, on the same
cores and disk as a lab run. Install it from its locked requirements, run it, then restate its
result file in this lab's report:

```bash
python3 -m venv ~/lab-vdbbench && ~/lab-vdbbench/bin/pip install --require-hashes -r eval/lab/vdbbench-requirements.txt
RRFLOW_LAB_VDBBENCH=~/lab-vdbbench/bin/vectordbbench RRFLOW_LAB_VDBBENCH_CASE=Performance1536D50K \
  eval/lab/run_system.sh qdrant runs/vdbbench
rrflow-lab import --from vectordbbench --result runs/vdbbench/qdrant.ef-128.vdbbench.json \
  --harness-version 2.0.0 --recall-target 0.95 --out imported.json
```

It downloads its own dataset the first time. Set `RRFLOW_LAB_VDBBENCH_EF` to try another search
setting. It embeds Lance in its own process, so that case runs on the harness's cores.

The report is labelled `imported` and keeps the source's version. Only named result fields
are read, so its connection settings stay out. Use it to cross-check a lab test's direction:
the two used different data and clients, so they do not form one ranking.

### What is new

`check_sources.py` reports which outside sources have moved past their pin. It changes
nothing, because adopting a newer version starts a new comparison. `status` says whether a
source is in use, planned, only watched, or left out and why.

## Add a system

A system reached over a network joins with one file, `systems/<id>.json`, and no source
change: one adapter runs whatever a definition's `connector` describes. A system that is a
library joins by a thin adapter beside its definition, named for what it adapts; that is
not built. [ADR-0013](../../.ai/decisions/0013-adapters-for-outside-systems.md) owns the rule. Add the file, list the system in a test under
`tests/`, and run `rrflow-lab resolve-all --tests eval/lab/tests --systems eval/lab/systems
--out eval/lab`. The next run uses it; nothing is rebuilt.

The file has the system's `binding` (where it listens, its index, its search settings, the
environment variables that hold its credentials), how it starts (`launch`), and the
`connector`: each HTTP request the lab sends and where the answer is in each reply.

| Part of the connector | What it says |
|---|---|
| `headers` | Sent with every request. `{{secret}}`, `{{principal}}`, `{{instance}}` and `{{basic}}` come from the named environment variables. |
| `names` | The system's own words for the lab's metrics and indexes. A name left out is one the system does not have. |
| `indexes` | Which of `exact`, `hnsw`, `turbo_quant`, `ivf_rq` it builds. |
| `success` | What every reply must say, for a system that answers HTTP 200 when a request failed. |
| `version` | A request, and the reply put into words. |
| `prepare` | Requests that drop earlier lab data and create an empty collection. |
| `ingest` | How one point is written, and the request that loads a batch; `max_points_bytes` splits it. |
| `ready` | Requests and waits until search reflects every point. A wait can also name the reply that means failure. |
| `search` | The request, the pointer to the list of results, and the pointer to an id in one result. |
| `evidence` | What the system itself says served the searches. |
| `teardown` | Requests that remove the lab data. |

A request has a `method`, a `path` and a JSON `body` or a plain `text` body. `{{name}}`
places a value: `collection`, `dimensions`, `metric`, `index`, `m`, `ef_construction`,
`partitions`, `k`, `vector`, `category`, `ef`, `exact_rerank`, `nprobes`, `points`. A string
that is exactly one placeholder becomes the value itself, so a number stays a number.
`when` sends a request, or `merge`s part of a body, only for an index or when a value is
present. `parts` name pieces of text a query language needs in the middle of a statement.
The whole shape is in [`lab-system-v1.json`](../schemas/lab-system-v1.json), and a
definition with a misspelt name, or a value used where it cannot exist, is refused before
any request is sent.

Four definitions show the range: [Qdrant](systems/qdrant.json) (JSON over REST),
[Milvus](systems/milvus.json) (HTTP 200 on failure, several steps of readiness),
[SurrealDB](systems/surrealdb.json) (a query language as text, HTTP Basic, loads split by
size) and [the reference system](systems/custom-reference.json).

What a definition cannot describe yet: a system that is not reached over HTTP, a sign-in
that takes more than fixed headers, and anything but vector search. A system like that
sits behind a small HTTP shim until the format grows.
[`reference_custom_system.py`](reference_custom_system.py) is such a shim in about 90
lines of standard-library Python, and Lance's is [`lance_system.py`](lance_system.py);
their six routes are the connector in `systems/custom-reference.json`. Report evidence if
you can, because an index that goes unused looks like a good result.

Two things go wrong silently in a shim, and both happened to Lance's:

- **The transport can be the measurement.** Every run states `request_floor`, what the system's
  cheapest request costs at the busiest client count. A search cannot beat it, so a latency close
  to it measured the transport. A shim that writes headers and body separately with Nagle on stalls
  about 40 ms a reply on Linux, so set `TCP_NODELAY` or reply in one write.
- **The index can stop being the one declared.** Lance's `optimize()` merged 336 IVF partitions into
  7, which made a probe count mean something else while recall still looked excellent. Have the
  evidence state what was built, as Lance's now does, and check it against the manifest.
  [`check_lance_shim.py`](check_lance_shim.py) checks both for Lance against a real install.

If a system lacks a capability, declare that in the binding's `availability`
with a reason. Do not leave it out, since a gap is a result. `rrflow-routed`, which would
choose its capability for each request, is declared `unimplemented` this way.

Lance is embedded, so run it from a Python holding the locked requirements, and name that
Python in `RRFLOW_LAB_LANCE_PYTHON`:

```bash
python3 -m venv ~/lab-lance && ~/lab-lance/bin/pip install --require-hashes -r eval/lab/lance-requirements.txt
export RRFLOW_LAB_LANCE_PYTHON=~/lab-lance/bin/python
```

## Add a test

The lab's report is independent of any workload. A test declares its own
dimensions, metrics, verdicts and views in [`lab-report-v1.json`](../schemas/lab-report-v1.json),
so a client renders it from that data, and a new test needs no new components.
Today's test packages are the vector comparisons in `vector-small.json` (20,000 points),
`vector-100k.json` (100,000 points) and `vector-medium.json` (200,000 points), plus
`vector-coco-i2i.json`, which uses 113,287 real image embeddings. All but the smallest also run
RRFlow with raised read limits through `engine_settings`, because its installed defaults refuse
a search at those sizes. Graph,
lexical and mixed workloads should add their own manifest and driver, and write
this same report.

Change a test deliberately: changing its corpus, workload or quality target changes its
digest, and runs from before and after cannot be combined.

## Definition packs

Tests, systems and sources travel as a definition pack, the way an antivirus update
does: one signed text file, sent and installed apart from the app. The lab runs from
what is installed.

### Use it

| To | Run |
|---|---|
| Sign what changed in `eval/lab` and install it here | `rrflow-lab definitions publish` |
| Get the newest pack on another machine | `rrflow-lab definitions update --from FOLDER` |
| See what is installed and what needs attention | `rrflow-lab definitions status` |
| See what would run, and why anything would not | `rrflow-lab plan` |
| Run one test and get its report | `eval/lab/run_all.sh TEST_ID RUN_FOLDER` |

`publish` makes the signing key the first time, picks the next number, writes a full
pack and a patch to an outbox, and says what changed. With nothing changed it publishes
nothing, unless the pack has under 30 days left. Copy the outbox to another machine, or
share it. `update` then takes the newest pack that checks, by patch if it applies and in
full otherwise, and remembers the folder. `run_all.sh` updates on its own before it runs.

Everything lives in this user's data folder: `%LOCALAPPDATA%\rrflow\definitions` on
Windows and `~/.local/share/rrflow/definitions` elsewhere. Set `RRFLOW_LAB_HOME` to use
another. Add `--json` to `status`, `plan` or `settings` to give the same facts to a program.

### Change what runs

| To | Run |
|---|---|
| See every toggle | `rrflow-lab settings` |
| Turn a system or test off or on | `rrflow-lab settings off qdrant`, `settings on qdrant` |
| Tune a system | `rrflow-lab settings tune qdrant m=32 ef=24,48` |
| Allow a system's launch on this machine | `rrflow-lab settings approve qdrant`, or `--all` |
| Go back to what was published | `rrflow-lab settings reset`, or `reset qdrant` |

RRFlow's own graph also takes a highest layer and a seed. A system that has RRFlow build
an HNSW index states them in its `rrflow_hnsw` block, the adapter has no value of its own,
and the engine's contract says which values it accepts. `max_level` and `seed` tune them.

Tuning accepts `m`, `ef_construction`, `max_level`, `ef`, `bits`, `seed`, `partitions`,
`nprobes` and `engine.NAME`, where the system's index has that setting. Settings stay on
this machine, and a new pack keeps them. None of them can flatter a result:

- **A system turned off stays visible.** The report lists it as unavailable, with why.
- **A tuned run cannot pass as the baseline.** Its binding digest differs, so it cannot
  join an untuned run's report, and its limits state what was changed.
- **A launch is held until approved.** A pack can change which container or program
  starts, so nothing new starts until a person approves that exact launch on that machine.
  A later change holds it again. Publishing approves what it signed, on that machine only.
  RRFlow's own engine needs no approval, because it is the binary being tested.
- **A declared gap stays a gap.** No setting can turn it on.

A report's runs record the pack's number and manifest digest, and whether it had expired.

### What keeps a pack safe

- **Signed.** A pack's manifest is read only after its Ed25519 signature checks
  against a trusted key, and it names every file by size and SHA-256.
- **Trust does not come from a folder.** A build pins its publisher's public keys in
  [`lab-trusted-keys.json`](../../lab/definitions/assets/lab-trusted-keys.json).
  Another publisher is trusted only by `rrflow-lab definitions trust --file FILE`.
- **It only moves forward.** A lower sequence is refused, and so is the same
  sequence with different content. `definitions revert` steps back locally, states
  its reason, and keeps that floor. To undo a bad pack for everyone, publish a
  higher sequence with the old content.
- **It expires.** An expired pack cannot be installed. One that expires after
  install keeps working, and `status` says it is stale.
- **It holds data.** Only JSON at confined paths, with no code and no datasets.
- **A patch has no language.** It carries the changed files and reuses the rest by
  digest. If the store lacks one, a full pack is used. A failed install changes nothing.
- **Nothing here fetches.** A pack arrives as a local file, and installing runs nothing.

Keep the signing key private and backed up. Anyone holding it can publish tests your
machines will trust. If it is lost, a new key has to be pinned in a new build. On Unix a
key file that others can read is refused.

`rrflow-lab definitions` also has `keygen`, `build`, `patch`, `verify` and `install` for
scripting and recovery, such as choosing a sequence by hand after losing a home folder.

## Published results

`rrflow-lab compare --report runs/x/report.json` shows a run's seek time and answer
quality beside what others have published, and `run_all.sh` prints it at the end. Without
`--report` it lists what is published. Add `--details` for each source's address, its notes,
and what differs.

A published number is a claim someone else made, and much of what is easy to find misleads.
So [`references/`](references) holds one file per source, and it travels in the signed pack:

- **Every row names its source.** Each has an address, the exact words or data row it came
  from, who measured it and what kind of source that is: independent, peer reviewed, a
  vendor's own, a competitor's, or the authors' own.
- **Nothing is ranked unless every condition matches.** A row sits beside a test only if its
  dataset, top-k, recall and hardware class all match, and whatever a source leaves unstated
  counts as a difference. Everything else is shown for context, with what differs. The output
  has no winner and no ranking, and it never sorts by speed.
- **Speed counts only at matched quality.** It comes from the report's speed at the recall
  target, so a system that missed the target has none, and says why.
- **Answer quality is not invented.** The lab has not measured it, because that takes a reader
  and a judge model, and none has been approved. Published scores list their reader and judge
  where known, and a contested one is marked. No ranking is accepted across these benchmarks.
- **A stale source says so.** Each records the day it was last read at its origin, and one not
  reread within 60 days is flagged.

No test here uses a dataset that has published results, so today every row is context only.
Importing one, such as `glove-100-angular`, and naming it in a test's `reference_dataset`
would leave fewer differences, though that row ran on one core, so its hardware would still
differ. Published rows will rarely match on everything. The strongest comparison is the one the
lab makes itself: every system on one host, on the same data, under the same rules.

[`check_references.py`](check_references.py) downloads each source and reports any quoted number
no longer found there. Finding a number shows it is there, and not that a row attributes it
correctly, so read a source before changing its row.
## Test whether something helps an agent

Vector tests say how fast a system finds nearest vectors. They say nothing about whether it
helps an agent do real work. `agent-tasks` measures one planning heuristic, with
[`tasks/rrflow-package-planning.json`](tasks/rrflow-package-planning.json) as its first package.

Each task comes from a merged pull request: the behavior its brief asked for, at the revision it
started from, with the files it really changed as an answer the agent never sees.
[`extract_package_tasks.py`](extract_package_tasks.py) builds them. The design is frozen in the
manifest before any run, and a run from a different design cannot join a report. Runs are paired
across arms. A single repetition per task can use an exact paired McNemar test once
every scheduled pair is usable; repeated runs of a task are correlated, so the
current report marks their paired verdict inconclusive. Provider failures and
missing runs remain visible and cannot be counted as incorrect plans. An arm with
no repository is a leakage check; a low observed file-match rate does not prove
there is no leakage.

The measured outcome is whether a plan names enough files from one historical
change. It is not a correctness or completion test: alternative valid plans can
name other files, and no implementation or test is executed by this score.
Independent executable test oracles and evaluated answers remain future work.

A study is the small set of choices made over that catalog, in a file like
[`studies/rrflow-planning-pilot.json`](studies/rrflow-planning-pilot.json): stage, tasks, arms,
baseline, floor, models, repetitions, spend, and the name of the variable holding the key. Nothing
runs until it names models and a spend limit, because those are decisions for whoever pays.

[`study-requirements.json`](study-requirements.json) says what any study must do, why, and which
source that comes from. Check a study against it, then write its frozen plan, which is refused until
the binding requirements are met:

```bash
FILES="--catalog eval/lab/tasks/rrflow-package-planning.json --requirements eval/lab/study-requirements.json --sources eval/lab/sources.json"
rrflow-lab study-check --config eval/lab/studies/rrflow-planning-pilot.json $FILES
rrflow-lab study-plan --config eval/lab/studies/rrflow-planning-pilot.json $FILES --out plan.json
```

A pilot may run although it cannot answer the question, and its report says so. A confirmatory study
needs enough distinct tasks for exact McNemar to reach its alpha, and an audit proving capture.

```bash
rrflow-lab tasks-order --manifest plan.json
rrflow-lab tasks-run --manifest plan.json --task ID --arm ID --model ID --repetition N --checkout DIR --empty DIR --out runs/tasks
rrflow-lab tasks-audit --manifest plan.json --in runs/tasks --out audit.json
rrflow-lab tasks-combine --manifest plan.json --in runs/tasks --out report.json
```

`--checkout` is the task's repository at its `revision`, and `--empty` is an empty directory. An arm
with an MCP tool also takes `--mcp-config` and `--chunks`, the file `tasks-import --chunks-out` wrote.
Real runs use `claude --bare`, which keeps a person's memory and settings out and needs
`ANTHROPIC_API_KEY`.

Run one task in each arm first, then audit. The audit reads what the runs hold, per arm and per
field, and exits non-zero if anything required is missing. A finished run lacking data stays visible
and does not count, and neither does a run whose MCP server never connected, so a parsing gap costs
one run per arm and not a whole study. A run that reports no cost is charged at its per-run limit.

RRFlow cannot yet return a repository's content through its own path, so `rrflow-attuned` is a
declared gap. `rrflow-harness-import` searches text this harness imports through public operations,
and it measures lexical and graph retrieval and nothing more.

[`retrieval_signal.py`](retrieval_signal.py) measures that retrieval with no model: it sends each
task to the real `rrflow-mcp` process and scores the files returned, beside plain BM25 over the same
chunks. The [package journal](../../docs/evidence/change-journals/gate-j/reasoning-tests.md) has its
first results and what they do not show.

## Reading a result

The first measured results and their limits are in the
[package journal](../../docs/evidence/change-journals/gate-j/comparison-lab.md).
Every report carries its own limits, and these apply to all of them today:

- A system is `partial` when some requested cases fail or are truncated. The CLI
  exits nonzero, while the run and its raw samples remain available for combine.
  Incomplete cases retain attempts, successes, failures and truncation but do
  not enter the normal recall/speed curve or qualify for matched-quality speed.
  Individual failed-request durations carry a fixed category; the case summary
  holds the first error, which is untrusted server text and needs review before
  sharing. A report is not proof that arbitrary server responses contain no secrets.
- Matching benchmark-client metadata does not establish equivalent server CPU,
  memory, storage, or deployment. The server-resource verdict remains `not_run`
  until these conditions can be independently established.
- Clients are closed-loop, so results understate latency under overload.
- Ingest is one sequential writer, so it does not show parallel write capacity.
- `vector-small`, `vector-100k` and `vector-medium` use a synthetic mixture. The imported
  test uses real embeddings, but its filter categories are random.
- Memory compares an engine's resident set with a container's cgroup usage.

When an optimization claims to help, rerun the same manifest on the same host and
compare the two reports. Gate J's rule applies: change one thing at a time, and
reject regressions or explicitly review the tradeoff.


## Workbench integration to implement

The existing Connectome vector lens compares two searches on one engine; it
is not this cross-system lab. Its next consumer should read the lab's generated
report schema, show each system and case with failures, limits, input and binary
identities, and render the report's declared table, bars and curves. Unsupported
schema versions or view kinds must be reported explicitly. A selected report is
read-only diagnostic evidence, not an engine lifecycle transition or a parity
claim. Validate artifact sizes, digests and paths before accessing raw samples;
reject path escapes and changed bytes. A changed, partial or absent run remains
visible rather than inheriting a previous success. Tests must import real lab
output as well as exercise tampered artifacts and unknown views.

Launching a comparison is a separate capability: preview the project, binaries
and image digests, workload, endpoint scope, resource limits, storage, output
paths and cleanup before authorization. The selected engine owns authorized
effects and receipts; the workbench displays them. Preserve explicit adapter
selection, custom systems and a no-run/unavailable state. No UI action may
silently start a model, upload data, change a project, or declare a winner. A
later implementation must prove launch, interruption, restart, result readback
and comparison on the installed path; importing a report alone proves none of
those. The current candidate provides neither a Connectome lab report reader
nor this launch capability.
