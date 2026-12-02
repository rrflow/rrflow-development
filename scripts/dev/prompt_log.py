#!/usr/bin/env python3
"""Keep every owner prompt in `.ai/chats/`, one Markdown file per UTC day.

Two ways in:

- `capture`: run by an editor's prompt hook. It reads the hook's JSON payload on stdin (`prompt`,
  `session_id`), appends the prompt to today's file and prints one line of context for the session.
  It never fails the prompt: any error is printed and the exit code is 0.
- `backfill <transcript.jsonl>...`: reads Claude Code session transcripts and adds every owner
  prompt they hold that the files do not have yet, including messages typed while a turn ran.

`.ai/chats/` is ignored by Git. The prompts stay on this machine unless the owner decides to
publish them; this repository is public.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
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


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("capture", help="read one hook payload on stdin")
    backfill = commands.add_parser("backfill", help="add the owner prompts in session transcripts")
    backfill.add_argument("transcripts", nargs="+", type=Path)
    arguments = parser.parse_args(argv)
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
