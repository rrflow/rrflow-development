# The supervisor tests' 512 MiB address limit, measured: the child needs 297 MiB

**Status:** active change evidence

**Coordinate:** `rrflow://rrflow-instance/data/evidence/change-journal/repository/supervisor-address-limit-measured-20261202`

**Owner:** the [candidate CI pipeline](../../../operations/ci.md); the order of work in the [owner direction of 2026-11-30](../../../roadmap/engine-identity-owner-direction-20261130.md), entries of 2026-12-02

**Starting revision:** `main` at `8b0238385`.

## Why

- The owner's order of work of 2026-12-02 lists this gap: "Supervisor test memory limit: it had about 9 MiB of headroom on 11-24 and hasn't been re-measured."
- The [routing package's journal](ci-route-data-and-manifests-20261202.md) recorded it the same way. The optional-feature lane (`rrd-engine`) failed on 11-23 and 11-24: the supervisor's fixture child segfaulted (`Some(139)`) under a 256 MiB address limit. #508 raised the limit to 512 MiB.
- "About 9 MiB" compared the limit with the test binary's file size, 527 MB, which is about 503 MiB. File size is not what the limit constrains. `RLIMIT_AS` counts the address space the child maps, and an ELF file holds sections that are never mapped, such as its symbol tables.

## Measurement

On 2026-12-02 under WSL Ubuntu on the owner's machine, the binary was built the way the optional-feature lane builds it:

- `cargo test -p rrd-engine --lib --all-features --locked --no-run` with `CARGO_PROFILE_TEST_DEBUG=0`;
- the source was `main` at `18892e5e6` plus #540's change to `rrd/engine/src/engine/installation/inventory/git_inputs.rs`, which was then uncommitted and was committed as `c55725e64` two minutes later.

The binary was 527,692,288 bytes. A binary search with `prlimit --as=<limit>` ran one fixture child, `engine::attunement::linux_supervisor::tests::parent_death_marker_requires_complete_pid`, at limits from 64 to 1,024 MiB:

| Result | Value |
|---|---|
| Smallest limit under which the child starts and exits normally | 297 MiB |
| The tests' limit, `CHILD_ADDRESS_LIMIT` in `rrd/engine/src/engine/attunement/linux_supervisor/tests.rs` | 512 MiB |
| Headroom | 215 MiB |
| `linux_supervisor` tests, same binary | 7 passed, 0 failed, 3 ignored (the fixture children, run by the other tests) |

The limit has 215 MiB of headroom, not 9 MiB. The child's address space would have to grow by about 72%, from 297 to 512 MiB, before it failed to start.

## Reproduction

The script below ran in a Linux shell with this checkout mounted at `/mnt/d/localdev/devlabs/rrflow`:

```sh
export CARGO_TARGET_DIR=$HOME/target-rrflow-wsl CARGO_BUILD_JOBS=4 CARGO_PROFILE_TEST_DEBUG=0
bin=<the rrd_engine lib test executable from `cargo test -p rrd-engine --lib --locked --all-features --no-run --message-format=json`>
lo=64; hi=1024
while [ $((hi - lo)) -gt 1 ]; do
  mid=$(((lo + hi) / 2))
  if prlimit --as=$((mid * 1024 * 1024)) "$bin" --exact \
      engine::attunement::linux_supervisor::tests::parent_death_marker_requires_complete_pid >/dev/null 2>&1
  then hi=$mid; else lo=$mid; fi
done
echo "minimum_start_limit_mib=$hi"
"$bin" linux_supervisor
```

## Change

- This journal, and its line in the repository journal index.
- No code changes. The limit stays at 512 MiB. The tests' comment ties it to the product's default parse-worker limit, `max_memory_bytes` in `rrd/contract/src/attunement/derivation.rs`, which is also 512 MiB.

## Not covered, and still open

- **Default features are not measured here.** Only the `--all-features` run's log was kept. That build is the larger one, and it is the build the failing lane ran.
- **The measurement is Linux under WSL**, not the hosted runner. The runner links with `lld` (`test-debug0-lld1` in the lane's cache key), so its binary layout may differ slightly.
- **Nothing re-measures this automatically.** If the child stops starting, the tests fail loudly with the child's exit status (`assert_running`). This journal gives the steps to measure again.

**Research decision:** none. **Trace decision:** none. **Roadmap/POA&M change:** none.
