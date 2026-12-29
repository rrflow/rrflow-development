# Workspace map

**Status:** active generated projection; do not edit. Written by `scripts/ci/workspace_map.py`
**Coordinate:** `rrflow://rrflow-instance/data/architecture/workspace-map`
**Owner:** none; [the development framework](code-structure-and-conventions.md) owns the layout and `architecture.toml` owns the crate list

Every crate in layering order, what it uses, and the subjects inside it. A subject is a file or
folder directly under the crate's `src/`.

## Outline

- RRFlow
  - `rrflow/`
    - `rrflow/core` (rrflow-core): Types that crates below the engine share: bi-temporal claims, identities, digests and the runtime model. No transport, no policy, no storage engine.
      - uses: nothing
      - subjects: `authenticated_log/`, `claim`, `data`, `digest`, `error`, `ident`, `reasoning_tree`, `reference`, `result_identity`, `runtime/`, `schema/`, `telemetry`, `temporal`, `trace/`
    - `rrflow/arrow` (rrflow-arrow): Typed Arrow rows and stamped batches shared by RRFlow execution and storage.
      - uses: `rrflow-core`
      - subjects: `batch`, `error`
    - `rrflow/lsm` (rrflow-lsm): Native RRD storage engine: versioned WAL, MVCC, segments, and manifests.
      - uses: `rrflow-core`
      - subjects: `batch`, `database/`, `error`, `fault_io/`, `filesystem/`, `inspection`, `io/`, `maintenance_limits`, `manifest/`, `memtable`, `mutable`, `mutable_memory`, `reclamation`, `recovery_budget`, `segment/`, `snapshot_bundle`, `tail_repair`, `transaction/`, `wal`, `write_diagnostics`
    - `rrflow/cld` (rrflow-cld): RRFlow immutable columnar history, physical codecs and bounded interchange.
      - uses: `rrflow-arrow`, `rrflow-core`
      - subjects: `columnar`, `error`, `formats/`, `history/`, `interchange`, `limits`, `sink`
    - `rrflow/mx` (rrflow-mx): rrflowMX: the volatile, in-memory versioned store. Nothing here survives the process.
      - uses: nothing
      - subjects: `error`, `store/`
    - `rrflow/tx` (rrflow-tx): rrflowTX: the transaction contract every store implements, and the transaction over rrflowMX.
      - uses: `rrflow-lsm`, `rrflow-mx`
      - subjects: `error`, `mx/`, `transaction`, `write_set/`
    - `rrflow/kv` (rrflow-kv): rrflowKV: the versioned, embedded, ACID key-value store over rrflowLSM and rrflowMX.
      - uses: `rrflow-core`, `rrflow-lsm`, `rrflow-mx`, `rrflow-tx`
      - subjects: `access/`, `address/`, `bin/`, `control`, `engine`, `error`, `fjall_baseline`, `footprint`, `gc`, `hot/`, `invocation`, `key_codec/`, `keyspaces/`, `lexical`, `object/`, `outcome`, `projection`, `repository/`, `restore`, `s3/`, `snapshot`, `value_order`, `value_pattern`, `writer`
    - `rrflow/vector` (rrflow-vector): Exact vector oracle, immutable projections, HNSW, and search planner for RRD.
      - uses: `rrflow-core`, `rrflow-kv`
      - subjects: `accelerator`, `catalog/`, `collection/`, `compact/`, `contract`, `cost`, `exact`, `filter`, `hnsw/`, `plan`, `qjl`, `quantization`, `quantization_catalog`, `quantized_segment/`, `runtime/`, `segment`, `source`, `turbo_segment/`, `turboquant/`
    - `rrflow/ql` (rrflow-ql): rrflowQL syntax, catalog binding, deterministic planning, and execution.
      - uses: `rrflow-arrow`, `rrflow-core`, `rrflow-kv`, `rrflow-tx`
      - subjects: `bm25`, `catalog`, `error`, `execute/`, `fusion/`, `graphql/`, `index/`, `live`, `mutation/`, `physical/`, `pipeline/`, `plan/`, `rank`, `schema/`, `syntax/`
    - `rrflow/ds` (rrflow-ds): Canonical Multi-AZ contracts and deterministic failure simulation for RRD.
      - uses: `rrflow-core`, `rrflow-kv`, `rrflow-lsm`
      - subjects: `artifact_trace`, `artifact_transfer/`, `authority/`, `bin/`, `contract/`, `node_runtime/`, `openraft_adapter/`, `sim`, `telemetry`, `transport/`
    - `rrflow/db` (rrflow-db): rrflowDB: the coordinator over the stores. One commit makes a record and the immutable objects it names visible together.
      - uses: `rrflow-core`, `rrflow-kv`, `rrflow-tx`
      - subjects: `archive/`, `backup/`, `coordinator`, `fold`
    - `rrflow/ds-operator` (rrflow-ds-operator): Kubernetes CRD and reconciliation controller for secured RRD instances.
      - uses: `rrd-contract`, `rrflow-core`
      - subjects: `bin/`, `controller`, `resources`, `spec`, `validation`
    - `rrflow/inference` (rrflow-inference): Provider-neutral model admission and provenance-bound embedding jobs for RRFlow.
      - uses: `rrd-contract`, `rrflow-core`
      - subjects: `batch`, `coordinator`, `endpoint_chat/`, `execution_control`, `fastembed_local`, `feature_hash`, `lfg_observation`, `lfg_transport`, `model`, `registry`, `router`, `validation`
    - `rrflow/attunement` (rrflow-attunement): Pure deterministic source inventory proposals for RRFlow.
      - uses: `rrflow-core`
      - subjects: `facts`, `git/`, `inventory`, `parse`, `worker`
    - `rrflow/engram` (rrflow-engram): Persistent RRD engram authority and reconciliation contracts.
      - uses: `rrd-contract`, `rrflow-core`, `rrflow-kv`
      - subjects: `authority`, `backup_job/`, `backup_reconcile`, `commands/`, `document`, `local_authorization`, `local_process/`, `model`, `reconcile`, `recovery/`, `repository`, `requests`, `validation`
    - `rrflow/security` (rrflow-security): Persistent RRD principals, deny-by-default policy, and authenticated audit.
      - uses: `rrd-contract`, `rrflow-core`, `rrflow-kv`
      - subjects: `audit`, `authorization`, `boundary/`, `change`, `codec`, `model`, `password`, `permission`, `repository`, `validation`
    - `rrflow/observability` (rrflow-observability): Stateless bounded observation transport beneath the RRFlow engine.
      - uses: `rrd-contract`, `rrflow-core`
      - subjects: `export`, `references`
    - `rrflow/cx` (rrflow-cx): Project-scoped external operator-knowledge contracts and adapter port for RRD.
      - uses: `rrflow-core`, `rrflow-vector`
      - subjects: `model`, `pgvector_plan`, `pgvector_postgres/`, `search`, `sync`, `tests`
    - `rrflow/cli` (rrflow-cli): RRFlow installed reasoning and recall engine command-line product surface.
      - uses: `rrd-client`, `rrd-contract`, `rrd-engine`, `rrd-server`
      - subjects: `bin/`, `build_identity`, `build_metadata`, `command/`, `installed/`
    - `rrflow/mcp` (rrflow-mcp): stdio MCP adapter for the RRFlow reasoning runtime
      - uses: `rrd-client`, `rrd-contract`, `rrd-engine`
      - subjects: `authority/`, `config`, `error`
    - `rrflow/edge` (rrflow-edge): Thin no-network deployment face for the RRD edge profile.
      - uses: `rrd-engine`
  - `rrd/`
    - `rrd/contract` (rrd-contract): Versioned public wire contracts for the RRFlow durable runtime.
      - uses: nothing
      - subjects: `access/`, `attunement/`, `audit`, `backup`, `bin/`, `capability_surface`, `catalogue/`, `changefeed`, `cold_history`, `commit`, `conformance`, `data`, `deployment/`, `diagnostic/`, `endpoint_binding`, `endpoint_configuration`, `endpoint_generation`, `endpoint_policy`, `endpoint_proposal`, `endpoint_selection`, `endpoint_worker`, `engram_authority`, `envelope`, `error`, `feature`, `flight`, `function/`, `generated/`, `health`, `host_event`, `identity`, `inference`, `knowledge`, `knowledge_tree/`, `memory`, `memory_context`, `memory_engram`, `metric`, `model_manifest`, `observation_delivery`, `observation_source`, `openapi`, `operation_reference`, `platform`, `points`, `protocol`, `query`, `query_export`, `read`, `reasoning_budget`, `reasoning_tree`, `restore_publication`, `retrieval`, `router/`, `scoped_configuration/`, `sdk_conformance`, `session`, `storage_cursor`, `task`, `task_assessment`, `transaction`, `validation`, `vector`, `vector_search`, `websocket/`
    - `rrd/engine` (rrd-engine): RRFlow composition root and authoritative embedded RRD engine API.
      - uses: `rrd-contract`, `rrflow-attunement`, `rrflow-cld`, `rrflow-core`, `rrflow-db`, `rrflow-ds`, `rrflow-kv`, `rrflow-engram`, `rrflow-inference`, `rrflow-cx`, `rrflow-observability`, `rrflow-ql`, `rrflow-security`, `rrflow-tx`, `rrflow-vector`
      - subjects: `capabilities`, `edge`, `engine/`, `operator`, `project_router/`, `runtime/`
    - `rrd/server` (rrd-server): RRD loopback server lifecycle and persistent session/transaction coordinator.
      - uses: `rrd-contract`, `rrd-engine`
      - subjects: `cli/`, `http/`, `process`, `stop`
    - `rrd/client` (rrd-client): Supported asynchronous Rust client for the RRD v1 service contract.
      - uses: `rrd-contract`
      - subjects: `attunement`, `catalogue_call`, `client`, `endpoint`, `error`, `operation/`, `retry`, `session`, `subscription`, `transport`, `worker`
  - `lab/`
    - `lab/core` (rrflow-lab-core): shared vocabulary and report format for everything that measures RRFlow: the lab and release qualification
      - uses: nothing
      - subjects: `report`
    - `lab/systems` (rrflow-lab-systems): RRFlow Lab's systems under test: their descriptions, adapters and registry
      - uses: `rrd-client`, `rrd-contract`, `rrflow-lab-core`
      - subjects: `adapter`, `adapters/`, `binding`, `connector/`, `registry`, `sources`
    - `lab/datasets` (rrflow-lab-datasets): RRFlow Lab's datasets: deterministic and imported vector corpora with exact answers, and repository text
      - uses: `rrflow-lab-core`
      - subjects: `corpus`, `knowledge`
    - `lab/benchmarks` (rrflow-lab-benchmarks): RRFlow Lab's benchmarks: test definitions, the runner, the catalog, imported and published results
      - uses: `rrflow-lab-core`, `rrflow-lab-datasets`, `rrflow-lab-systems`
      - subjects: `catalog`, `driver/`, `import`, `manifest`, `references`
    - `lab/evals` (rrflow-lab-evals): RRFlow Lab's reasoning evaluations: tasks with known answers, studies and agent providers
      - uses: `rrflow-lab-core`, `rrflow-lab-systems`
      - subjects: `provider`, `study/`, `tasks/`
    - `lab/definitions` (rrflow-lab-definitions): RRFlow Lab's definition packs: signed, versioned bundles of tests, systems and references
      - uses: `rrflow-lab-benchmarks`, `rrflow-lab-core`, `rrflow-lab-systems`
      - subjects: `content`, `home`, `pack`
    - `lab/experiments` (rrflow-lab-experiments): RRFlow Lab's experiments: controlled, paired agent trials with and without RRFlow
      - uses: nothing
      - subjects: `screening`, `trials/`
    - `lab/runner` (rrflow-lab-runner): RRFlow Lab's tool: settings, run plans and the command that runs every lab domain
      - uses: `rrflow-lab-benchmarks`, `rrflow-lab-core`, `rrflow-lab-datasets`, `rrflow-lab-definitions`, `rrflow-lab-evals`, `rrflow-lab-systems`
      - subjects: `cli/`, `settings`
    - `lab/qualification-storage` (rrflow-lab-qualification-storage): RRFlow's storage release gate: acceptance manifests, results, campaigns and receipts
      - uses: `rrd-contract`, `rrflow-lab-core`
      - subjects: `acceptance`, `acceptance_latency`, `acceptance_launch`, `acceptance_tests`, `capacity`, `cli`, `drain`, `fleet`, `fleet_latency`, `fleet_tests`, `latency`, `ledger`, `model`, `policy`, `progress/`, `reader_interference`, `sustained/`, `sustained_backup`, `sustained_backup_tests`, `validation`
    - `lab/compatibility` (rrflow-lab-compatibility): RRFlow Lab's compatibility profiles: the cases a profile requires, a locked reference's answers to them, and the report of how a server answers
      - uses: nothing
      - subjects: `command`, `error`, `observation`, `profile/`, `report/`, `session/`, `target`
    - `lab/console` (rrflow-lab-console): RRFlow's internal build: coverage and live measurement panels over a running RRD, saved runs and measured baselines
      - uses: `rrd-client`, `rrd-contract`, `rrflow-lab-core`, `rrflow-lab-systems`
      - subjects: `baseline/`, `command`, `config`, `coverage/`, `defaults/`, `engine`, `error`, `host/`, `latency/`, `measure/`, `panel/`, `repository/`, `run/`, `server`

