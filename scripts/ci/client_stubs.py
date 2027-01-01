#!/usr/bin/env python3
"""The AI client's stubs for this repository's workflows, made from the workflows' variants.

    python scripts/ci/client_stubs.py           write every stub that is missing or stale
    python scripts/ci/client_stubs.py --check   fail on a stale or missing stub, on a file in the client's workflow
                                                folder that no variant makes, and on a workflow's folder out of form

A workflow is a folder under `.ai/workflows/` (the development framework, 1.7). A client finds a workflow by name in a
folder of its own; a stub there only runs the workflow with a variant's arguments and holds nothing of its own.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ".ai/workflows"
STUBS = ".claude/workflows"
FORM = {"README.md", "workflow.js", "workflow.test.js", "variants"}


def variants(root: Path) -> dict[str, tuple[str, dict]]:
    """Every variant by its name: the workflow it belongs to, and what its file holds."""
    found = {}
    for file in sorted((root / WORKFLOWS).glob("*/variants/*.json")):
        found[file.stem] = (file.parent.parent.name, json.loads(file.read_text(encoding="utf-8")))
    return found


def stub(name: str, workflow: str, variant: dict) -> str:
    meta = {"name": name, "description": variant["description"]}
    if variant.get("whenToUse"):
        meta["whenToUse"] = variant["whenToUse"]
    given = json.dumps(variant.get("arguments") or {}, ensure_ascii=False)
    return (f"export const meta = {json.dumps(meta, ensure_ascii=False, indent=2)}\n\n"
            f"// Made by `python scripts/ci/client_stubs.py` from\n"
            f"// {WORKFLOWS}/{workflow}/variants/{name}.json. Not edited by hand.\n"
            f"return await workflow({{ scriptPath: '{WORKFLOWS}/{workflow}/workflow.js' }},\n"
            f"  Object.assign({given}, typeof args === 'string' ? {{ request: args }} : args))\n")


def stubs(root: Path) -> dict[str, str]:
    return {f"{name}.js": stub(name, workflow, variant) for name, (workflow, variant) in variants(root).items()}


def problems(root: Path) -> list[str]:
    """What is wrong with the workflows' folders and the client's stubs, one line each."""
    said = []
    seen: dict[str, str] = {}
    for folder in sorted(path for path in (root / WORKFLOWS).iterdir() if path.is_dir()):
        held = {path.name for path in folder.iterdir() if path.name != "__pycache__"}
        where = f"{WORKFLOWS}/{folder.name}"
        said += [f"{where} has no {name}" for name in sorted(FORM - held)]
        said += [f"{where}/{name} is not part of a workflow's form" for name in sorted(held - FORM)]
        if "variants" in held:
            files = sorted((folder / "variants").iterdir())
            if not files:
                said.append(f"{where}/variants holds no variant")
            for file in files:
                if file.suffix != ".json":
                    said.append(f"{where}/variants/{file.name} is not a variant")
                elif file.stem in seen:
                    said.append(f"{where}/variants/{file.name} has the name of a variant of {seen[file.stem]}")
                seen.setdefault(file.stem, folder.name)
    wanted = stubs(root)
    folder = root / STUBS
    held = {path.name: path for path in folder.iterdir()} if folder.exists() else {}
    for name, text in wanted.items():
        if name not in held:
            said.append(f"{STUBS}/{name} is missing; run: python scripts/ci/client_stubs.py")
        elif held[name].read_bytes().decode() != text:
            said.append(f"{STUBS}/{name} is stale; run: python scripts/ci/client_stubs.py")
    for name in sorted(set(held) - set(wanted)):
        said.append(f"{STUBS}/{name} is made by no variant: the client's save key writes a whole copy there. "
                    f"Make what it is for a variant under {WORKFLOWS}/, then remove it")
    return said


def render(root: Path) -> list[str]:
    """Write every stub that is missing or stale. A file that no variant makes is left for a person to look at."""
    (root / STUBS).mkdir(parents=True, exist_ok=True)
    written = []
    for name, text in stubs(root).items():
        path = root / STUBS / name
        if not path.exists() or path.read_bytes().decode() != text:
            path.write_bytes(text.encode())
            written.append(f"{STUBS}/{name}")
    return written


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("--check", action="store_true")
    if parser.parse_args(argv).check:
        said = problems(ROOT)
        print("\n".join(said) or f"client-stubs: OK: {len(variants(ROOT))} workflow variants, each with its stub")
        return 1 if said else 0
    written = render(ROOT)
    print("\n".join(f"wrote {name}" for name in written) or "client-stubs: every stub was current")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
