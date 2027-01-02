#!/usr/bin/env python3
"""Keep every owner prompt in `.ai/chats/`, one Markdown file per UTC day.

Two ways in:

- `capture`: run by an editor's prompt hook. It reads the hook's JSON payload on stdin (`prompt`,
  `session_id`), appends the prompt to today's file and prints one line of context for the session.
  It never fails the prompt: any error is printed and the exit code is 0.
- `backfill <transcript.jsonl>...`: reads Claude Code session transcripts and adds every owner
  prompt they hold that the files do not have yet, including messages typed while a turn ran.

`.ai/chats/` is ignored by Git. The prompts stay on this machine unless the owner decides to
publish them; this repository is public. So that none gets out in a record, `quoted <file>...` and
the push gate (`alarm_gate.py`) name every added line that repeats a run of an owner prompt's words.
"""

from __future__ import annotations

import argparse
import functools
import hashlib
import json
import re
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CHATS = ROOT / ".ai" / "chats"
RECORDS = "docs/roadmap/*-owner-direction-*.md"
# Messages the harness delivers in the owner's turn that the owner did not write. A subagent's
# report arrives as `<agent-message from="…">`; on 2026-12-02 one was saved as an owner prompt.
NOT_OWNER_TEXT = (
    "<system-reminder", "<command-", "<local-command", "<task-notification", "<user-prompt-submit-hook",
    "<agent-message", "This session is being continued", "Caveat:", "[Request interrupted",
)
HEADER = re.compile(r"^### (\S+) \[(\w+)\] (\w+)$", re.M)
RUN = 8
"""This many of the owner's words in a row, in the same order, are a quotation and not a shared phrase."""


def fingerprint(text: str) -> str:
    return hashlib.sha256(" ".join(text.split()).encode("utf-8")).hexdigest()[:16]


def owner_text(text: str) -> str | None:
    """The owner's words in one transcript message, or None when the message is not theirs."""
    text = re.sub(r"<system-reminder>.*?</system-reminder>", "", text, flags=re.S).strip()
    if not text or text.startswith(NOT_OWNER_TEXT):
        return None
    return text


def entries_from_transcript(lines) -> list[tuple[str, str, str]]:
    """`(timestamp, session, text)` for each owner prompt in a transcript, in file order."""
    entries = []
    for line in lines:
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        session = str(record.get("sessionId", ""))[:8]
        stamp = record.get("timestamp", "")
        if record.get("type") == "queue-operation" and record.get("operation") == "enqueue":
            content = record.get("content")
            texts = [content] if isinstance(content, str) else []
        elif record.get("type") == "user" and not record.get("isMeta") and not record.get("isCompactSummary"):
            content = (record.get("message") or {}).get("content")
            if isinstance(content, list) and any(isinstance(part, dict) and part.get("type") == "tool_result"
                                                 for part in content):
                continue
            texts = [content] if isinstance(content, str) else [
                part.get("text", "") for part in content or [] if isinstance(part, dict) and part.get("type") == "text"]
        else:
            continue
        for text in texts:
            text = owner_text(text)
            if text and stamp:
                entries.append((stamp, session, text))
    return entries


def render(stamp: str, session: str, text: str) -> str:
    return f"### {stamp} [{session or 'unknown'}] {fingerprint(text)}\n\n{text.rstrip()}\n\n"


def known(path: Path) -> set[str]:
    if not path.is_file():
        return set()
    return {match.group(3) for match in HEADER.finditer(path.read_text(encoding="utf-8"))}


def day_file(stamp: str) -> Path:
    return CHATS / f"{stamp[:10]}.md"


def add(entries: list[tuple[str, str, str]]) -> int:
    """Append the entries not yet in their day's file; the same words in one day are kept once."""
    added = 0
    seen: dict[Path, set[str]] = {}
    for stamp, session, text in sorted(entries):
        path = day_file(stamp)
        have = seen.setdefault(path, known(path))
        mark = fingerprint(text)
        if mark in have:
            continue
        path.parent.mkdir(parents=True, exist_ok=True)
        if not path.exists():
            path.write_text(f"# Owner prompts, {stamp[:10]} (UTC)\n\n", encoding="utf-8", newline="\n")
        with path.open("a", encoding="utf-8", newline="\n") as target:
            target.write(render(stamp, session, text))
        have.add(mark)
        added += 1
    return added


