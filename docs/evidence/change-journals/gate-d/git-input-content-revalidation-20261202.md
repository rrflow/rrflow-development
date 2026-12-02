# Git-input revalidation compares content, so a same-length rewrite is seen

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/gate-d/git-input-content-revalidation-20261202`

**Owner:** [POAM-094](../../../poam/rrflow-1.0-alpha/poam-094.md); D-02 attunement inventory in [Gate D](../../../roadmap/rrflow-1.0/gate-d.md); direction in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entries of 2026-12-02

**Starting revision:** `main` at `18892e5e6`.

## Why

- On 2026-12-02 the owner sent back, as an item of work: "POAM-094 engine defect: the file drift check misses a same-length rewrite within one timestamp tick. Only its test was made reliable; the code still has the defect."
- On 2026-11-25 only the test was changed, to vary the length on each rewrite. The comparison was left as it was.

## Files read

- `rrd/engine/src/engine/installation/inventory/git_inputs.rs` (whole file).
- `rrflow/lsm/src/filesystem/source.rs` (whole file). Its module comment already says observation equality is "never sufficient proof of unchanged bytes".
- From `scan.rs` and `selected.rs`, the callers of `revalidate` and `revalidate_selected`: once each, at the end of a walk.
- `inventory/tests.rs`, lines 440–467.
- [POAM-094](../../../poam/rrflow-1.0-alpha/poam-094.md) and [POAM-092](../../../poam/rrflow-1.0-alpha/poam-092.md), the latter for the closure form.

## Change brief

- **Current behavior.**
  - `revalidate` and `revalidate_selected` compare `SourceObservation` values only: identity, length, modified and changed times, mode, owner, links.
  - A Git input (`.git/config`, `.git/index`, `.git/info/exclude`, a `.gitignore`) rewritten to the same length inside one timestamp step is accepted as unchanged. The published inventory can then be bound to ignore rules no longer on disk.
- **Target behavior.**
  - Each Git input keeps the digest of the bytes it was read with.
  - Revalidation compares the observation, then reads the file again under the same bounded, observed read and compares digests. A mismatch is drift.
- **Files:**
  - `git_inputs.rs`: the `Observed` struct, `unchanged`, `read_observed`, and one test;
  - [POAM-094](../../../poam/rrflow-1.0-alpha/poam-094.md) and the [POA&M ledger](../../../poam/rrflow-1.0-alpha.md).
- **Failure oracle.** `revalidation_refuses_a_rewrite_whose_observation_is_unchanged`. On the previous code it fails at `git_inputs.rs:463`: `revalidate` returned `Ok`.
- **Stop conditions:** an existing inventory test changes its result, or the extra read exceeds the input bound.

## Change

- **`read_observed`** is the bounded read that `read_optional_with_after_open` already performed:
  - open;
  - check the handle's observation;
  - read in 64 KiB chunks with a budget check between them;
  - check the observation again.

  It returns `None` on drift, and the caller maps that to its mode's error, as before.
- **`unchanged`** walks the observations. For each file with a recorded digest, it reads the file through `read_observed` and compares SHA-256.
- **Cost.** One extra read of the Git inputs per walk, within `git_input_bytes` (16 MiB in the default profile). No new tunable.
- **The test** rewrites `.gitignore` from `alpha.txt` to `alpha.bak` and replaces the recorded observation with the one after the rewrite, which is the equal observation POAM-094 describes. It checks:
  - the ordinary walk refuses with `ProjectBindingMismatch`;
  - the selected walk refuses with `AttunementSourceChanged`;
  - the same bytes under a refreshed observation are accepted.
  - Timestamps are not rewound on disk because the changed time cannot be set on Unix.
- **Already covered elsewhere.** `git_inputs_detect_appearance_change_and_bound_bytes` (`tests.rs:445`) also rewrites `.gitignore` to the same length (`*.log` to `*.bak`). It passed only because the timestamps moved. It now holds without that.

## Verification (Windows, local)

- `cargo test -p rrd-engine --lib --locked -- git_inputs::` on the previous code: 2 passed, and the new test failed at `git_inputs.rs:463`.
- `cargo test -p rrd-engine --lib --locked -- installation::inventory` with the change: 21 passed.
- `cargo test -p rrd-engine --lib --locked`: 533 passed, 0 failed, 12 ignored (the existing ignored set).
- `cargo clippy -p rrd-engine --all-targets --locked -- -D warnings`: no warnings.

## Not covered

- **Project files.** The inventory's project files keep the observation-only end check in `revalidate_observations`. Their bytes are digested when read, and `scan.rs` states the walk is not an atomic snapshot.
- **Other `SourceObservation` users** (`engram_layout.rs`, the attunement source observation) were not examined. They compare directory and layout metadata, not admitted content.

**Research decision:** none. **Trace decision:** none.

**Roadmap/POA&M change:** [POAM-094](../../../poam/rrflow-1.0-alpha/poam-094.md) is Closed on this evidence.
