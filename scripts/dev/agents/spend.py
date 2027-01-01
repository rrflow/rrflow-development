"""What agents have spent, measured from the client's records, and what one like them is likely to spend.

A spend is in US dollars at list price (`.ai/limits.toml`): the one measure that weighs every model and every kind of
token as their provider does. It is not a bill, a subscription is not charged by the token. A record is read on from
where it was last read, so that a measurement before a launch or a step costs what is new.
"""
from __future__ import annotations

import json
import os
import re
import time
from dataclasses import dataclass
from datetime import datetime, timedelta
from pathlib import Path

import claude_code_records as records

RECENT = 40
"""A call is written to a record more than once, and its last writing holds. This many calls are kept open for that."""
LEARNED_FROM = 20
"""An estimate looks at this many of the latest agents of a kind, so that a change in how they work soon shows."""
APART = 5
"""Two reports of the client this many percent apart say what one percent is worth. Nearer, its rounding says more."""


def family(model: str) -> str:
    """`claude-opus-5-6` and `opus` are both opus."""
    found = re.search(r"(?:^claude-)?([a-z]+)", model or "")
    return found.group(1) if found else ""


def dollars(families: dict[str, list[int]], prices: dict) -> float:
    """What tokens cost at list price, by model family. A family without a price counts at the dearest, never as nothing."""
    dearest = max(prices.values(), key=lambda price: price["output"])
    return sum(count * prices.get(name, dearest)[kind] for name, tokens in families.items() for count, kind in zip(tokens, records.KINDS)) / 1e6


def total(many: list[dict[str, list[int]]]) -> dict[str, list[int]]:
    """Tokens by model family, added up."""
    whole: dict[str, list[int]] = {}
    for families in many:
        for name, tokens in families.items():
            whole[name] = [a + b for a, b in zip(whole.get(name, [0] * len(records.KINDS)), tokens)]
    return whole


def read_on(record: Path, known: dict, since: float = 0, elsewhere: dict[str, str] | None = None) -> dict:
    """What is known of a record, with what it gained since: tokens by model family, calls, and refusals.

    Only calls from `since` on are counted. A conversation continued in a new session begins with a copy of the earlier
    record, so over many records a call already counted `elsewhere` is left out (call to record, added to here).
    """
    size = record.stat().st_size
    if size < known.get("offset", 0) or known.get("kinds") != list(records.KINDS):
        known = {}  # another record, or what was kept of it was kept in another form: it is read from its start
    known = {"kinds": list(records.KINDS), "offset": known.get("offset", 0), "calls": known.get("calls", 0),
             "families": known.get("families", {}), "recent": known.get("recent", {}), "refused": known.get("refused", {})}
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
        when = datetime.fromisoformat(at.replace("Z", "+00:00")).timestamp()
        if when < since or (elsewhere is not None and elsewhere.setdefault(str(message.get("id")), record.stem) != record.stem):
            continue
        call, model, tokens = str(message.get("id")), family(str(message.get("model") or "")), records.tokens(usage)
        earlier = known["recent"].pop(call, None)
        if earlier:
            known["families"] = total([known["families"], {earlier[0]: [-count for count in earlier[1]]}])
        else:
            known["calls"] += 1
        known["families"] = total([known["families"], {model: tokens}])
        known["recent"][call] = [model, tokens]
        while len(known["recent"]) > RECENT:
            known["recent"].pop(next(iter(known["recent"])))
    return known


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

@dataclass(frozen=True)
class Week:
    """What was used since the week began, over every project on this machine."""

    tokens: dict[str, dict[str, list[int]]]
    """By where it was used, in `conversations` or by `agents`, and by model family."""
    calls: dict[str, int]
    out: dict[str, float]
    """The families that were refused, and until when each is out."""

    def families(self) -> dict[str, list[int]]:
        return total(list(self.tokens.values()))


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


