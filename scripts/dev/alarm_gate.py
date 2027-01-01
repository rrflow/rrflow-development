#!/usr/bin/env python3
"""Hold an AI session to what is open: an alarm is shown to the owner, and nothing is pushed past it.

Run by the editor's hooks, with the hook's JSON payload on stdin:

- `prompt` on every owner prompt, `session` at session start. Reads the open `merge-blocked` and
  `Main is red` issues of both repositories. When there is one it is shown to the owner in the
  session and given to the session as context. When there is none it prints nothing.
- `gate`: before every shell command. A command that pushes, opens a pull request or queues one
  for merge is refused while any of these holds:
    1. an alarm is open, unless the command works on the alarmed pull request's own branch;
    2. the checkout has changes that are not committed;
    3. the lines the branch adds to code carry a marker of unfinished work;
    4. a line the branch adds repeats an owner prompt: the repository is public (`prompt_log.py`).
  Any other command is let through untouched. If the alarms cannot be read, a push is refused:
  the gate does not guess.

The gate is a hook on this machine, so it holds a session that runs here. It is not the
repository's own gate, which is the pull-request check in `docs/operations/ci.md`.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from dataclasses import dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import prompt_log  # noqa: E402

ROOT = Path(__file__).resolve().parents[2]
REPOSITORIES = ("rrflow/rrflow-development", "rrflow/connectome-development")
# (checkout, the branch every change is measured against)
CHECKOUTS = ((ROOT, "development/main"), (ROOT / "connectome", "origin/main"))
CODE = (".rs", ".py", ".ts", ".tsx", ".js", ".mjs", ".go", ".toml", ".yml")
# Written in two parts so that this file's own added lines do not match.
UNFINISHED = tuple(
    re.compile(pattern)
    for pattern in (
        r"\bto" + r"do!\s*\(",
        r"\bunimple" + r"mented!\s*\(",
        r"\bTO" + r"DO\b",
        r"\bFIX" + r"ME\b",
        r"\bXX" + r"X\b",
        r"not yet imple" + r"mented",
    )
)
# `push` as git's own subcommand, after any of git's global options; not the word in a message.
PUSHING = re.compile(r"\bgit(\s+-[cC]\s+\S+|\s+--[a-z-]+(=\S+)?)*\s+push\b|\bgh\s+pr\s+(create|merge)\b")
ALARM_PULL_REQUEST = re.compile(r"PR #(\d+)")


@dataclass(frozen=True)
class Alarm:
    repository: str
    number: int
    title: str
    url: str
    # The branch of the pull request the alarm is about, when it names one.
    branch: str | None


def run(arguments: list[str], cwd: Path | None = None) -> str:
    completed = subprocess.run(arguments, cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=20)
    if completed.returncode != 0:
        raise RuntimeError(completed.stderr.strip() or f"{arguments[0]} exited {completed.returncode}")
    return completed.stdout


def open_alarms(call=run) -> list[Alarm]:
    """Every open alarm of both repositories. Raises when one cannot be read."""
    alarms = []
    for repository in REPOSITORIES:
        listed = json.loads(call(["gh", "issue", "list", "--repo", repository, "--state", "open",
                                  "--limit", "50", "--json", "number,title,url,labels"]))
        for issue in listed:
            labels = {label["name"] for label in issue.get("labels", [])}
            if "merge-blocked" not in labels and not issue["title"].startswith("Main is red"):
                continue
            branch = None
            named = ALARM_PULL_REQUEST.search(issue["title"])
            if named:
                branch = json.loads(call(["gh", "pr", "view", named.group(1), "--repo", repository,
                                          "--json", "headRefName"]))["headRefName"]
            alarms.append(Alarm(repository, issue["number"], issue["title"], issue["url"], branch))
    return alarms


def describe(alarms: list[Alarm]) -> str:
    lines = [f"MERGE ALARM OPEN ({len(alarms)}). Nothing else is pushed until it is repaired."]
    lines += [f"- {alarm.title}: {alarm.url}" + (f" (branch {alarm.branch})" if alarm.branch else "")
              for alarm in alarms]
    return "\n".join(lines)


def prompt_output(alarms: list[Alarm], event: str = "UserPromptSubmit") -> dict | None:
    """What the prompt hook prints: the alarm, to the owner and to the session; nothing when clear."""
    if not alarms:
        return None
    return shown(describe(alarms), event)


def shown(text: str, event: str) -> dict:
    """A message for the owner's screen that the session receives too."""
    return {"systemMessage": text, "hookSpecificOutput": {"hookEventName": event, "additionalContext": text}}


