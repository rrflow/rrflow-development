# The parse worker's memory limit becomes a cgroup v2 limit, and the supervisor tests run at 1 GiB

**Status:** active change evidence; both paths verified (fallback locally, the delegated cgroup in the full matrix's qualification step)

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/parse-worker-cgroup-memory-20261205`

**Owner:** [Gate D, D-04](../../../roadmap/rrflow-1.0/gate-d.md), the isolated parser; [CI and runner operations](../../../operations/ci.md) for the qualification step; the owner's answer of 2026-12-05 in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md). Follows the [512 MiB journal](supervisor-test-limit-512-20261124.md) and the [measurement of 2026-12-02](supervisor-address-limit-measured-20261202.md).

**Starting revision:** `main` at `bea3c2ca4`.

## Why

- The owner was asked "1 GiB test cap, real memory cap (cgroup), or both" and answered "Both" (2026-12-05, relayed from another of the owner's chats).
- The parse worker re-executes `/proc/self/exe`, the whole engine image, under `RLIMIT_AS = max_memory_bytes`. `RLIMIT_AS` counts every mapping, including the read-only executable. The `--all-features` test binary is 528,640,048 bytes and needs 297 MiB of address space before it runs a line of the parser (measured again below). So the limit bounded the engine's size more than the parser's memory, and an engine that grows breaks parsing with no change to the parser.
- Issue [#505](https://github.com/rrflow/rrflow-development/issues/505) was closed on 2026-11-25 after #508 raised the tests to 512 MiB, and the scheduled nightly was turned off on 2026-12-02. No run on `main` fails on this today. This change removes the cause rather than repairing a red run.

## Change brief

- **Outcome and roadmap item:** D-04, "apply an OS-enforced memory limit before worker code runs" ([execution plan](../../../roadmap/rrflow-1.0/project-indexing-execution-plan.md)). No status changes.
- **Current behavior:** `ManagedChild::launch` in `rrd/engine/src/engine/attunement/linux_supervisor.rs` sets `RLIMIT_AS` to the limit in `pre_exec`. The fixture children in `linux_supervisor/tests.rs` run under 512 MiB.
- **Target behavior:** when the engine has a delegated cgroup v2 with the memory controller, each worker runs in its own cgroup with `memory.max` set to the limit and `memory.swap.max` to 0, joins it between fork and exec, and the cgroup is removed when the worker is reaped. Otherwise the worker runs under `RLIMIT_DATA` set to the limit, and the reason is logged once. The policy field `max_memory_bytes` and its meaning are unchanged. Fixture children run under 1 GiB.
- **Scope:** `linux_supervisor.rs`; new `linux_supervisor/cgroup.rs`; `linux_supervisor/tests.rs`; new `scripts/ci/run_parser_cgroup.py`; one selector in `scripts/ci/selected_tests.py`; one step in `.github/workflows/ci-reusable.yml`; this journal, its index line and the owner-direction record.
- **Failure oracle:** `native_linux_supervisor_enforces_memory_limit` fails when the worker it starts can use twice its limit, under either containment; `delegated_cgroup_limits_parse_worker_memory` fails when, inside a delegated scope, the cgroup is not used, the worker is not killed by the out-of-memory killer, the engine did not move into its leaf, or the worker's cgroup outlives it.
- **Stop conditions:** a change to the policy contract; a test skipped to pass; a fallback that is silent.
- **Research decision:** cgroup v2 kernel documentation (no internal processes; writing `0` to `cgroup.procs` moves the writer; delegation) and systemd's delegation notes (a unit with `Delegate=yes` moves its own process into a leaf). **Trace decision:** one `tracing` line when the hierarchy is adopted or refused, target `rrflow::attunement`.

Files read in full: `linux_supervisor.rs`, `linux_supervisor/tests.rs`, `attunement/parse/worker.rs`, the two earlier journals, `scripts/ci/run_filesystem_containment.py`, `scripts/ci/selected_tests.py` (selectors). Read in part: `attunement/parse/step.rs` (where the limit is passed), `rrd/contract/src/attunement/{derivation,source_parse}.rs`, `.github/workflows/ci-full.yml` and `ci-reusable.yml` (the installed lifecycle job), `scripts/ci/check_code_shape.py`, sections 1 and 3 of the [framework](../../../architecture/code-structure-and-conventions.md).

## How the cgroup path works

`cgroup::hierarchy()` adopts the engine's own cgroup once per process:

1. It reads the `0::` line of `/proc/self/cgroup` and the first `cgroup2` mount in `/proc/self/mountinfo`.
2. It requires `memory` in that cgroup's `cgroup.controllers`.
3. If `memory` is already in `cgroup.subtree_control`, it uses the cgroup as is.
4. Otherwise, only if the engine is the sole process in the cgroup, it creates the leaf `rrd`, moves itself there and writes `+memory` to `cgroup.subtree_control`. cgroup v2 refuses to give children a controller while the parent holds processes; this is the arrangement systemd documents for `Delegate=yes`. If the last write fails, the engine moves back and removes the leaf.

Each worker then gets `rrflow-parse-<engine pid>-<n>` beside the leaf. `cgroup.procs` is opened before fork; in `pre_exec` the child writes `0` to it, which moves the writing process, so the exec'd image and everything it touches is charged to the worker's cgroup. A worker over `memory.max` is killed by the kernel (exit 137), which the Parse step already reports as `worker_exited`. The cgroup is removed after the child is reaped, by `Drop` or by the reaper thread, with empty child cgroups removed first and retries for two seconds.

A cgroup that was adopted but then refuses a worker's cgroup makes the launch fail. It does not fall back per worker.

## The fallback: `RLIMIT_DATA`

Chosen, not asked. `RLIMIT_DATA` counts writable private memory: heap, thread stacks and the image's writable data. It does not count the read-only executable, so the engine's size stops deciding whether a worker starts, while a parse that allocates past the limit still has its allocation refused. It is still virtual and per process, not resident memory. Measured on this branch, in a container whose cgroup v2 hierarchy has no memory controller:

| Binary | Size | Smallest limit that starts the child, `RLIMIT_AS` | Same, `RLIMIT_DATA` |
|---|---|---|---|
| `rrd-engine` lib tests, default features | 375,578,184 bytes | 192 MiB | 8 MiB |
| `rrd-engine` lib tests, `--all-features` | 528,640,048 bytes | 297 MiB | 10 MiB |

Measured with the binary search of the [2026-12-02 journal](supervisor-address-limit-measured-20261202.md), `prlimit --as=` and `prlimit --data=`, debug information off.

## Verification

In a Linux container on this branch, cgroup v1 for memory, so every run took the fallback:

- `cargo test -p rrd-engine --lib --locked linux_supervisor`: 8 passed, 0 failed, 4 ignored (three fixtures and the delegated case). Same with `--all-features`.
- `cargo test -p rrd-engine --lib --locked attunement`: 89 passed, 0 failed, 7 ignored.
- `cargo clippy -p rrd-engine --lib --tests --locked`: no warnings. `cargo fmt --check`: clean.
- `python3 scripts/ci/check_selected_tests.py`, `check_architecture.py`, `check_code_shape.py`: OK. `pytest scripts/ci/test_selected_tests.py test_select_ci_lanes.py test_ci_lanes_policy.py`: 43 passed.

Not run here: the cgroup path. This machine has no cgroup v2 memory controller. The qualification step, `scripts/ci/run_parser_cgroup.py`, runs `delegated_cgroup_limits_parse_worker_memory` alone in `sudo -n systemd-run --scope -p Delegate=yes`, as root, in the installed lifecycle job, which runs on the full matrix.

- Full matrix run 47558469435 at `506c174`: the qualification failed with "the delegated cgroup was not used". It ran the case as the runner's user (`--uid`, `--gid`). A scope has no `User=`, so systemd leaves the delegated cgroup owned by root and the engine could not write its control files; the refusal was only logged. At `01d6da2` the case runs as root, and when the cgroup is refused it panics with the refusal (`cgroup::refusal`). Locally that prints "the memory controller is not available to /sys/fs/cgroup/unified/". The same run's `verify` and `engine suite (engine-authority)` jobs failed `retired_pre_release_identity_is_absent_from_the_active_repository`: the engine's leaf was named with the retired split-engine identity. The leaf is now `rrd`, the daemon's name, and the test reads it from `cgroup::ENGINE_LEAF`; `cargo test -p rrd-engine --test workspace_architecture` passes, 36 of 36. 

- Full matrix run 47559607384 at `4e86726`: every job passed, `ci-gate` included. In the installed lifecycle job, `delegated_cgroup_limits_parse_worker_memory` passed inside the delegated scope: the engine moved into `rrd`, the worker ran under `memory.max` = 1 GiB with swap 0, was killed by the out-of-memory killer (exit 137, `oom_kill` counted), and its cgroup was removed.

## Not covered, and still open

- **Which deployments get the cgroup path.** A systemd unit with `Delegate=yes` and the engine as its only process does. A plain service, a container with a read-only cgroup mount, or a shell that started the engine does not, and falls back with one warning line. No installer or unit file sets `Delegate=yes` today.
- **Pull requests do not run the qualification step.** The lane selector gives an engine change the engine lanes, not the installed lifecycle job, so the delegated path is proven on dispatch of the full matrix, as the mount qualification is.
- **The out-of-memory kill is not told apart** from other deaths of the worker: the Parse step reports `worker_exited` for both. `memory.events` holds the count if a later change wants a distinct reason.
- **Swap.** Where the kernel does not account swap, `memory.swap.max` is absent and a worker may swap past `memory.max`.

**Roadmap/POA&M change:** none.
