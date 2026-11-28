#!/usr/bin/env python3
"""Write the workspace map: every group, crate and subject as one outline, with the dependency graph.

The map is generated from `architecture.toml`, each crate's `Cargo.toml` and the tracked folders.
Nothing in it is written by hand, so it cannot drift from the code: `check_architecture.py` fails
when the file on disk differs from what this script would write.

The outline is plain nested Markdown, which mind-map tools read directly.
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

from check_architecture import ROOT, group_of, load_manifest, read_members, tracked_rust

OUTPUT = "docs/architecture/workspace-map.md"
HEADER = """# Workspace map

**Status:** active generated projection; do not edit. Written by `scripts/ci/workspace_map.py`
**Coordinate:** `rrflow://rrflow-instance/data/architecture/workspace-map`
**Owner:** none; [the development framework](code-structure-and-conventions.md) owns the layout and `architecture.toml` owns the crate list

Every crate in layering order, what it uses, and the subjects inside it. A subject is a file or
folder directly under the crate's `src/`.
"""


def subjects(directory: str, paths: list[str]) -> list[str]:
    """The names directly under `<directory>/src/`, a folder shown once with a trailing slash."""
    prefix = f"{directory}/src/"
    folders, files = set(), set()
    for path in paths:
        if not path.startswith(prefix):
            continue
        rest = path[len(prefix):].split("/")
        if len(rest) > 1:
            folders.add(rest[0])
        else:
            files.add(rest[0].removesuffix(".rs"))
    names = [f"{name}/" if name in folders else name for name in sorted(folders | files)]
    return [name for name in names if name not in ("lib", "main")]


def description(root: Path, directory: str) -> str:
    with (root / directory / "Cargo.toml").open("rb") as source:
        return tomllib.load(source)["package"].get("description", "").strip()


def render(root: Path = ROOT) -> str:
    manifest = load_manifest(root)
    members = read_members(root)
    paths = tracked_rust(root, manifest["group"])
    lines = [HEADER, "## Outline", "", "- RRFlow"]
    for group in manifest["group"]:
        lines.append(f"  - `{group['folder']}/`")
        for crate in manifest["crate"]:
            member = members.get(crate["name"])
            if member is None or group_of(member.directory, manifest["group"]) != group:
                continue
            text = description(root, member.directory)
            lines.append(f"    - `{member.directory}` ({crate['name']})" + (f": {text}" if text else ""))
            uses = crate.get("uses", [])
            lines.append("      - uses: " + (", ".join(f"`{name}`" for name in uses) if uses else "nothing"))
            found = subjects(member.directory, paths)
            if found:
                lines.append("      - subjects: " + ", ".join(f"`{name}`" for name in found))
    lines += ["", "## Dependencies", "", "An arrow points from a crate to a crate it uses. Lab crates are left out.", "",
              "```mermaid", "flowchart BT"]
    outside = {name for name, member in members.items()
               if (group_of(member.directory, manifest["group"]) or {}).get("outside", False)}
    for crate in manifest["crate"]:
        if crate["name"] in outside:
            continue
        node = crate["name"].replace("-", "_")
        lines.append(f"  {node}[{crate['name']}]")
        for used in crate.get("uses", []):
            lines.append(f"  {node} --> {used.replace('-', '_')}")
    lines += ["```", ""]
    return "\n".join(lines)


def problems(root: Path = ROOT) -> list[str]:
    path = root / OUTPUT
    current = path.read_text(encoding="utf-8") if path.is_file() else ""
    if current != render(root):
        return [f"{OUTPUT} is out of date; run `python scripts/ci/workspace_map.py`"]
    return []


def main() -> int:
    (ROOT / OUTPUT).write_text(render(), encoding="utf-8", newline="\n")
    print(f"workspace-map: wrote {OUTPUT}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
