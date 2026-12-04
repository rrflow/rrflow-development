#!/usr/bin/env python3
"""Keep every read of the runtime log and every snapshot reducer on an explicit list.

Owner: docs/poam/rrflow-1.0-alpha/poam-099.md (owner, 2026-12-04: "Move the fast
structural/taxonomy source walk into the scripts lane (zero-compile)").

A query, a vector search, a retrieval, a context assembly, a memory read and an inference read at
one stamp; none of them may replay the runtime log or rebuild a snapshot from it. This check reads
every tracked Rust file under `rrflow/`, `rrd/` and `lab/`, counts each call that does, and
compares the counts with `read_closure_allowances.json`:

- `allowed`          a path, a kind and a count, with the operation that needs it: a test oracle,
                     a repair, a diagnostic.
- `known_deficient`  a normal-path replay not yet removed, tolerated only while the POA&M record
                     it names is not closed.

The check fails when a file reads the log and is not listed, when a listed count differs, or when
a listed use is gone. Removing a replay therefore means removing its entry in the same change.

It compiles nothing, so it runs on every candidate whatever crate the change touches.
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

from check_architecture import ROOT, load_manifest, tracked_rust

ALLOWANCES = "scripts/ci/read_closure_allowances.json"
LEDGER = "docs/poam/rrflow-1.0-alpha.md"
# Each needle is written in two halves so that this file never contains one.
KINDS: dict[str, str] = {
    "causal_log_page": "read" + "_changes(",
    "alternate_causal_log_page": "runtime_read" + "_changes(",
    "unstamped_causal_log_page": "changes" + "_since(",
    "snapshot_causal_log_page": "snapshot" + "_changes(",
    "data_snapshot_reducer": "RuntimeDataSnapshot::from" + "_changes(",
    "graph_snapshot_reducer": "RuntimeGraphSnapshot::from" + "_changes(",
}
PRESENT_DEFICIENCY_STATUSES = ("Open", "Sequenced", "Verifying")
Use = tuple[str, str]


def count_bounded(compact: str, needle: str) -> int:
    """Count `needle` where it is not the tail of a longer identifier."""
    count, start = 0, 0
    while (offset := compact.find(needle, start)) != -1:
        before = compact[offset - 1] if offset else ""
        if not (before.isascii() and (before.isalnum() or before == "_")):
            count += 1
        start = offset + len(needle)
    return count


def measure(sources: dict[str, str]) -> dict[Use, int]:
    """Count every kind of sensitive read in each source, ignoring whitespace."""
    found: dict[Use, int] = {}
    for path, text in sources.items():
        compact = "".join(character for character in text if character not in " \t\n\r\x0b\x0c")
        for kind, needle in KINDS.items():
            if count := count_bounded(compact, needle):
                found[(path, kind)] = count
    return found


def poam_status(ledger: str, identifier: str) -> str | None:
    for line in ledger.splitlines():
        cells = [cell.strip() for cell in line.split("|")]
        if len(cells) > 3 and cells[1] == identifier:
            return cells[3]
    return None


def expected(allowances: dict, ledger: str) -> tuple[dict[Use, int], list[str]]:
    """The listed uses, and every reason the list itself is not acceptable."""
    listed: dict[Use, int] = {}
    failures: list[str] = []
    for section in ("allowed", "known_deficient"):
        for entry in allowances.get(section, []):
            use = (entry.get("path", ""), entry.get("kind", ""))
            label = f"{use[0]} ({use[1]})"
            if use[1] not in KINDS:
                failures.append(f"{label}: unknown kind")
            if not str(entry.get("operation", "")).strip() or not isinstance(entry.get("count"), int) or entry["count"] < 1:
                failures.append(f"{label}: an entry names a real operation and a count above zero")
                continue
            if use in listed:
                failures.append(f"{label}: listed twice")
            listed[use] = entry["count"]
            if section == "known_deficient" and poam_status(ledger, entry.get("poam", "")) not in PRESENT_DEFICIENCY_STATUSES:
                failures.append(f"{label}: a known replay needs a POA&M record that is not closed")
    return listed, failures


def compare(found: dict[Use, int], listed: dict[Use, int]) -> list[str]:
    failures = []
    for use in sorted(set(found) | set(listed)):
        have, want = found.get(use, 0), listed.get(use, 0)
        if have == want:
            continue
        label = f"{use[0]}: {use[1]}"
        if not want:
            failures.append(f"{label} appears {have} time(s) and is not listed")
        elif not have:
            failures.append(f"{label} is listed {want} time(s) and no longer appears; remove its entry")
        else:
            failures.append(f"{label} appears {have} time(s), listed {want}")
    return failures


def main() -> int:
    groups = load_manifest(ROOT)["group"]
    sources = {path: (ROOT / path).read_text(encoding="utf-8") for path in tracked_rust(ROOT, groups)}
    allowances = json.loads((ROOT / ALLOWANCES).read_text(encoding="utf-8"))
    listed, failures = expected(allowances, (ROOT / LEDGER).read_text(encoding="utf-8"))
    failures += compare(measure(sources), listed)
    for failure in failures:
        print(f"::error::read-closure: {failure}")
    if failures:
        print("read-closure: a normal query, vector, retrieval, context, memory or inference read may not be listed; "
              f"a test oracle, repair or diagnostic is listed in {ALLOWANCES} with its operation")
        return 1
    print(f"read-closure: OK: {len(sources)} Rust files, {len(listed)} listed uses")
    return 0


if __name__ == "__main__":
    sys.exit(main())
