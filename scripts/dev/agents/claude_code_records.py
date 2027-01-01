"""What Claude Code has recorded on this machine about this project: workflow runs, their agents, and what each spent.

Read only, and it starts nothing. The client keeps its records as JSON lines under `~/.claude/projects/<project>/`:

    <session>.jsonl                                        the conversation, with the call that started each run
    <session>/subagents/agent-<id>.jsonl                   an agent a session started by itself
    <session>/subagents/workflows/<run>/journal.jsonl      a workflow run: what started, and what each agent returned
    <session>/subagents/workflows/<run>/agent-<id>.jsonl   one agent of that run, with the usage of every model call

The form is the client's own and not promised to stay. What is read is kept to what is used, and a line that does
not have the expected form is passed over.
"""
from __future__ import annotations

import json
import os
import re
from collections.abc import Iterator
from dataclasses import dataclass, field
from pathlib import Path

QUIET_SECONDS = 300
"""An unfinished agent whose record has not grown for this long is stopped, not working."""
REFUSED = "You've hit your"
"""How the client says that a model's usage limit was reached."""


@dataclass(frozen=True)
class Usage:
    """Tokens, by the four kinds a model call reports."""

    input: int = 0
    write: int = 0
    read: int = 0
    output: int = 0

    def __add__(self, other: Usage) -> Usage:
        return Usage(self.input + other.input, self.write + other.write, self.read + other.read, self.output + other.output)

    @property
    def spent(self) -> int:
        """New input, cache writes and output: everything but what was read back from the cache."""
        return self.input + self.write + self.output


@dataclass(frozen=True)
class Agent:
    id: str
    stage: str
    """The label it was started with, without the model that a second attempt names."""
    model: str
    state: str
    """`done`, `working`, `refused` at a usage limit, or `stopped`."""
    record: Path
    result: object = None


@dataclass(frozen=True)
class Run:
    id: str
    folder: Path
    agents: tuple[Agent, ...] = ()

    @property
    def conversation(self) -> Path:
        """The record of the session that started it."""
        session = self.folder.parents[2]
        return session.with_name(session.name + ".jsonl")

    @property
    def started(self) -> float:
        return min((agent.record.with_suffix(".meta.json").stat().st_mtime for agent in self.agents
                    if agent.record.with_suffix(".meta.json").exists()), default=(self.folder / "journal.jsonl").stat().st_mtime)

    def state(self) -> str:
        states = {agent.state for agent in self.latest().values()}
        for one in ("working", "refused", "stopped"):
            if one in states:
                return one
        return "done" if states else "stopped"

    def latest(self) -> dict[str, Agent]:
        """One agent for each stage: the one that finished, or else the last one started."""
        chosen: dict[str, Agent] = {}
        for agent in self.agents:
            if agent.stage not in chosen or chosen[agent.stage].state != "done":
                chosen[agent.stage] = agent
        return chosen


def records_folder(root: Path, home: Path | None = None) -> Path:
    """Where the client keeps this project's records."""
    base = home or Path(os.environ.get("CLAUDE_CONFIG_DIR") or Path.home() / ".claude")
    return base / "projects" / re.sub(r"[^A-Za-z0-9]", "-", str(root))


def lines(path: Path, holding: str = "") -> Iterator[dict]:
    """The JSON objects of a record, or only those on a line that holds the given text."""
    with open(path, encoding="utf-8", errors="replace") as record:
        for line in record:
            if holding not in line:
                continue
            try:
                value = json.loads(line)
            except ValueError:
                continue
            if isinstance(value, dict):
                yield value


def spent_by(record: Path) -> tuple[Usage, int]:
    """What the model calls of one record spent, and how many there were. A call written twice is counted once."""
    calls: dict[str, Usage] = {}
    for row in lines(record, '"usage"'):
        message = row.get("message")
        if row.get("type") != "assistant" or not isinstance(message, dict) or not isinstance(message.get("usage"), dict):
            continue
        usage = message["usage"]
        calls[str(message.get("id"))] = Usage(*(int(usage.get(name) or 0) for name in (
            "input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens")))
    return sum(calls.values(), Usage()), len(calls)


def _last_line(path: Path) -> str:
    with open(path, "rb") as record:
        record.seek(0, os.SEEK_END)
        record.seek(max(0, record.tell() - 65536))
        return record.read().rstrip().rsplit(b"\n", 1)[-1].decode("utf-8", "replace")


def read_run(folder: Path, now: float) -> Run:
    journal = list(lines(folder / "journal.jsonl"))
    results = {}
    for row in journal:
        if row.get("type") == "result":
            results.setdefault(row.get("agentId"), row.get("result"))
    agents = []
    for row in journal:
        if row.get("type") != "started":
            continue
        record = folder / f"agent-{row.get('agentId')}.jsonl"
        meta = record.with_suffix(".meta.json")
        model = ""
        if meta.exists():
            model = str(json.loads(meta.read_text(encoding="utf-8")).get("model") or "")
        if row.get("agentId") in results:
            state = "done"
        elif not record.exists():
            state = "stopped"
        elif REFUSED in _last_line(record):
            state = "refused"
        else:
            state = "working" if now - record.stat().st_mtime < QUIET_SECONDS else "stopped"
        stage = re.sub(r" \([A-Za-z0-9.-]+\)$", "", str(row.get("label") or ""))
        agents.append(Agent(str(row.get("agentId")), stage, model, state, record, results.get(row.get("agentId"))))
    return Run(folder.name, folder, tuple(agents))


def runs(root: Path, now: float, home: Path | None = None) -> list[Run]:
    """Every workflow run of this project on this machine, the newest first."""
    journals = records_folder(root, home).glob("*/subagents/workflows/*/journal.jsonl")
    return sorted((read_run(journal.parent, now) for journal in journals), key=lambda run: run.started, reverse=True)


def launched_by(run: Run) -> dict:
    """The input of the call that first started a run: its script or name, and its arguments."""
    calls: dict[str, dict] = {}
    for row in lines(run.conversation):
        message = row.get("message")
        content = message.get("content") if isinstance(message, dict) else None
        for part in content if isinstance(content, list) else []:
            if not isinstance(part, dict):
                continue
            if part.get("type") == "tool_use" and part.get("name") == "Workflow" and isinstance(part.get("input"), dict):
                calls.setdefault(str(part.get("id")), part["input"])
            elif part.get("type") == "tool_result" and part.get("tool_use_id") in calls:
                text = part.get("content")
                if isinstance(text, list):
                    text = "".join(str(piece.get("text", "")) for piece in text if isinstance(piece, dict))
                if f"Run ID: {run.id}" in str(text):
                    return calls[part["tool_use_id"]]
    return {}
