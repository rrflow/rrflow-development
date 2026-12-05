#!/usr/bin/env python3
"""Require the parse worker's cgroup v2 memory limit under a delegated cgroup.

The ordinary supervisor tests run under whatever cgroup the runner gives them,
which is not delegated, so they exercise the `RLIMIT_DATA` fallback. This runs
the one delegated case alone in a transient systemd scope with `Delegate=yes`,
as root, so the engine must adopt the scope, move itself into
`rrflow-engine`, and kill a worker that touches pages past `memory.max`.
"""
import json
from pathlib import Path
import sys

from selected_tests import PARSER_CGROUP_CASE

from run_offline_lifecycle import require, run


def main() -> None:
    require(sys.platform == "linux", "cgroup qualification requires native Linux")
    require(Path("/sys/fs/cgroup/cgroup.controllers").is_file(),
            "cgroup qualification requires the unified cgroup v2 hierarchy")
    build = run("cargo", "test", "--locked", "-p", "rrd-engine", "--lib", "--no-run",
                "--message-format=json", timeout=1800, process_group=True)
    artifacts = {
        Path(row["executable"]).resolve(strict=True)
        for line in build.stdout.splitlines()
        if (row := json.loads(line)).get("reason") == "compiler-artifact"
        and row.get("executable") and row["target"]["name"] == "rrd_engine"
        and row["profile"]["test"]
    }
    require(len(artifacts) == 1, "Cargo must identify one rrd-engine unit test executable")
    executable = str(artifacts.pop())
    case = f"engine::attunement::linux_supervisor::tests::{PARSER_CGROUP_CASE}"
    listing = run(executable, "--list", "--ignored", timeout=60).stdout
    require(listing.splitlines().count(f"{case}: test") == 1, "required cgroup case is absent")
    # systemd-run --scope execs the test binary, so it is the only process in
    # the scope; sudo stays outside it. RuntimeMaxSec bounds the scope. The
    # case runs as root: a scope has no User=, so systemd leaves its delegated
    # cgroup owned by root, and only root may write its control files.
    result = run("sudo", "-n", "systemd-run", "--scope", "--quiet", "--collect",
                 "-p", "Delegate=yes", "-p", "RuntimeMaxSec=120",
                 "--setenv=RUST_BACKTRACE=1",
                 executable, "--ignored", "--exact", case, "--nocapture",
                 timeout=150, process_group=True, check=False)
    print(result.stdout, end="")
    print(result.stderr, end="", file=sys.stderr)
    require(result.returncode == 0 and f"test {case} ... ok" in result.stdout
            and "1 passed; 0 failed; 0 ignored;" in result.stdout,
            "the delegated cgroup memory limit did not pass")


if __name__ == "__main__":
    main()
