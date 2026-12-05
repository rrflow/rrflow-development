"""Check the capability coverage list against its format and the code.

The list is `docs/reference/components/capability-coverage.json`; its format is
`docs/reference/components/capability-coverage.md`. Checks, without compiling:
- the document has the documented shape and only the documented statuses;
- section and capability identifiers are unique;
- `built` has proof, `partial` has proof and `closes_in`, `missing` has
  `closes_in`, `rejected` has a `note`;
- `closes_in` names a declared increment or `unassigned`;
- every proof names a file in this repository that defines `fn <test>`.
"""
from __future__ import annotations

import json
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
LIST = Path("docs/reference/components/capability-coverage.json")
CONTRACT_VERSION = 1
STATUSES = ("built", "partial", "missing", "rejected")
INCREMENT_STATES = {"done", "in_progress", "planned"}
IDENTIFIER = re.compile(r"[a-z0-9]+(?:[.-][a-z0-9]+)*")
CAPABILITY_KEYS = {
    "id", "group", "capability", "reference_term", "status", "rrflow_form",
    "proof", "closes_in", "note",
}


def defines_test(path: Path, test: str) -> bool:
    pattern = re.compile(rf"\bfn\s+{re.escape(test)}\s*[(<]")
    return pattern.search(path.read_text(encoding="utf-8")) is not None


def check(root: Path = ROOT) -> list[str]:
    errors: list[str] = []
    try:
        document = json.loads((root / LIST).read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        return [f"{LIST}: {error}"]

    if document.get("contract_version") != CONTRACT_VERSION:
        errors.append(f"contract_version must be {CONTRACT_VERSION}")
    measured = document.get("measured_at") or {}
    if not measured.get("revision") or not measured.get("date"):
        errors.append("measured_at needs a revision and a date")
    if tuple(document.get("statuses", ())) != STATUSES:
        errors.append(f"statuses must be exactly {list(STATUSES)}")

    increments: set[str] = set()
    for increment in document.get("increments", []):
        identifier = increment.get("id")
        if not identifier or identifier in increments:
            errors.append(f"increment {identifier!r} is missing or repeated")
        increments.add(identifier)
        if not increment.get("title"):
            errors.append(f"increment {identifier}: no title")
        if increment.get("state") not in INCREMENT_STATES:
            errors.append(f"increment {identifier}: unknown state")

    sections: set[str] = set()
    for section in document.get("sections", []):
        name = section.get("id")
        if not name or IDENTIFIER.fullmatch(name) is None or name in sections:
            errors.append(f"section {name!r} is missing, malformed or repeated")
            continue
        sections.add(name)
        if not section.get("component") or not section.get("crate"):
            errors.append(f"{name}: needs a component and a crate")
        elif not (root / section["crate"]).is_dir():
            errors.append(f"{name}: crate {section['crate']} does not exist")
        reference = section.get("reference")
        if reference is not None and not (
            reference.get("product") and reference.get("surface")
        ):
            errors.append(f"{name}: a reference needs a product and a surface")
        capabilities = section.get("capabilities", [])
        if capabilities and reference is None:
            errors.append(f"{name}: capabilities are measured against no reference")
        seen: set[str] = set()
        for row in capabilities:
            errors.extend(check_row(root, name, row, seen, increments))
    return errors


def check_row(root, section, row, seen, increments) -> list[str]:
    errors: list[str] = []
    identifier = row.get("id")
    where = f"{section}/{identifier}"
    if not identifier or IDENTIFIER.fullmatch(identifier) is None:
        return [f"{section}: capability id {identifier!r} is malformed"]
    if identifier in seen:
        errors.append(f"{where}: repeated")
    seen.add(identifier)
    unknown = set(row) - CAPABILITY_KEYS
    if unknown:
        errors.append(f"{where}: unknown keys {sorted(unknown)}")
    for key in ("group", "capability", "reference_term"):
        if not row.get(key):
            errors.append(f"{where}: no {key}")
    status = row.get("status")
    proof = row.get("proof", [])
    closes_in = row.get("closes_in")
    if status not in STATUSES:
        errors.append(f"{where}: unknown status {status!r}")
    if status in ("built", "partial"):
        if not proof:
            errors.append(f"{where}: {status} needs a proving test")
        if not row.get("rrflow_form"):
            errors.append(f"{where}: {status} needs its rrflow_form")
    if status in ("partial", "missing") and not closes_in:
        errors.append(f"{where}: {status} needs closes_in")
    if status in ("built", "rejected") and closes_in:
        errors.append(f"{where}: {status} closes in no increment")
    if status in ("missing", "rejected") and proof:
        errors.append(f"{where}: {status} has no proving test")
    if status == "rejected" and not row.get("note"):
        errors.append(f"{where}: rejected needs a note saying why")
    if closes_in and closes_in != "unassigned" and closes_in not in increments:
        errors.append(f"{where}: closes_in {closes_in} is no declared increment")
    for entry in proof:
        file, test = entry.get("file"), entry.get("test")
        path = root / file if file else None
        if path is None or not path.is_file() or ".." in Path(file).parts:
            errors.append(f"{where}: proof file {file!r} does not exist")
        elif not test or not defines_test(path, test):
            errors.append(f"{where}: {file} defines no fn {test}")
    return errors


def main() -> int:
    errors = check()
    for error in errors:
        print(f"capability coverage: {error}", file=sys.stderr)
    if not errors:
        print(f"capability coverage: {LIST} matches its format and the code")
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