## Dependencies

An arrow points from a crate to a crate it uses. Lab crates are left out.

```mermaid
flowchart BT
  rrflow_core[rrflow-core]
  rrflow_arrow[rrflow-arrow]
  rrflow_arrow --> rrflow_core
  rrflow_lsm[rrflow-lsm]
  rrflow_lsm --> rrflow_core
  rrflow_cld[rrflow-cld]
  rrflow_cld --> rrflow_arrow
  rrflow_cld --> rrflow_core
  rrflow_mx[rrflow-mx]
  rrflow_tx[rrflow-tx]
  rrflow_tx --> rrflow_lsm
  rrflow_tx --> rrflow_mx
  rrflow_kv[rrflow-kv]
  rrflow_kv --> rrflow_core
  rrflow_kv --> rrflow_lsm
  rrflow_kv --> rrflow_mx
  rrflow_kv --> rrflow_tx
  rrflow_vector[rrflow-vector]
  rrflow_vector --> rrflow_core
  rrflow_vector --> rrflow_kv
  rrflow_ql[rrflow-ql]
  rrflow_ql --> rrflow_arrow
  rrflow_ql --> rrflow_core
  rrflow_ql --> rrflow_kv
  rrflow_ql --> rrflow_tx
  rrflow_ds[rrflow-ds]
  rrflow_ds --> rrflow_core
  rrflow_ds --> rrflow_kv
  rrflow_ds --> rrflow_lsm
  rrflow_db[rrflow-db]
  rrflow_db --> rrflow_core
  rrflow_db --> rrflow_kv
  rrflow_db --> rrflow_tx
  rrd_contract[rrd-contract]
  rrflow_ds_operator[rrflow-ds-operator]
  rrflow_ds_operator --> rrd_contract
  rrflow_ds_operator --> rrflow_core
  rrflow_inference[rrflow-inference]
  rrflow_inference --> rrd_contract
  rrflow_inference --> rrflow_core
  rrflow_attunement[rrflow-attunement]
  rrflow_attunement --> rrflow_core
  rrflow_engram[rrflow-engram]
  rrflow_engram --> rrd_contract
  rrflow_engram --> rrflow_core
  rrflow_engram --> rrflow_kv
  rrflow_security[rrflow-security]
  rrflow_security --> rrd_contract
  rrflow_security --> rrflow_core
  rrflow_security --> rrflow_kv
  rrflow_observability[rrflow-observability]
  rrflow_observability --> rrd_contract
  rrflow_observability --> rrflow_core
  rrflow_cx[rrflow-cx]
  rrflow_cx --> rrflow_core
  rrflow_cx --> rrflow_vector
  rrd_engine[rrd-engine]
  rrd_engine --> rrd_contract
  rrd_engine --> rrflow_attunement
  rrd_engine --> rrflow_cld
  rrd_engine --> rrflow_core
  rrd_engine --> rrflow_db
  rrd_engine --> rrflow_ds
  rrd_engine --> rrflow_kv
  rrd_engine --> rrflow_engram
  rrd_engine --> rrflow_inference
  rrd_engine --> rrflow_cx
  rrd_engine --> rrflow_observability
  rrd_engine --> rrflow_ql
  rrd_engine --> rrflow_security
  rrd_engine --> rrflow_tx
  rrd_engine --> rrflow_vector
  rrd_server[rrd-server]
  rrd_server --> rrd_contract
  rrd_server --> rrd_engine
  rrd_client[rrd-client]
  rrd_client --> rrd_contract
  rrflow_cli[rrflow-cli]
  rrflow_cli --> rrd_client
  rrflow_cli --> rrd_contract
  rrflow_cli --> rrd_engine
  rrflow_cli --> rrd_server
  rrflow_mcp[rrflow-mcp]
  rrflow_mcp --> rrd_client
  rrflow_mcp --> rrd_contract
  rrflow_mcp --> rrd_engine
  rrflow_edge[rrflow-edge]
  rrflow_edge --> rrd_engine
```
