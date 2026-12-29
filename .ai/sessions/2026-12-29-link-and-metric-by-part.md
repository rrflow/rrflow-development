# 2026-12-29: the linking step and the measurement code are split by part

## Asked

- Files and folders are grouped by taxonomy and follow the framework before more is built on them.

In [the owner direction record](../../docs/roadmap/engine-identity-owner-direction-20261130.md), last section of 2026-12-29. This is package E-0 of [the plan](../plans/engine-console-and-generated-interface.md).

## Change brief

| | |
|---|---|
| Outcome | structure only; no behaviour, contract, constant or test name changes. No roadmap status changes |
| Before | `attunement/link.rs` held the join, the records, the step and its tunables in 624 lines, and borrowed batch publishing from `parse/publish.rs`; `metric.rs` held the registry and the platform probes |
| After | see the table |
| Failure oracle | any attunement or metric test changing result; a test name changing |
| Trace and debug | none added |
| Stop conditions | a check failing for a reason outside this scope |

## What changed (under `rrd/engine/src/engine/`)

| Where | What |
|---|---|
| `attunement/link.rs` | the entry: documentation, the relation kind, `execute` |
| `attunement/link/{join,records,step,config,tests}.rs` | which file uses which; the relation records and ids; prepare and commit under the writer; the three tunables; the six tests that were inline |
| `attunement/batch.rs` | the whole of `parse/publish.rs`, moved: it served both steps and held nothing for Parse alone |
| `metric.rs`, `metric/process.rs` | the registry stays; the Windows and Linux process probes move |

The tunables are in `link/config.rs` because the framework puts a subject's tunables in that subject's `config`, and the engine crate has no crate-level one.

## Checks (debug build, two build jobs)

| Command | Result |
|---|---|
| `cargo test -p rrd-engine --lib` | 597 passed, 0 failed, 12 ignored |
| `cargo clippy -p rrd-engine --lib --tests -- -D warnings` | clean |
| `cargo fmt -p rrd-engine --check` | clean |
| `check_code_shape.py`, `check_architecture.py`, `check_selected_tests.py` | OK; no selector changed |

## Not done

- The Linux branch of `metric/process.rs` was not compiled on this machine; the gate compiles it.
- [POAM-091](../../docs/poam/rrflow-1.0-alpha/poam-091.md) names `parse/publish.rs` in a reading dated 2026-11-20 and is left as the record of that day.
- Not read by the agent that made the split: attunement files other than those it changed.
