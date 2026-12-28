#!/usr/bin/env python3
"""Wake an AI session when what it pushed needs it, and keep it from stopping blind.

A session that has pushed work must not sit idle until the owner asks, and must not spend
anything while it waits. So the waiting is done by this program, not by the session:

- `wait`: run in the background after a push. It looks every minute at the session's open pull
  requests, the merge alarms and the last run on `main` of both repositories, and exits as soon
  as there is something to do: a check failed, an alarm opened, or everything merged and `main`
  is green. The editor starts the session again when a background command it started exits, so
  this program's exit is the poke. It reads nothing but GitHub and changes nothing.
- `stop`: the editor's Stop hook, with the hook's JSON payload on stdin. A session that still
  has pull requests in flight or an alarm open, and has no `wait` running, is told to start one
  and is not allowed to stop.
- `status`: prints what is in flight, once.

Exit status of `wait`: 0 when everything landed, 2 when something needs repair, 3 when it gave
up waiting. The last line it prints says which and why.
"""

from __future__ import annotations

import argparse
import json
import os
import sys
import tempfile
import time
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import alarm_gate  # noqa: E402

REPOSITORIES = alarm_gate.REPOSITORIES
# Check conclusions that mean a job did not pass and will not without a change.
FAILED = frozenset({"FAILURE", "CANCELLED", "TIMED_OUT", "ACTION_REQUIRED", "STARTUP_FAILURE"})
RUN_FAILED = frozenset({"failure", "cancelled", "timed_out", "action_required", "startup_failure"})
INTERVAL_SECONDS = 60
GIVE_UP_AFTER_SECONDS = 3 * 60 * 60
# A `wait` that has not written its mark for this long is taken as gone.
MARK_STALE_AFTER_SECONDS = 3 * INTERVAL_SECONDS
MARK = Path(tempfile.gettempdir()) / "rrflow-landing-watch.json"


@dataclass(frozen=True)
class PullRequest:
    repository: str
    number: int
    title: str
    auto_merge: bool
    failed_checks: tuple[str, ...]


@dataclass(frozen=True)
class MainRun:
    repository: str
    # "pending" while any run of the head commit is unfinished, else "green" or "red".
    state: str
    url: str


@dataclass(frozen=True)
class Verdict:
    # "waiting", "landed" or "repair"
    kind: str
    lines: tuple[str, ...]


def open_pull_requests() -> list[PullRequest]:
    found = []
    for repository in REPOSITORIES:
        listed = json.loads(alarm_gate.run([
            "gh", "pr", "list", "--repo", repository, "--author", "@me", "--state", "open",
            "--json", "number,title,autoMergeRequest,statusCheckRollup"]))
        for entry in listed:
            failed = tuple(sorted(
                check.get("name") or check.get("context") or "a check"
                for check in entry.get("statusCheckRollup") or []
                if (check.get("conclusion") or check.get("state") or "").upper() in FAILED))
            found.append(PullRequest(repository, entry["number"], entry["title"],
                                     bool(entry.get("autoMergeRequest")), failed))
    return found


def main_runs() -> list[MainRun]:
    found = []
    for repository in REPOSITORIES:
        runs = json.loads(alarm_gate.run([
            "gh", "run", "list", "--repo", repository, "--branch", "main", "--event", "push",
            "--limit", "20", "--json", "status,conclusion,headSha,url"]))
        if not runs:
            continue
        head = [run for run in runs if run["headSha"] == runs[0]["headSha"]]
        if any(run["status"] != "completed" for run in head):
            state = "pending"
        elif any((run.get("conclusion") or "") in RUN_FAILED for run in head):
            state = "red"
        else:
            state = "green"
        failed = next((run for run in head if (run.get("conclusion") or "") in RUN_FAILED), head[0])
        found.append(MainRun(repository, state, failed["url"]))
    return found


