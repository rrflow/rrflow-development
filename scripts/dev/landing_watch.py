#!/usr/bin/env python3
"""Wake an AI session when what it pushed needs it, and keep it from stopping blind.

A session that has pushed work must not sit idle until the owner asks, and must not spend
anything while it waits. So the waiting is done by this program, not by the session:

- `wait`: run in the background after a push. It looks every minute at the session's open pull
  requests, the merge alarms and the last run on `main` of both repositories, and exits as soon
  as there is something to do: a check failed, an alarm opened, a pull request was closed without
  merging, or everything merged and `main` is green. It names what merged, from GitHub. The editor
  starts the session again when a background command it started exits, so this program's exit is
  the poke. It changes nothing.
- `stop`: the editor's Stop hook, with the hook's JSON payload on stdin. A session that still
  has pull requests in flight or an alarm open, and has no `wait` running, is told to start one
  and is not allowed to stop.
- `status`: prints what is in flight, once.

Exit status of `wait`: 0 when what it watched landed, 2 when something needs repair, 3 when it gave
up waiting, 4 when there was nothing to watch. The last line it prints says which and why.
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
    branch: str = ""

    @property
    def key(self) -> tuple[str, int]:
        return self.repository, self.number


@dataclass(frozen=True)
class MainRun:
    repository: str
    # "pending" while any run of the head commit is unfinished, else "green" or "red".
    state: str
    url: str


@dataclass(frozen=True)
class Gone:
    """A pull request this watch saw open and that GitHub no longer lists, as it says itself where that one stands."""
    state: str  # "MERGED", "CLOSED", or still "OPEN": a list can be behind
    said: str


@dataclass(frozen=True)
class Verdict:
    # "waiting", "landed", "repair", or "nothing" when there was nothing to watch
    kind: str
    lines: tuple[str, ...]


def open_pull_requests() -> list[PullRequest]:
    found = []
    for repository in REPOSITORIES:
        listed = json.loads(alarm_gate.run([
            "gh", "pr", "list", "--repo", repository, "--author", "@me", "--state", "open",
            "--json", "number,title,headRefName,autoMergeRequest,statusCheckRollup"]))
        for entry in listed:
            failed = tuple(sorted(
                check.get("name") or check.get("context") or "a check"
                for check in entry.get("statusCheckRollup") or []
                if (check.get("conclusion") or check.get("state") or "").upper() in FAILED))
            found.append(PullRequest(repository, entry["number"], entry["title"],
                                     bool(entry.get("autoMergeRequest")), failed, entry.get("headRefName") or ""))
    return found


def without_pull_request(pull_requests: list[PullRequest]) -> list[str]:
    """The branches checked out here that are pushed and have no open pull request yet."""
    found = []
    for repository, (checkout, trunk) in zip(REPOSITORIES, alarm_gate.CHECKOUTS):
        if not (checkout / ".git").exists():
            continue
        branch = alarm_gate.run(["git", "branch", "--show-current"], cwd=checkout).strip()
        if branch in ("", "main") or any(pull.repository == repository and pull.branch == branch for pull in pull_requests):
            continue
        if alarm_gate.run(["git", "ls-remote", "--heads", trunk.partition("/")[0], branch], cwd=checkout).strip():
            found.append(f"{repository} {branch}")
    return found


def asked_after(pull: PullRequest) -> Gone:
    said = json.loads(alarm_gate.run(["gh", "pr", "view", str(pull.number), "--repo", pull.repository,
                                      "--json", "state,mergeCommit"]))
    commit = (said.get("mergeCommit") or {}).get("oid") or ""
    return Gone(said["state"], f"{pull.repository} #{pull.number} {pull.title}" + (f" as {commit[:9]}" if commit else ""))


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
            mains: list[MainRun], settled: frozenset[tuple[str, int]] = frozenset(),
            unopened: list[str] | tuple = (), gone: list[Gone] | tuple = ()) -> Verdict:
    """What the session should do now. Repair comes before waiting, and waiting before done."""
    # An alarm about a pull request whose checks no longer show a failure has had its repair
    # pushed: the alarm closes when that run passes, so it is waited on, not repaired again.
    rerunning = {pull.key for pull in pull_requests if not pull.failed_checks}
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
    repair += [f"CLOSED WITHOUT MERGING: {one.said}" for one in gone if one.state == "CLOSED"]
    repair += [f"MAIN IS RED: {run.repository} {run.url}" for run in mains if run.state == "red"]
    if repair:
        return Verdict("repair", tuple(repair))
    waiting = repaired + [f"open: {pull.repository} #{pull.number} {pull.title}"
               + ("" if pull.auto_merge else " (auto-merge is OFF: it will not merge by itself)")
               for pull in pull_requests]
    waiting += [f"open, though not listed: {one.said}" for one in gone if one.state == "OPEN"]
    waiting += [f"pushed, and no pull request yet: {branch}" for branch in unopened]
    waiting += [f"main still running: {run.repository}" for run in mains if run.state == "pending"]
    if waiting:
        return Verdict("waiting", tuple(waiting))
    if gone:
        return Verdict("landed", tuple(f"merged: {one.said}" for one in gone) + ("main is green in both repositories",))
    return Verdict("nothing", ("no pull request was open, no branch checked out here is pushed without one, and main is green",))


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


def look(seen: dict[tuple[str, int], PullRequest] | None = None) -> Verdict:
    """One look at GitHub. What it finds open is added to `seen`, and what was seen and is gone is asked after."""
    pulls, alarms = open_pull_requests(), alarm_gate.open_alarms()
    seen = {} if seen is None else seen
    seen.update({pull.key: pull for pull in pulls})
    still = {pull.key for pull in pulls}
    gone = [asked_after(pull) for key, pull in seen.items() if key not in still]
    return verdict(pulls, alarms, main_runs(), settled_pull_requests(alarms, still), without_pull_request(pulls), gone)


def watcher_alive(now: float, mark: Path = MARK) -> bool:
    try:
        written = json.loads(mark.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return False
    return now - float(written.get("at", 0)) < MARK_STALE_AFTER_SECONDS


def stop_decision(kind: str, lines: tuple[str, ...], alive: bool, already_told: bool) -> dict | None:
    """The Stop hook's answer: None lets the session stop."""
    if kind in ("landed", "nothing") or alive or already_told:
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
    last, seen = None, {}
    try:
        while True:
            now = time.time()
            MARK.write_text(json.dumps({"pid": os.getpid(), "at": now}), encoding="utf-8")
            try:
                current = look(seen)
            except Exception as error:  # a failed read is not news; look again
                current = Verdict("waiting", (f"GitHub could not be read: {error}",))
            if current.lines != last:
                print(time.strftime("%H:%M:%S"), current.kind, *current.lines, sep="\n  ", flush=True)
                last = current.lines
            if current.kind == "landed":
                print("LANDED: " + " | ".join(current.lines), flush=True)
                return 0
            if current.kind == "nothing":
                print("NOTHING TO WATCH: " + current.lines[0], flush=True)
                return 4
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
