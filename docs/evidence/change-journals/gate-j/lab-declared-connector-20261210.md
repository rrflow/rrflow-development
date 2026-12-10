# Lab: every outside system joins by its definition file

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-j/lab-declared-connector-20261210`

**Owner:** [Gate J](../../../roadmap/rrflow-1.0/gate-j.md#workload-and-evidence-structure), J-04; the [owner direction of 2026-12-10](../../../roadmap/engine-identity-owner-direction-20261130.md)

**Starting revision:** `main` at `de1c02714`; `main` at `63cb19d38` merged in before the last commit.

## Change brief

- **Outcome and roadmap item:** OBJ-13 comparison evidence; Gate J, J-04. Owner, 2026-12-10: "We should not need to code more source code to tests a brand new reasoning engione comes out tomorrow".
- **Current behavior:** `lab/systems` had a source adapter each for Qdrant, SurrealDB and Milvus, a `SystemKind` naming them, and a `custom` kind with its own adapter and protocol types. A new system meant a new adapter and a registry entry, or a shim.
- **Target behavior:** one adapter runs any system from the `connector` in its definition file. A new system is a new file, read when a comparison starts.
- **Scope:** `lab/systems/src/connector.rs`, `connector/template.rs`, `adapters/declared.rs` (new); `binding.rs`, `registry.rs`, `adapter.rs`, `adapters/mod.rs`, `lib.rs`; `lab/benchmarks/src/driver/report.rs`; `lab/runner/src/cli.rs`, `cli/studies.rs`; the tests of the three crates; seven files in `eval/lab/systems/`, four manifests in `eval/lab/`, two schemas; `eval/lab/README.md`; `ARCHITECTURE.md`.
- **Failure oracle:** the scripted-server tests that replay replies captured from Qdrant 1.20.0, SurrealDB 3.3.5 and Milvus 3.0.5 pass with the connector read from each definition file, and a real run against a live system completes.
- **Research decision:** none; the wire formats are those the deleted adapters already spoke.
- **Trace and debugging decision:** none added. An error names the request and quotes the reply, bounded to 300 characters.
- **Stop conditions:** a definition could not express something an adapter did, without a rule special to one product. Not met: each addition to the format is general (see below).

## Implementation traceability

| Deleted source | Behavior | Where it is now | Evidence |
|---|---|---|---|
| `adapters/qdrant.rs` | REST calls, HNSW settings, filter, eight quiet observations before ready, index evidence | `eval/lab/systems/qdrant.json` | `qdrant_speaks_its_real_wire_format`, `qdrant_http_errors_surface_with_their_text`, `index_evidence_quotes_what_each_system_reports`; the real run below |
| `adapters/milvus.rs` | failure on HTTP 200 with a nonzero code; flush, wait, release, load, wait; a failed build stops the wait | `eval/lab/systems/milvus.json` (`success`, `ready` steps with `fail`) | the four `milvus_*` tests |
| `adapters/surrealdb.rs` | statements as text, HTTP Basic, per-statement failure, inserts split under 960 KiB, ids after `:`, no readiness wait for an exact scan | `eval/lab/systems/surrealdb.json`, `surrealdb-4.json` (`text`, `{{basic}}`, `success.each`, `parts`, `max_points_bytes`, `id_after`) | the four `surrealdb_*` tests |
| `adapters/custom.rs` and its protocol types | six routes, protocol version check, replies with unknown fields refused, optional evidence | `eval/lab/systems/custom-reference.json`, `lance-*.json` (`expect`, `reply_fields`, `accept`) | the three `custom_*` tests, `a_custom_system_may_report_evidence_and_may_decline` |
| `eval/schemas/lab-custom-protocol-v1.json` | the shim protocol's schema | the connector in `custom-reference.json` is the description | deleted; `eval/lab/README.md` points at the definition |

## What changed in behavior

- An error's wording changed with the adapter: a failed statement is "the system reported failure" with the reply; another protocol version names `/protocol_version` and what was found; a reply with an unknown field "violates its definition". Five test assertions changed wording to match, and each still checks the same refusal and now also the reply's own text.
- A search or an evidence request before `prepare` is refused ("collection is not prepared") for every system. The shim adapter allowed it; three tests now prepare first.
- A vector written into query text is written from its JSON value in the shortest form that reads back as the same 32-bit float. `[1.0,-0.25]` is unchanged.
- What index a system can build is its definition's `indexes`, not a rule in `binding.rs`.

## Evidence

| Command | Result |
|---|---|
| `cargo test --locked -p rrflow-lab-systems -p rrflow-lab-runner -p rrflow-lab-benchmarks` | passed: systems 14 unit, 16 adapter, 5 native; runner 44, 32, 23, 18; benchmarks 9, 5 |
| `cargo clippy --locked --all-targets -p rrflow-lab-systems -p rrflow-lab-runner -p rrflow-lab-benchmarks -- -D warnings` | clean |
| `cargo fmt --check` on the three crates | clean |
| `rrflow-lab schemas --out eval/schemas` | two schemas regenerated; `generated_schemas_match_the_checked_in_projections` passes |
| `rrflow-lab validate --manifest eval/lab/vector-small.json` | valid |
| Real run: Qdrant 1.20.0 from its pinned image on `127.0.0.1:16333`, then `rrflow-lab run --manifest eval/lab/vector-small.json --system qdrant --out <dir>` | completed, 20 cases, 20,000 points loaded at about 7,400 a second, every case 1,000 of 1,000 searches, no errors, mean recall 1.0. Qdrant's own evidence: "0 of 20000 points indexed across 8 segments", so at this size it scanned and the recall says nothing about its index |
| `git grep -i -E "qdrant|surreal|milvus" -- lab` | no source file; nine test and fixture files |

## Not proven

- SurrealDB and Milvus were not run live; their definitions are proven only against replayed replies.
- Lance's shim was not run.
- Nothing here compares RRFlow with any system.
- RRFlow keeps its own adapter and is not measured through a definition.
- The format covers vector search only.

## Roadmap and POA&M

No status change.