def verdict(pull_requests: list[PullRequest], alarms: list[alarm_gate.Alarm],
            mains: list[MainRun], settled: frozenset[tuple[str, int]] = frozenset()) -> Verdict:
    """What the session should do now. Repair comes before waiting, and waiting before done."""
    # An alarm about a pull request whose checks no longer show a failure has had its repair
    # pushed: the alarm closes when that run passes, so it is waited on, not repaired again.
    rerunning = {(pull.repository, pull.number) for pull in pull_requests if not pull.failed_checks}
    repaired, repair = [], []
    for alarm in alarms:
        named = alarm_gate.ALARM_PULL_REQUEST.search(alarm.title)
        pull = (alarm.repository, int(named.group(1))) if named else None
        if pull in rerunning:
            repaired.append(f"repair pushed, checks running: {alarm.title}")
        elif pull in settled:
            # Merged or closed: the alarm closes itself a moment later.
            repaired.append(f"its pull request is merged or closed, the alarm is closing: {alarm.title}")
        else:
            repair.append(f"ALARM: {alarm.title} {alarm.url}")
    repair += [f"FAILED: {pull.repository} #{pull.number} ({', '.join(pull.failed_checks)})"
               for pull in pull_requests if pull.failed_checks]
    repair += [f"MAIN IS RED: {run.repository} {run.url}" for run in mains if run.state == "red"]
    if repair:
        return Verdict("repair", tuple(repair))
    waiting = repaired + [f"open: {pull.repository} #{pull.number} {pull.title}"
               + ("" if pull.auto_merge else " (auto-merge is OFF: it will not merge by itself)")
               for pull in pull_requests]
    waiting += [f"main still running: {run.repository}" for run in mains if run.state == "pending"]
    if waiting:
        return Verdict("waiting", tuple(waiting))
    return Verdict("landed", ("nothing is open and main is green in both repositories",))


def settled_pull_requests(alarms: list[alarm_gate.Alarm], still_open: set[tuple[str, int]]) -> frozenset[tuple[str, int]]:
    """The pull requests alarms name that are no longer open."""
    found = set()
    for alarm in alarms:
        named = alarm_gate.ALARM_PULL_REQUEST.search(alarm.title)
        if not named or (alarm.repository, int(named.group(1))) in still_open:
            continue
        state = json.loads(alarm_gate.run(["gh", "pr", "view", named.group(1), "--repo", alarm.repository,
                                           "--json", "state"]))["state"]
        if state != "OPEN":
            found.add((alarm.repository, int(named.group(1))))
    return frozenset(found)


def look() -> Verdict:
    pulls, alarms = open_pull_requests(), alarm_gate.open_alarms()
    settled = settled_pull_requests(alarms, {(pull.repository, pull.number) for pull in pulls})
    return verdict(pulls, alarms, main_runs(), settled)


def watcher_alive(now: float, mark: Path = MARK) -> bool:
    try:
        written = json.loads(mark.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return False
    return now - float(written.get("at", 0)) < MARK_STALE_AFTER_SECONDS


def stop_decision(kind: str, lines: tuple[str, ...], alive: bool, already_told: bool) -> dict | None:
    """The Stop hook's answer: None lets the session stop."""
    if kind == "landed" or alive or already_told:
        return None
    what = "needs repair" if kind == "repair" else "is still in flight"
    return {
        "decision": "block",
        "reason": (f"Work {what} and nothing is watching it:\n" + "\n".join(f"- {line}" for line in lines)
                   + "\nRepair what is broken now. For what is only waiting, start "
                   "`python scripts/dev/landing_watch.py wait` as a background command before you "
                   "stop: it costs nothing while it waits and wakes you when there is something to do."),
    }


def wait(interval: int, give_up_after: int) -> int:
    started = time.time()
    last = None
    try:
        while True:
            now = time.time()
            MARK.write_text(json.dumps({"pid": os.getpid(), "at": now}), encoding="utf-8")
            try:
                current = look()
            except Exception as error:  # a failed read is not news; look again
                current = Verdict("waiting", (f"GitHub could not be read: {error}",))
            if current.lines != last:
                print(time.strftime("%H:%M:%S"), current.kind, *current.lines, sep="\n  ", flush=True)
                last = current.lines
            if current.kind == "landed":
                print("LANDED: " + current.lines[0], flush=True)
                return 0
            if current.kind == "repair":
                print("REPAIR NEEDED: " + " | ".join(current.lines), flush=True)
                return 2
            if now - started > give_up_after:
                print("GAVE UP WAITING: " + " | ".join(current.lines), flush=True)
                return 3
            time.sleep(interval)
    finally:
        MARK.unlink(missing_ok=True)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("mode", choices=("wait", "stop", "status"))
    parser.add_argument("--interval", type=int, default=INTERVAL_SECONDS)
    parser.add_argument("--give-up-after", type=int, default=GIVE_UP_AFTER_SECONDS)
    arguments = parser.parse_args(argv)
    if arguments.mode == "wait":
        return wait(arguments.interval, arguments.give_up_after)
    if arguments.mode == "status":
        current = look()
        print(current.kind, *current.lines, sep="\n  ")
        return 0
    try:
        payload = json.loads(sys.stdin.read() or "{}")
    except json.JSONDecodeError:
        payload = {}
    try:
        current = look()
    except Exception:  # a stop is not held hostage to a network fault
        return 0
    answer = stop_decision(current.kind, current.lines, watcher_alive(time.time()),
                           bool(payload.get("stop_hook_active")))
    if answer is not None:
        print(json.dumps(answer))
    return 0


if __name__ == "__main__":
    sys.exit(main())
