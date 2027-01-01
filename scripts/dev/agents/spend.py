"""What agents have spent, measured from the client's records, and what one like them is likely to spend.

A spend is in weighted tokens: each kind of token counts by its list price against new input (`.ai/limits.toml`). A
record is read on from where it was last read, so that a measurement before a launch or a step costs what is new.
"""
from __future__ import annotations

import json
import os
import re
import time
from datetime import datetime, timedelta
from pathlib import Path

import claude_code_records as records

RECENT = 40
"""A call is written to a record more than once, and its last writing holds. This many calls are kept open for that."""
LEARNED_FROM = 20
"""An estimate looks at this many of the latest agents of a kind, so that a change in how they work soon shows."""


def family(model: str) -> str:
    """`claude-opus-5-6` and `opus` are both opus."""
    found = re.search(r"(?:^claude-)?([a-z]+)", model or "")
    return found.group(1) if found else ""


def weighted(tokens: list[float], weights: dict) -> float:
    return sum(count * weights[kind] for count, kind in zip(tokens, ("input", "write", "read", "output")))


def read_on(record: Path, known: dict, since: float = 0, elsewhere: dict[str, str] | None = None) -> dict:
    """What is known of a record, with what it gained since: tokens by day and model family, calls, and refusals.

    Only calls from `since` on are counted. A conversation continued in a new session begins with a copy of the earlier
    record, so over many records a call already counted `elsewhere` is left out (call to record, added to here).
    """
    size = record.stat().st_size
    if size < known.get("offset", 0):
        known = {}
    known = {"offset": known.get("offset", 0), "calls": known.get("calls", 0), "days": known.get("days", {}),
             "recent": known.get("recent", {}), "refused": known.get("refused", {})}
    with open(record, "rb") as held:
        held.seek(known["offset"])
        gained = held.read()
    whole = gained[:gained.rfind(b"\n") + 1]  # a line still being written is read the next time
    known["offset"] += len(whole)
    refused = records.REFUSED.encode()
    for line in whole.splitlines():
        if b'"usage"' not in line and refused not in line:
            continue
        try:
            row = json.loads(line)
        except ValueError:
            continue
        message = row.get("message") if isinstance(row, dict) else None
        if not isinstance(message, dict) or row.get("type") != "assistant":
            continue
        at = str(row.get("timestamp") or "")
        if message.get("model") == "<synthetic>":
            said = re.search(r"You've hit your ([A-Za-z]+) limit.*?resets ([A-Za-z0-9 ,:]+?)(?: \(|\.|$)", json.dumps(message.get("content"), ensure_ascii=False))
            if said:
                known["refused"][said.group(1).lower()] = [at, said.group(2).strip()]
            continue
        usage = message.get("usage")
        if not isinstance(usage, dict) or not at:
            continue
        when = datetime.fromisoformat(at.replace("Z", "+00:00"))
        if when.timestamp() < since or (elsewhere is not None and elsewhere.setdefault(str(message.get("id")), record.stem) != record.stem):
            continue
        day = when.astimezone().strftime("%Y-%m-%dT%H")
        tokens = [int(usage.get(name) or 0) for name in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens")]
        call, model = str(message.get("id")), family(str(message.get("model") or ""))
        earlier = known["recent"].pop(call, None)
        if earlier:
            _add(known["days"], earlier[0], earlier[1], [-count for count in earlier[2]])
        else:
            known["calls"] += 1
        _add(known["days"], day, model, tokens)
        known["recent"][call] = [day, model, tokens]
        while len(known["recent"]) > RECENT:
            known["recent"].pop(next(iter(known["recent"])))
    return known


def _add(days: dict, day: str, model: str, tokens: list[int]) -> None:
    held = days.setdefault(day, {}).setdefault(model, [0, 0, 0, 0])
    for at, count in enumerate(tokens):
        held[at] += count


def spent(known: dict, weights: dict) -> float:
    return sum(weighted(tokens, weights) for models in known.get("days", {}).values() for tokens in models.values())


# ---- State: what was read before, kept beside the runs and not tracked ---------------

def load(path: Path) -> dict:
    try:
        value = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return value if isinstance(value, dict) else {}


def save(path: Path, value: dict) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    whole = path.with_suffix(f".{os.getpid()}.part")
    whole.write_text(json.dumps(value), encoding="utf-8")
    try:
        os.replace(whole, path)
    except OSError:  # another hook is writing the same file; its writing stands and the next reading catches up
        whole.unlink(missing_ok=True)


# ---- The week --------------------------------------------------------------------------

def week_started(resets: str, now: float) -> float:
    """When the running week began, from a day and time such as `Monday 10:00`."""
    day, _, clock = resets.partition(" ")
    hour, _, minute = clock.partition(":")
    at = datetime.fromtimestamp(now)
    names = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"]
    began = (at - timedelta(days=(at.weekday() - names.index(day.lower())) % 7)).replace(hour=int(hour), minute=int(minute or 0), second=0, microsecond=0)
    return (began if began <= at else began - timedelta(days=7)).timestamp()


def resets_at(said: str, now: float) -> float | None:
    """When a refusal says its limit resets: `Jan 4, 10am`, or `3pm` for the same day."""
    found = re.fullmatch(r"(?:([A-Z][a-z]{2}) (\d{1,2}), )?(\d{1,2})(?::(\d\d))?(am|pm)", said)
    if not found:
        return None
    month, day, hour, minute, half = found.groups()
    at = datetime.fromtimestamp(now)
    hour = int(hour) % 12 + (12 if half == "pm" else 0)
    if month is None:
        when = at.replace(hour=hour, minute=int(minute or 0), second=0, microsecond=0)
        return (when if when > at else when + timedelta(days=1)).timestamp()
    when = datetime(at.year, datetime.strptime(month, "%b").month, int(day), hour, int(minute or 0))
    if when < at - timedelta(days=180):
        when = when.replace(year=at.year + 1)
    return when.timestamp()


def this_week(home: Path, kept: Path, resets: str, now: float) -> tuple[dict[str, list[int]], dict[str, float]]:
    """Tokens by model family since the week began, over every project on this machine, and until when a refused family is out.

    The limits are the account's, so every project counts. What other machines spend is not seen.
    """
    began = week_started(resets, now)
    known = load(kept)
    counted = known.get("counted", {}) if known.get("began") == began else {}
    held_before, fresh = known.get("records", {}) if counted else {}, {}
    changed = [(record.stat().st_mtime, record) for record in (home / "projects").glob("*/**/*.jsonl") if record.name != "journal.jsonl"]
    for _, record in sorted(one for one in changed if one[0] >= began):
        name = record.relative_to(home).as_posix()
        fresh[name] = read_on(record, held_before.get(name, {}), began, counted)
    save(kept, {"began": began, "counted": counted, "records": fresh})
    families: dict[str, list[int]] = {}
    out: dict[str, float] = {}
    for one in fresh.values():
        for models in one["days"].values():
            for model, tokens in models.items():
                held = families.setdefault(model, [0, 0, 0, 0])
                for at, count in enumerate(tokens):
                    held[at] += count
        for model, (at, said) in one["refused"].items():
            when = datetime.fromisoformat(at.replace("Z", "+00:00")).timestamp()
            until = resets_at(said, when)
            if until and until > now:
                out[model] = max(until, out.get(model, 0))
    return families, out


# ---- What one is likely to spend --------------------------------------------------------

def kind_of(agent: records.Agent, agent_type: str) -> str:
    """Agents are compared with their like: the stage of a workflow, or the type of agent a session started."""
    return agent.stage.split(":")[0] if agent_type in ("", "workflow-subagent") else agent_type


def learn(root: Path, kept: Path, now: float, home: Path | None = None, seconds: float = 20) -> dict:
    """What each finished agent of this project spent, by kind. Only agents not seen before are read."""
    known = load(kept)
    until = time.monotonic() + seconds
    folder = records.records_folder(root, home)
    agents = [(run.folder / f"agent-{agent.id}.jsonl", agent.stage.split(":")[0]) for run in records.runs(root, now, home)
              for agent in run.agents if agent.state == "done"]
    for meta in folder.glob("*/subagents/agent-*.meta.json"):
        record = meta.with_name(meta.name.replace(".meta.json", ".jsonl"))
        if record.exists() and now - record.stat().st_mtime > records.QUIET_SECONDS:
            agents.append((record, str(load(meta).get("agentType") or "agent")))
    for record, kind in agents:
        if record.stem in known or time.monotonic() > until:
            continue
        read = read_on(record, {})
        tokens = [0, 0, 0, 0]
        for models in read["days"].values():
            for held in models.values():
                tokens = [a + b for a, b in zip(tokens, held)]
        known[record.stem] = {"kind": kind, "tokens": tokens, "calls": read["calls"], "at": record.stat().st_mtime}
    save(kept, known)
    return known


def likely(kind: str, learned: dict, weights: dict) -> tuple[float, int]:
    """What three in four of the latest agents of a kind stayed under, and how many there were. Too few: every kind together."""
    def latest(wanted) -> list[float]:
        chosen = sorted((one for one in learned.values() if wanted(one)), key=lambda one: -one["at"])[:LEARNED_FROM]
        return sorted(weighted(one["tokens"], weights) for one in chosen)
    alike = latest(lambda one: one["kind"] == kind)
    basis = alike if len(alike) >= 3 else latest(lambda one: True)
    return (basis[min(len(basis) - 1, int(0.75 * len(basis)))], len(alike)) if basis else (0.0, 0)
