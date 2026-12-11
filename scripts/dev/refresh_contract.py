#!/usr/bin/env python3
"""Refresh everything derived from the public contract, in one command.

Run it after adding or changing an operation or a contract type:

    python scripts/dev/refresh_contract.py

It replaces the hand steps a contract change used to need: the OpenAPI digest
in `rrd/contract/src/protocol.rs` and in every record that cites it, the SDK
conformance fixture's operation count, the five SDKs' generated projections,
the signal projections, the storage qualification fixtures, the workspace map
and the navigation indexes. It changes no source and no test.
"""

from __future__ import annotations

import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROTOCOL = ROOT / "rrd/contract/src/protocol.rs"
FIXTURE = ROOT / "fixtures/rrd-sdk-conformance-v1.json"
SURFACES = [sys.executable, "scripts/ci/check_generated_surfaces.py"]
GENERATORS = [
    ("sdks/python", [sys.executable, "scripts/generate.py"]),
    ("sdks/java", [sys.executable, "scripts/generate.py"]),
    ("sdks/dotnet", [sys.executable, "scripts/generate.py"]),
    ("sdks/go", ["go", "run", "./cmd/generate"]),
    ("sdks/typescript", ["pnpm", "generate"]),
]


def run(command: list[str], cwd: Path = ROOT, env: dict[str, str] | None = None) -> str:
    """Runs a command and returns its output; a failure stops the refresh."""
    result = subprocess.run(
        command,
        cwd=cwd,
        env={**os.environ, **(env or {})},
        capture_output=True,
        text=True,
        shell=os.name == "nt" and command[0] in {"pnpm"},
        check=False,
    )
    if result.returncode != 0:
        sys.exit(
            f"{' '.join(command)} failed in {cwd}:\n{result.stdout}{result.stderr}"
        )
    return result.stdout + result.stderr


def replace_digest() -> str:
    """Writes the contract's current OpenAPI digest wherever the old one stands."""
    old = re.search(r'"([0-9a-f]{64})"', PROTOCOL.read_text(encoding="utf-8")).group(1)
    probe = subprocess.run(
        [*SURFACES, "--check"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=False,
    )
    found = re.search(
        r"missing OpenAPI digest ([0-9a-f]{64})", probe.stdout + probe.stderr
    )
    if found is None:
        return old
    new = found.group(1)
    listed = run(["git", "grep", "-l", old, "--", ".", ":!docs/evidence", ":!sdks"])
    for name in listed.split():
        path = ROOT / name
        path.write_bytes(path.read_bytes().replace(old.encode(), new.encode()))
    return new


def main() -> None:
    digest = replace_digest()
    for folder, command in GENERATORS:
        run(command, ROOT / folder)
    written = run([*SURFACES, "--write"])
    count = re.search(r"(\d+) HTTP operations", written).group(1)
    fixture = FIXTURE.read_bytes().decode("utf-8")
    FIXTURE.write_bytes(
        re.sub(
            r'"endpoint_count": \d+,', f'"endpoint_count": {count},', fixture
        ).encode("utf-8")
    )
    storage = [
        "cargo",
        "run",
        "--locked",
        "-q",
        "-p",
        "rrflow-lab-qualification-storage",
    ]
    run([*storage, "--example", "refresh_storage_contract"])
    run(
        ["cargo", "test", "--locked", "-q", "-p", "rrflow-lab-qualification-storage"],
        env={"RRFLOW_UPDATE_STORAGE_GOLDENS": "1"},
    )
    run([sys.executable, "scripts/ci/workspace_map.py"])
    run([sys.executable, "scripts/knowledge/render_navigation.py"])
    run(["cargo", "fmt"])
    print(f"contract refreshed: {count} HTTP operations, OpenAPI {digest}")


if __name__ == "__main__":
    main()
