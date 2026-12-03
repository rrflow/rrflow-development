# A format of rrflowCLD's own, behind the existing adapter

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-f/rrflowcld-native-format-20261203`

**Owner:** [POAM-090](../../../poam/rrflow-1.0-alpha/poam-090.md); Gate F, F-06; the [rrflowCLD page](../../../reference/components/rrflowcld.md)

**Starting revision:** `main` at `192264964`.

## Change brief

- **Owner direction, 2026-12-03:** "paraquet/vortex work are going to be tested for our rrflowCLD", and "i need my documentation fixed and then we need to rewrite code".
- **Current behavior:** rrflowCLD's only formats were Parquet and Vortex, so nothing of RRFlow's existed to test them against.
- **Target:** a third implementation of `ColdStorageBackend`, RRFlow's own, always compiled, that the engine can be set to. No default changes.
- **Failure oracle:** `tests/stamped_history.rs`, run on the new format with no test changed.
- **Stop conditions:** the stamped-history tests needing a change to pass, or a dependency the framework does not allow. Neither occurred.
- **Research decision:** none; the page shape (ten text columns, four numeric) decides the encodings.
- **Trace decision:** none added; the engine's existing `rrflow::cld` trace names the format.

## What was read

`rrflow/cld/src/history.rs`, `history/rows.rs`, `history/vortex.rs`, `limits.rs`, `error.rs` and `lib.rs` in full; `tests/stamped_history.rs` in full; the contract's cold-history policy; the engine's writer selection in `cold_history/files.rs`; the installed restart test's cold-history part; the architecture test's codec rule.

Not read: `history/parquet.rs`, the engine's publication module, and the comparison example beyond its head.

## Changed paths and behavior

- `rrflow/cld/src/history/native.rs` (new): the format, its encoder and its decoder. `native/tests.rs` (new): six tests.
- `rrflow/cld/src/history.rs`: `HistoryFormat::Rrflow`, `HistoryWriter::Rrflow`, `RrflowHistory` exported.
- `rrflow/cld/src/history/rows.rs`: the prepared page's input size is no longer behind the Vortex feature.
- `rrflow/cld/Cargo.toml`, `Cargo.lock`: `lz4_flex`, the version rrflowLSM locks.
- `rrd/contract/src/deployment/cold_history.rs`: `ColdHistoryEncoding::Rrflow`. `rrd/contract/src/cold_history.rs`: a receipt may name the format `rrflow`.
- `rrd/engine/src/engine/cold_history/files.rs`: the setting opens the new writer.
- Tests: `rrflow/cld/tests/stamped_history.rs` gains `stamped_rrflow_generation`; the installed restart test also runs in the new format; the engine's changed-policy test switches to the new format when Vortex is not built.
- The rrflowCLD page, the one-engine page, the components index and POAM-090.

## Surfaced failure

The installed restart test failed on the first run with "cold history generation does not match request". The contract checks a receipt's format name against a list, and the list held only `parquet` and `vortex`. The name was added. The format is text in the contract and an enum in the crate; that it is not one type is a defect this package does not fix.

The candidate then failed its gate (merge alarm 550): `check_generated_surfaces.py` found the TypeScript schema stale. The contract's new variant changes the OpenAPI document, and that check had not been run locally. The TypeScript schema was regenerated with `pnpm generate`, and the new digest was carried into the other four SDKs' generated files, the contract's digest constant and the six references that cite it. No check was changed.

The next run failed one test further on: the Lab's storage qualification keeps golden copies of schemas that embed the engram configuration, in `eval/schemas/storage-manifest-v1.json`, `storage-campaign-v1.json` and `storage-segment-v1.json`. They were regenerated with the test's own switch, `RRFLOW_UPDATE_STORAGE_GOLDENS`. A search then found no other stored file that embeds the cold-history schema.

## Evidence

| Command | Result |
|---|---|
| `cargo test -p rrflow-cld` | passed: 12 unit, and the stamped-history, columnar and export tests |
| `cargo test -p rrflow-cld --no-default-features` | passed, with the new format alone |
| `cargo test -p rrd-engine --lib cold_history` | 14 passed |
| `cargo test -p rrflow-cli --test installed_lifecycle configured_cold_history` | passed after the fix above |
| `cargo test -p rrd-contract` | passed |
| `cargo test -p rrd-engine --test workspace_architecture` | 36 passed |
| `cargo clippy -p rrflow-cld -p rrd-contract -p rrd-engine -p rrflow-cli --all-targets -- -D warnings` | clean |
| `python scripts/ci/check_architecture.py` | OK |
| `python scripts/ci/check_generated_surfaces.py` | OK after regeneration: 88 operations, OpenAPI `f52a121e…` |
| `cargo test --locked -p rrd-client --test generated_catalogue` | 5 passed |
| `cargo test --locked -p rrflow-lab-qualification-storage` | passed after the goldens were regenerated |

## Not proven

- The Vortex build was not compiled or run locally.
- Nothing was measured: no size, no encode or decode time, against either reference module. The format is not in the comparison program.
- No frozen whole-file fixture exists; the page encodings are frozen byte for byte and the frame is tested, but a file's bytes depend on a store's read stamp.
- No reader opens one group or one column.
- The decoder reads a whole row group at once, whatever the read's batch-row limit; it is bounded by the decoded-byte and memory limits.

## Roadmap and POA&M

No status change. POAM-090 stays open and records the progress.