def this_week(home: Path, kept: Path, resets: str, now: float) -> Week:
    """What every project on this machine used since the week began.

    The limits are the account's, so every project counts. What other machines spend is not seen.
    """
    began = week_started(resets, now)
    known = load(kept)
    same = known.get("began") == began and known.get("kinds") == list(records.KINDS)
    counted, before, fresh = (known.get("counted", {}), known.get("records", {}), {}) if same else ({}, {}, {})
    changed = [(record.stat().st_mtime, record) for record in (home / "projects").glob("*/**/*.jsonl") if record.name != "journal.jsonl"]
    for _, record in sorted(one for one in changed if one[0] >= began):
        name = record.relative_to(home).as_posix()
        fresh[name] = read_on(record, before.get(name, {}), began, counted)
    save(kept, {"began": began, "kinds": list(records.KINDS), "counted": counted, "records": fresh})
    places = {"conversations": [one for name, one in fresh.items() if "/subagents/" not in name],
              "agents": [one for name, one in fresh.items() if "/subagents/" in name]}
    out: dict[str, float] = {}
    for one in fresh.values():
        for model, (at, said) in one["refused"].items():
            until = resets_at(said, datetime.fromisoformat(at.replace("Z", "+00:00")).timestamp())
            if until and until > now:
                out[model] = max(until, out.get(model, 0))
    return Week({place: total([one["families"] for one in many]) for place, many in places.items()},
                {place: sum(one["calls"] for one in many) for place, many in places.items()}, out)


def percent_worth(used: float, spent: float, reports: list[dict]) -> float | None:
    """What one percent of the client's week is worth, or nothing while too little of it is used to tell.

    From the first and the last of this week's reports, which leaves out what was used where this machine cannot see
    it before the first; from the whole week when those are too near each other.
    """
    if reports and used - reports[0]["used"] >= APART:
        return (spent - reports[0]["spent"]) / (used - reports[0]["used"])
    return spent / used if used >= APART else None


# ---- What one is likely to spend --------------------------------------------------------

def learn(root: Path, kept: Path, now: float, home: Path | None = None, seconds: float = 20) -> dict:
    """What each finished agent of this project used, by kind: the stage of a workflow, or the type of agent a session
    started. Only agents not seen before are read."""
    held = load(kept)
    known = held.get("agents", {}) if held.get("kinds") == list(records.KINDS) else {}
    until = time.monotonic() + seconds
    folder = records.records_folder(root, home)
    agents = [(run.folder / f"agent-{agent.id}.jsonl", agent.stage.split(":")[0]) for run in records.runs(root, now, home)
              for agent in run.agents if agent.state == "done"]
    for meta in folder.glob("*/subagents/agent-*.meta.json"):
        record = meta.with_name(meta.name.replace(".meta.json", ".jsonl"))
        if record.exists() and now - record.stat().st_mtime > records.QUIET_SECONDS:
            agents.append((record, str(load(meta).get("agentType") or "agent")))
    # The newest first, so that what there was no time to read is the oldest.
    for record, kind in sorted((one for one in agents if one[0].stem not in known), key=lambda one: -one[0].stat().st_mtime):
        if time.monotonic() > until:
            break
        read = read_on(record, {})
        known[record.stem] = {"kind": kind, "families": read["families"], "calls": read["calls"], "at": record.stat().st_mtime}
    save(kept, {"kinds": list(records.KINDS), "agents": known})
    return known


def likely(kind: str, name: str, learned: dict, prices: dict) -> float:
    """What three in four of the latest like agents stayed under: the same kind on the same model family, with too few
    of those the same kind on any, and with too few of those every kind together. Their tokens count at the price of
    the family that is asked for."""
    costs: list[float] = []
    for alike in (lambda one: one["kind"] == kind and name in one["families"], lambda one: one["kind"] == kind, lambda one: True):
        latest = sorted((one for one in learned.values() if alike(one)), key=lambda one: -one["at"])[:LEARNED_FROM]
        costs = sorted(dollars({name: [sum(kind) for kind in zip(*one["families"].values())]}, prices) for one in latest)
        if len(costs) >= 3:
            break
    return costs[min(len(costs) - 1, int(0.75 * len(costs)))] if costs else 0.0
