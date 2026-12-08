#!/usr/bin/env python3
"""Fail a candidate pull request that is empty, stacked or stale.

The limits are machine-enforced because prose did not hold: by 2026-11-09 the
repository had 27 open pull requests, 20 of them drafts, most 130 to 420
commits behind main, two of them merged with no file changes. The numbers come
from measured practice, not taste:

- Google's reviewed changes have a median of about 24 lines and are approved in
  under four hours (Sadowski et al., "Modern Code Review: A Case Study at
  Google", ICSE-SEIP 2018). The Cisco/SmartBear review study of 2,500 reviews
  found review effectiveness falls off past 200 to 400 lines.
- DORA's trunk-based development capability sets the bar at three or fewer
  active branches and daily merges to trunk.

How many pull requests are open is not checked. A cap of five open, three by
one author, stood here from 2026-11-10; the owner removed it on 2026-12-08:
"THAT IS THE DUMBEST FUCKING LIMIT EVER", "I NEVER REQUESTED IT", "GET IT THE
FUCK OUT OF MY CODEBASE". It had refused a finished pull request because other
sessions' drafts were open.

Checks, each with a test in `test_pr_governance.py`:

- an empty diff fails (a merge with nothing in it is not a landing);
- more than `MAX_LINES` hand-written changed lines is reported as an advisory,
  never a failure. The cited studies measure human line-by-line review; a
  complete package is the owner's landing unit, generated projections are not
  reviewed line by line (GitHub collapses `linguist-generated` files), and
  size labels in practice (Kubernetes `size/*`) inform rather than block;
- a base other than `main` fails (no stacked pull requests);
- a branch whose merge base with main is older than `MAX_AGE_DAYS` fails.

The script reads facts from the GitHub event and the repository; `evaluate`
is pure so the rules are tested without GitHub.
"""

from __future__ import annotations

import argparse
import json
import os
import subprocess
import sys
import urllib.request
from dataclasses import dataclass
from datetime import datetime, timezone
from pathlib import Path

MAX_LINES = 400
MAX_AGE_DAYS = 3
# Paths produced by a generator, a lockfile or a golden refresh. They count as
# changed files but not as hand-written lines.
GENERATED_MARKERS = ("/generated/", "eval/schemas/", "openapi", "signal-catalogue", "signal_catalogue")
GENERATED_SUFFIXES = (".lock", "pnpm-lock.yaml", "package-lock.json", "go.sum")


@dataclass
class Facts:
    number: int
    author: str
    base_ref: str
    changed_files: int
    changed_lines: int
    merge_base_age_days: float
    generated_lines: int = 0


def evaluate(facts: Facts) -> list[str]:
    """Every rule the pull request breaks, in a fixed order; empty means admitted."""
    violations: list[str] = []
    if facts.changed_files == 0:
        violations.append("the pull request changes no files; a merge with nothing in it is not a landing")
    if facts.base_ref != "main":
        violations.append(f"the base is {facts.base_ref}; pull requests open against main only, no stacks")
    if facts.merge_base_age_days > MAX_AGE_DAYS:
        violations.append(
            f"the branch's merge base with main is {facts.merge_base_age_days:.1f} days old; the limit is "
            f"{MAX_AGE_DAYS}. Merge main into the branch first"
        )
    return violations


def is_generated(path: str) -> bool:
    lowered = path.lower()
    return any(marker in lowered for marker in GENERATED_MARKERS) or lowered.endswith(GENERATED_SUFFIXES)


def generated_line_count(numstat: str) -> int:
    """Lines changed in generated paths, from `git diff --numstat` output."""
    total = 0
    for line in numstat.splitlines():
        parts = line.split(chr(9))
        if len(parts) == 3 and parts[0].isdigit() and parts[1].isdigit() and is_generated(parts[2]):
            total += int(parts[0]) + int(parts[1])
    return total


def advisories(facts: Facts) -> list[str]:
    """Facts a reviewer should see that never block a landing."""
    hand_written = max(facts.changed_lines - facts.generated_lines, 0)
    if hand_written > MAX_LINES:
        return [f"large package: {hand_written} hand-written changed lines ({facts.generated_lines} generated "
                f"lines excluded) exceed {MAX_LINES}; review from the pull request's change brief and "
                f"traceability map"]
    return []


def github_json(url: str, token: str | None) -> object:
    request = urllib.request.Request(url, headers={"Accept": "application/vnd.github+json", "User-Agent": "rrflow-ci"})
    if token:
        request.add_header("Authorization", f"Bearer {token}")
    with urllib.request.urlopen(request, timeout=60) as response:
        return json.load(response)


def merge_base_age_days(base: str, head: str, root: Path) -> float:
    merge_base = subprocess.run(["git", "merge-base", base, head], cwd=root, check=True,
                                capture_output=True, text=True).stdout.strip()
    committed = subprocess.run(["git", "show", "-s", "--format=%ct", merge_base], cwd=root, check=True,
                               capture_output=True, text=True).stdout.strip()
    return (datetime.now(timezone.utc).timestamp() - int(committed)) / 86400


def diff_numstat(base: str, head: str, root: Path) -> str:
    return subprocess.run(["git", "diff", "--numstat", f"{base}...{head}"], cwd=root, check=True,
                          capture_output=True, text=True).stdout


def facts_from_github(event: dict, repository: str, token: str | None, root: Path) -> Facts:
    # The event payload is frozen when the run is first triggered and is reused
    # by every rerun. The live pull request is the authority for its refs and size.
    api = f"https://api.github.com/repos/{repository}"
    pull = github_json(f"{api}/pulls/{event['pull_request']['number']}", token)
    return Facts(
        number=pull["number"],
        author=pull["user"]["login"],
        base_ref=pull["base"]["ref"],
        changed_files=int(pull.get("changed_files", 0)),
        changed_lines=int(pull.get("additions", 0)) + int(pull.get("deletions", 0)),
        merge_base_age_days=merge_base_age_days(pull["base"]["sha"], pull["head"]["sha"], root),
        generated_lines=generated_line_count(diff_numstat(pull["base"]["sha"], pull["head"]["sha"], root)),
    )


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--event", type=Path, default=Path(os.environ.get("GITHUB_EVENT_PATH", "")))
    parser.add_argument("--repository", default=os.environ.get("GITHUB_REPOSITORY", ""))
    args = parser.parse_args(argv)
    event_name = os.environ.get("GITHUB_EVENT_NAME", "")
    if event_name != "pull_request":
        print(f"pr-governance: {event_name or 'no'} event, nothing to check")
        return 0
    event = json.loads(args.event.read_text(encoding="utf-8"))
    facts = facts_from_github(event, args.repository, os.environ.get("GITHUB_TOKEN"), Path.cwd())
    violations = evaluate(facts)
    for advisory in advisories(facts):
        print(f"::warning::pr-governance: {advisory}")
    for violation in violations:
        print(f"::error::pr-governance: {violation}")
    if violations:
        return 1
    print(f"pr-governance: OK: #{facts.number} by {facts.author}, {facts.changed_lines} lines, "
          f"merge base {facts.merge_base_age_days:.1f} days old")
    return 0


if __name__ == "__main__":
    sys.exit(main())