def is_pushing(command: str) -> bool:
    return bool(PUSHING.search(command))


def unfinished_lines(diff: str) -> list[str]:
    """Added lines of code files that carry a marker of unfinished work, as `path: line`."""
    found, path = [], None
    for line in diff.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("+") and not line.startswith("+++") and path and path.endswith(CODE):
            if any(marker.search(line) for marker in UNFINISHED):
                found.append(f"{path}: {line[1:].strip()[:120]}")
    return found


def quoted_lines(diff: str, runs: set[int], already=lambda run: False) -> list[str]:
    """Added lines of any file that repeat an owner prompt and are not `already` public, as `path: line`."""
    added: dict[str, list[str]] = {}
    path = None
    for line in diff.splitlines():
        if line.startswith("+++ "):
            path = line[6:] if line.startswith("+++ b/") else None
        elif line.startswith("+") and not line.startswith("+++") and path:
            added.setdefault(path, []).append(line[1:])
    return [f"{name}: {line.strip()[:120]}" for name, lines in added.items() for line in prompt_log.quoted(lines, runs, already)]


def refusal(command: str, alarms: list[Alarm], branches: list[str], dirty: list[str],
            unfinished: list[str], quoted: list[str] = ()) -> str | None:
    """Why this pushing command is refused, or None when it may run."""
    blocking = [alarm for alarm in alarms
                if not (alarm.branch and (alarm.branch in command or alarm.branch in branches))]
    if blocking:
        return describe(blocking) + "\nRepair the alarm on its own branch first."
    if dirty:
        return ("The checkout has changes that are not committed, so the work is not finished:\n"
                + "\n".join(f"- {entry}" for entry in dirty[:20]))
    if unfinished:
        return ("The branch adds code marked as unfinished. Finish it before it is pushed:\n"
                + "\n".join(f"- {entry}" for entry in unfinished[:20]))
    if quoted:
        return ("The branch adds lines that repeat an owner prompt. Say what is required in engineering terms instead:\n"
                + "\n".join(f"- {entry}" for entry in quoted[:20]))
    return None


def checkout_state() -> tuple[list[str], list[str], list[str], list[str]]:
    """Current branches, uncommitted paths, and added lines that are unfinished or quote the owner, over both checkouts."""
    branches, dirty, unfinished, quoted = [], [], [], []
    runs = prompt_log.owner_runs()
    for checkout, base in CHECKOUTS:
        if not (checkout / ".git").exists():
            continue
        branches.append(run(["git", "branch", "--show-current"], cwd=checkout).strip())
        status = run(["git", "status", "--porcelain", "--untracked-files=no"], cwd=checkout)
        dirty += [f"{checkout.name}: {entry.strip()}" for entry in status.splitlines() if entry.strip()]
        diff = run(["git", "diff", f"{base}...HEAD"], cwd=checkout)
        unfinished += unfinished_lines(diff)
        quoted += quoted_lines(diff, runs, lambda run: prompt_log.tracked(run, base, checkout))
    return branches, dirty, unfinished, quoted


def gate_output(payload: dict) -> dict | None:
    command = str(payload.get("tool_input", {}).get("command", ""))
    if payload.get("tool_name") not in ("Bash", "PowerShell") or not is_pushing(command):
        return None
    try:
        reason = refusal(command, open_alarms(), *checkout_state())
    except Exception as error:  # the gate refuses what it cannot check
        reason = f"The alarm gate could not check this push, so it is refused: {error}"
    if reason is None:
        return None
    return {
        "systemMessage": f"Push refused by the alarm gate.\n{reason}",
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "permissionDecision": "deny",
            "permissionDecisionReason": reason,
        },
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("mode", choices=("prompt", "session", "gate"))
    mode = parser.parse_args(argv).mode
    try:
        payload = json.loads(sys.stdin.read() or "{}")
    except json.JSONDecodeError:
        payload = {}
    if mode == "gate":
        output = gate_output(payload)
    else:
        event = "SessionStart" if mode == "session" else "UserPromptSubmit"
        try:
            output = prompt_output(open_alarms(), event)
        except Exception as error:
            output = shown(f"The merge alarms could not be read: {error}", event)
    if output is not None:
        print(json.dumps(output))
    return 0


if __name__ == "__main__":
    sys.exit(main())