def capture(stream) -> int:
    """`stream` is binary: the hook payload is UTF-8 JSON whatever the console's code page."""
    try:
        payload = json.load(stream)
        text = owner_text(str(payload.get("prompt", "")))
        if text is None:
            return 0
        stamp = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.%f")[:-3] + "Z"
        add([(stamp, str(payload.get("session_id", ""))[:8], text)])
        print(f"Owner prompt saved to .ai/chats/{stamp[:10]}.md. If it states a durable direction, record it in "
              f"the current {RECORDS} record and correct any record it contradicts before the turn ends.")
    except Exception as error:  # a hook must never block the owner's prompt
        print(f"prompt-log: not saved: {error}")
    return 0


def words(text: str) -> list[str]:
    """A text's words. A path or an address is not one of them: naming a file is not quoting whoever named it before."""
    return re.findall(r"[a-z0-9]+", re.sub(r"\S*[/\\]\S*", " ", text).lower().replace("'", "").replace("\u2019", ""))


def owner_runs(chats: Path = CHATS) -> set[int]:
    """Every run of `RUN` words in the saved prompts, as hashes."""
    runs: set[int] = set()
    for path in chats.glob("*.md"):
        for prompt in HEADER.split(path.read_text(encoding="utf-8"))[4::4]:
            said = words(prompt)
            runs.update(hash(tuple(said[at:at + RUN])) for at in range(len(said) - RUN + 1))
    return runs


@functools.lru_cache(maxsize=4)
def published(base: str, checkout: Path) -> str:
    """The words of every text file of a revision, one space apart. Read once: a search of the tree for each run took an hour."""
    text = subprocess.run(["git", "grep", "-Ih", "", base], cwd=checkout, capture_output=True, check=True).stdout
    return f" {' '.join(words(text.decode('utf-8', 'replace')))} "


def tracked(run: tuple[str, ...], base: str, checkout: Path = ROOT) -> bool:
    """Whether the base revision already holds a run of words: a prompt often pastes a path, or a session's own words."""
    return f" {' '.join(run)} " in published(base, checkout)


def quoted(lines: list[str], runs: set[int], already=lambda run: False) -> list[str]:
    """The lines in which a run of an owner prompt's words begins, unless it is `already` public. A run may cross a line's end."""
    said = [(word, number) for number, line in enumerate(lines) for word in words(line)]
    found: list[str] = []
    for at in range(len(said) - RUN + 1):
        run = tuple(word for word, _ in said[at:at + RUN])
        if hash(run) in runs and lines[said[at][1]] not in found and not already(run):
            found.append(lines[said[at][1]])
    return found


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture", help="read one hook payload on stdin")
    backfill = commands.add_parser("backfill", help="add the owner prompts in session transcripts")
    backfill.add_argument("transcripts", nargs="+", type=Path)
    commands.add_parser("quoted", help="name the lines that repeat an owner prompt").add_argument("files", nargs="+", type=Path)
    arguments = parser.parse_args(argv)
    if arguments.command == "quoted":
        # A line may hold any character, and Windows gives Python's output the ANSI code page.
        sys.stdout.reconfigure(encoding="utf-8")
        runs, count = owner_runs(), 0
        for file in arguments.files:
            for line in quoted(file.read_text(encoding="utf-8").splitlines(), runs, lambda run: tracked(run, "development/main")):
                print(f"{file}: {line.strip()[:160]}")
                count += 1
        print(f"prompt-log: {count} lines repeat an owner prompt" if count else "prompt-log: no owner prompt is quoted")
        return 1 if count else 0
    if arguments.command == "capture":
        # Windows gives Python's text stdin the ANSI code page, which turned "—" into "â€”".
        return capture(sys.stdin.buffer)
    total = 0
    for transcript in arguments.transcripts:
        with transcript.open(encoding="utf-8") as source:
            total += add(entries_from_transcript(source))
    print(f"prompt-log: added {total} prompts to {CHATS.relative_to(ROOT).as_posix()}/")
    return 0


if __name__ == "__main__":
    sys.exit(main())
