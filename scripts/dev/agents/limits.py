#!/usr/bin/env python3
"""Hold what AI agents spend to this project's limits, before it is spent.

Run by the client's hooks, with the hook's JSON payload on stdin:

- `launch`: before a session starts a workflow or an agent. Finds what would start, without starting it, and what it is
  likely to spend, from what like agents spent before. It is refused when:
    1. a resume can run finished agents again: on resume the client runs every agent after the first changed one;
    2. it is over the limits for one launch: agents, spend, launches in a minute;
    3. its model family is out until a reset, or its week's allowance would not hold it;
    4. the client reports a usage window as nearly full, or it would be with this launch and with what the launches
       under way have yet to spend;
    5. the brake that holds its agents has just been failing.
  A launch that is admitted is written down with what it was admitted for. What cannot be checked is refused.
- `started`: after a workflow or an agent was started. Ties it to what it was admitted for.
- `step`: before each call an agent makes. Counts its steps and what it and its run have spent. Over a limit, or when it
  goes in circles, its call is refused and it is told to finish with what it has; if it goes on, it is stopped.
- `line`: the client's status line. Keeps what the client reports about its usage windows, and prints one line.

And by hand:

    python scripts/dev/agents/limits.py status         what was spent, this week and by run, against the limits
    python scripts/dev/agents/limits.py allow REASON   the owner lets the next launch through, once, within ten minutes

The limits and the prices are data: `.ai/limits.toml`. The estimates are learned from the client's records (`spend.py`),
and what one percent of the week is worth from the client's own reports, so a new model or a cheaper way of working
changes them without a change here.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import sys
import time
import tomllib
from collections import Counter
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import claude_code_records as records  # noqa: E402
import spend  # noqa: E402

ROOT = HERE.parents[2]
HOME = Path(os.environ.get("CLAUDE_CONFIG_DIR") or Path.home() / ".claude")
LIMITS = ROOT / ".ai" / "limits.toml"
STATE = Path(os.environ.get("AGENT_LIMITS_STATE") or ROOT / ".ai" / "runs" / "limits")
ALLOWED_FOR = 600
BRAKE_WATCHED = 600
"""The brake is taken as broken when it failed three times in this many seconds."""
NOT_SEEN_FOR = 600
"""A launch whose start was never written down holds what it was admitted for this many seconds, and no longer."""
FINISHING = {"StructuredOutput", "SubagentHandback"}
"""The calls with which an agent hands in what it has. They are never refused."""
SAID_ABOUT = {"description", "timeout", "run_in_background"}
"""What an agent says about a call, not what the call does. An agent that repeats itself often words these anew."""
CIRCLE = 3
"""The longest circle that is looked for: this many calls, one after another, again and again."""


class Refused(Exception):
    """Why a launch may not start."""


def money(amount: float) -> str:
    return f"${amount:,.0f}" if amount >= 100 else f"${amount:.2f}"


def clock(at: float) -> str:
    return f"{datetime.fromtimestamp(at):%a %b %d %H:%M}"


class Ledger:
    """What was admitted, started, refused, allowed, braked and observed, one line each, in the order it happened."""

    def __init__(self, path: Path):
        self.path = path

    def entries(self) -> list[dict]:
        return list(records.lines(self.path)) if self.path.exists() else []

    def write(self, event: str, **what) -> None:
        self.path.parent.mkdir(parents=True, exist_ok=True)
        with open(self.path, "a", encoding="utf-8") as held:
            held.write(json.dumps({"at": time.time(), "event": event, **what}, ensure_ascii=False) + "\n")


def read_limits(path: Path) -> dict:
    """The limits, stamped with what they were read from, so that a decision can be traced to them."""
    text = path.read_bytes()
    return {**tomllib.loads(text.decode()), "stamp": hashlib.sha256(text).hexdigest()[:10]}


def failures(entries: list[dict], since: float, command: str | None = None) -> list[dict]:
    """When this program itself failed: what it should have counted or held went uncounted."""
    return [one for one in entries if one["event"] == "failed" and one["at"] >= since and command in (None, one.get("command"))]


# ---- Before a launch -------------------------------------------------------------------

def script_of(given: dict, root: Path) -> str | None:
    if given.get("script"):
        return given["script"]
    path = Path(given["scriptPath"]) if given.get("scriptPath") else root / ".claude" / "workflows" / f"{given.get('name')}.js"
    path = path if path.is_absolute() else root / path
    return path.read_text(encoding="utf-8") if path.is_file() else None


def planned(tool: str, given: dict, session: str, root: Path) -> list[dict]:
    """The agents a launch would start, each with its kind and model family."""
    if tool == "Agent":
        kind = given.get("subagent_type") or "general-purpose"
        return [{"kind": kind, "family": spend.family(given.get("model") or "") or session}]
    script = script_of(given, root)
    if script is None:
        raise Refused(f"no script was found for the workflow {given.get('name') or given.get('scriptPath')!r}, so what it would start is not known")
    asked = json.dumps({"script": script, "args": given.get("args"), "root": str(root)})
    ran = subprocess.run(["node", str(HERE / "workflow_plan.mjs")], input=asked, capture_output=True, text=True, encoding="utf-8", timeout=15)
    if ran.returncode != 0:
        raise Refused(f"what the workflow would start could not be found: {ran.stderr.strip().splitlines()[-1:] or 'node failed'}")
    plan = json.loads(ran.stdout)
    if plan["stopped"]:
        raise Refused(f"what the workflow would start could not be found: {plan['stopped']}")
    return [{"kind": one["label"].split(":")[0], "family": spend.family(one["model"]) or session} for one in plan["agents"]]


def run_again(given: dict, runs: list[records.Run], limits: dict) -> None:
    """Refuse a resume that can run finished work again."""
    if not given.get("resumeFromRunId"):
        return
    run = next((one for one in runs if one.id == given["resumeFromRunId"]), None)
    if run is None:
        return
    finished = [agent for agent in run.latest().values() if agent.state == "done"]
    unfinished = [agent for agent in run.latest().values() if agent.state != "done"]
    if not finished or not unfinished:
        return
    again = sum(spend.dollars(spend.read_on(agent.record, {})["families"], limits["prices"]) for agent in finished if agent.record.exists())
    if again > limits["launch"]["again"]:
        raise Refused(f"{len(finished)} agents of {run.id} finished, for {money(again)} at list price, and {len(unfinished)} did not. A resume runs every agent after the first "
                      f"changed one again, finished or not. Keep what finished: python scripts/dev/agents/workflows.py complete {run.id}")


def spent_in(state: Path, run: str, but: str | None = None) -> float:
    """What the agents of a run, or an agent a session started, had spent at their last step."""
    return sum(spend.load(one).get("spent", 0) for one in (*state.glob(f"{run}.*.json"), *state.glob(f"session.{run}.json"))
               if but is None or one.name.split(".")[1] != but)


def has_ended(run: str | None, admitted: float, now: float) -> bool:
    """Whether what a launch started has ended, by the client's records."""
    if run is None:
        return now - admitted > NOT_SEEN_FOR
    if now - admitted < 60:
        return False  # its first agent may not be recorded yet
    folder = records.records_folder(ROOT, HOME)
    if run.startswith("wf_"):
        journal = next(folder.glob(f"*/subagents/workflows/{run}/journal.jsonl"), None)
        return journal is None or records.read_run(journal.parent, now).state() != "working"
    record = next(folder.glob(f"*/subagents/agent-{run}.jsonl"), None)
    return record is None or now - record.stat().st_mtime > records.QUIET_SECONDS


def still_to_spend(entries: list[dict], state: Path, now: float, ended=has_ended) -> dict[str, float]:
    """What the launches under way were admitted for and have not spent yet, by model family.

    No record shows it, so without this two launches close together would each be given the same room.
    """
    begun = {one.get("call"): one for one in entries if one["event"] == "started"}
    held: dict[str, float] = {}
    for one in entries:
        if one["event"] != "admitted" or not one.get("dollars") or now - one["at"] > 86400:
            continue
        start = begun.get(one.get("call"), {})
        if start.get("ended") or ended(start.get("run"), one["at"], now):
            continue
        left = max(0.0, 1 - (spent_in(state, start["run"]) if start else 0) / one["dollars"])
        for name, amount in one["families"].items():
            held[name] = held.get(name, 0) + amount * left
    return held


def cost_of(plan: list[dict], learned: dict, prices: dict) -> dict[str, float]:
    """What the agents of a plan are likely to spend, by model family."""
    by_family: dict[str, float] = {}
    for one in plan:
        by_family[one["family"]] = by_family.get(one["family"], 0) + spend.likely(one["kind"], one["family"], learned, prices)
    return by_family


def admitted(plan: list[dict], by_family: dict[str, float], waiting: dict[str, float] | None = None, after: float | None = None) -> dict:
    """What is written down of a launch that may start."""
    return {"agents": len(plan), "dollars": round(sum(by_family.values()), 2), "families": {name: round(amount, 2) for name, amount in by_family.items()},
            "waiting": waiting or {}, "week_after": after and round(after, 1)}


def admit(plan: list[dict], limits: dict, learned: dict, week: spend.Week, held: dict[str, float], entries: list[dict], client: dict, now: float) -> dict:
    """What a launch is admitted for, or `Refused`. `held` is what the launches under way have yet to spend."""
    launch, prices = limits["launch"], limits["prices"]
    windows = client.get("rate_limits") or {}
    for window, most in limits["client"].items():
        report = windows.get(window) or {}
        used, resets = report.get("used_percentage"), report.get("resets_at") or 0
        if used is not None and resets > now and used >= most:
            raise Refused(f"the client reports {used:.0f}% of its {window.replace('_', '-')} window used; no launch from {most}% on, until {clock(resets)}")
    failed = failures(entries, now - BRAKE_WATCHED, "step")
    if len(failed) >= 3:
        raise Refused(f"the brake failed {len(failed)} times in the last ten minutes, last with {failed[-1].get('why')}; until it works nothing would hold the agents of this launch")
    recent = [one for one in entries if one["event"] == "admitted" and now - one["at"] < 60]
    if len(recent) >= launch["a_minute"]:
        raise Refused(f"{len(recent)} launches in the last minute; the limit is {launch['a_minute']}")
    if len(plan) > launch["agents"]:
        raise Refused(f"it would start {len(plan)} agents; the limit for one launch is {launch['agents']}")
    by_family = cost_of(plan, learned, prices)
    likely, coming = sum(by_family.values()), sum(held.values())
    if likely > launch["spend"]:
        raise Refused(f"its {len(plan)} agents are likely to spend {money(likely)} at list price; the limit for one launch is {money(launch['spend'])}")
    under_way = f", launches under way have yet to spend about {money(coming)}" if coming >= 0.01 else ""
    report, after = windows.get("seven_day") or {}, None
    used, most = report.get("used_percentage") or 0, limits["client"]["seven_day"]
    worth = spend.percent_worth(used, spend.dollars(week.families(), prices), reports_of(entries, limits, now))
    if worth and (report.get("resets_at") or 0) > now:
        after = used + (coming + likely) / worth
        if after > most:
            raise Refused(f"the client reports {used:.0f}% of the week used{under_way}, and this launch is likely to take {money(likely)}, which makes it {after:.0f}%; the limit is {most}%")
    waiting = {name: until for name, until in week.out.items() if name in by_family}
    if waiting and set(by_family) <= set(waiting):
        name, until = next(iter(waiting.items()))
        raise Refused(f"{name} is out until {clock(until)}, and every agent of this launch asks for it")
    allowance, keep = limits["week"].get("allowance", {}), limits["week"]["keep"]
    for name, amount in by_family.items():
        if name in allowance and name not in waiting:
            spent = spend.dollars({name: week.families().get(name, [])}, prices)
            if amount > allowance[name] * (1 - keep) - spent - held.get(name, 0):
                raise Refused(f"{name} has used {money(spent)} of about {money(allowance[name])} this week{under_way}; this launch is likely to take {money(amount)}, "
                              f"and {keep:.0%} is kept for the conversation itself")
    return admitted(plan, by_family, waiting, after)


def launch(payload: dict, limits: dict, ledger: Ledger, now: float) -> dict:
    """Decide on a launch: the hook's answer."""
    tool, given = payload["tool_name"], payload.get("tool_input") or {}
    entries = ledger.entries()
    what = str(given.get("name") or given.get("description") or given.get("scriptPath") or "a workflow")
    pass_held = next((one for one in reversed(entries) if one["event"] in ("allowed", "passed")), None)
    passed = bool(pass_held) and pass_held["event"] == "allowed" and now - pass_held["at"] < ALLOWED_FOR
    runs = records.runs(ROOT, now, HOME) if given.get("resumeFromRunId") else []
    try:
        plan = planned(tool, given, session_family(Path(payload.get("transcript_path") or "")), ROOT)
        learned = spend.learn(ROOT, STATE / "history.json", now, HOME, seconds=15)
        week = spend.this_week(HOME, STATE / "week.json", limits["week"]["resets"], now)
        try:
            run_again(given, runs, limits)
            held = admit(plan, limits, learned, week, still_to_spend(entries, STATE, now), entries, spend.load(STATE / "client.json"), now)
        except Refused as refused:
            if not passed:
                raise
            ledger.write("passed", what=what, over=str(refused))
            held = admitted(plan, cost_of(plan, learned, limits["prices"]))
    except Refused as refused:
        ledger.write("refused", what=what, why=str(refused), call=payload.get("tool_use_id"), limits=limits["stamp"])
        return deny(f"{refused}.\nOnly the owner lifts this, for the next launch: ! python scripts/dev/agents/limits.py allow <reason>", f"Launch refused: {refused}.")
    ledger.write("admitted", what=what, call=payload.get("tool_use_id"), session=payload.get("session_id"), limits=limits["stamp"], **held)
    said = f"{what}: {held['agents']} agent{'s' if held['agents'] != 1 else ''}, likely {money(held['dollars'])} at list price"
    if held.get("week_after"):
        said += f", which takes the week to about {held['week_after']:.0f}%"
    for name, until in held["waiting"].items():
        said += f"; {name} is out until {clock(until)}, so its stages must fall back"
    return {"systemMessage": f"Admitted {said}.", "hookSpecificOutput": {"hookEventName": "PreToolUse", "additionalContext": f"Admitted by the spend limits: {said}."}}


def session_family(transcript: Path) -> str:
    """The model family the conversation runs on now: what an agent with no model of its own gets."""
    if not transcript.is_file():
        return ""
    with open(transcript, "rb") as held:
        held.seek(0, os.SEEK_END)
        held.seek(max(0, held.tell() - 2_000_000))
        tail = held.read().decode("utf-8", "replace").splitlines()
    for line in reversed(tail):
        if '"model"' in line and '"usage"' in line and "<synthetic>" not in line:
            try:
                return spend.family(str((json.loads(line).get("message") or {}).get("model") or ""))
            except (ValueError, AttributeError):
                continue
    return ""


def deny(reason: str, shown: str | None = None) -> dict:
    answer = {"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": reason}}
    return {**answer, "systemMessage": shown} if shown else answer


def started(payload: dict, ledger: Ledger) -> None:
    """Tie what was started to what it was admitted for. An agent the session waited for has ended by now."""
    answer = payload.get("tool_response")
    found = re.search(r"wf_[a-z0-9-]{6,}", json.dumps(answer, ensure_ascii=False))
    run = answer.get("agentId") if isinstance(answer, dict) and answer.get("agentId") else found and found.group(0)
    if run:
        ledger.write("started", run=run, call=payload.get("tool_use_id"), ended=isinstance(answer, dict) and answer.get("status") == "completed")


# ---- Before a step -----------------------------------------------------------------------

def find_record(session: Path, agent: str) -> Path | None:
    for folder in (session / "subagents", *sorted((session / "subagents" / "workflows").glob("*"), reverse=True)):
        if (folder / f"agent-{agent}.jsonl").is_file():
            return folder / f"agent-{agent}.jsonl"
    return None


def admitted_for(run: str, entries: list[dict]) -> float | None:
    """What a run was admitted for, or nothing when it was started before there was a limit."""
    call = next((one.get("call") for one in entries if one["event"] == "started" and one.get("run") == run), None)
    return next((one.get("dollars") for one in entries if call and one["event"] == "admitted" and one.get("call") == call), None)


def circle(calls: list[str], repeats: int) -> int:
    """How many calls make up the circle an agent goes in, or none: the same ones in the same order, this many times."""
    for length in range(1, CIRCLE + 1):
        last = calls[-length * repeats:]
        if len(last) == length * repeats and last == last[:length] * repeats:
            return length
    return 0


def step(payload: dict, limits: dict, ledger: Ledger, state: Path) -> dict | None:
    """Count one call of an agent, and refuse it when the agent or its run is over."""
    agent, tool = str(payload.get("agent_id") or ""), str(payload.get("tool_name") or "")
    if not agent or tool in FINISHING:
        return None
    transcript = Path(payload.get("transcript_path") or "")
    session = transcript.with_suffix("") if transcript.parent.name != "subagents" else transcript.parent.parent
    known = next((spend.load(one) for one in state.glob(f"*.{agent}.json")), {})
    record = Path(known["record"]) if known.get("record") else find_record(session, agent)
    if record is None:
        return None
    run, most = record.parent.name if record.parent.name.startswith("wf_") else "session", limits["agent"]
    known["record"], known["steps"] = str(record), known.get("steps", 0) + 1
    given = payload.get("tool_input")
    does = {name: value for name, value in given.items() if name not in SAID_ABOUT} if isinstance(given, dict) else given
    call = hashlib.sha256(json.dumps([tool, does], sort_keys=True, default=str).encode()).hexdigest()[:12]
    known["calls_made"] = [*known.get("calls_made", []), call][-CIRCLE * most["repeats"]:]
    known["read"] = spend.read_on(record, known.get("read", {}))
    known["spent"] = spend.dollars(known["read"]["families"], limits["prices"])
    over = max(known["steps"] / most["steps"], known["spent"] / most["spend"])
    why = f"{known['steps']} steps and {money(known['spent'])} at list price; the limits for one agent are {most['steps']} and {money(most['spend'])}"
    going = circle(known["calls_made"], most["repeats"])
    if going:
        over, why = max(over, 1.0), f"the same {f'{tool} call' if going == 1 else f'{going} calls'} {most['repeats']} times in a row"
    if over < 1 and run != "session":
        likely = admitted_for(run, ledger.entries())
        if likely:
            whole = known["spent"] + spent_in(state, run, but=agent)
            if whole > likely * limits["run"]["over"]:
                over, why = 1.0, f"its run has spent {money(whole)} at list price and was admitted for {money(likely)}"
    told = known.get("told", 0)
    if over >= 1:
        known["told"] = told + 1
    spend.save(state / f"{run}.{agent}.json", known)
    if over < 1:
        return None
    if told == 0:
        ledger.write("braked", run=run, agent=agent, why=why)
    if told >= 5 or (told >= 2 and over >= most["stop"]):  # never before it was told, or what it has would be lost
        ledger.write("stopped", run=run, agent=agent, why=why)
        return {"continue": False, "stopReason": f"Stopped by the spend limits: {why}."}
    return deny(f"This agent is over its limit ({why}). Make no more calls: return your result now from what you have, and say in it what you did not get to.")


# ---- What the client reports, and what there is to see -------------------------------------

def reports_of(entries: list[dict], limits: dict, now: float) -> list[dict]:
    """What the client reported of its week since the week began, with what had been spent by then."""
    began = spend.week_started(limits["week"]["resets"], now)
    return [one for one in entries if one["event"] == "reported" and one["at"] >= began]


def conversation(payload: dict, limits: dict) -> str | None:
    """What the conversation costs at every step, and what it will cost to go on when the client has let it go."""
    usage = (payload.get("context_window") or {}).get("current_usage") or {}
    size = sum(int(usage.get(name) or 0) for name in ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens"))
    if not size:
        return None
    name, cache = spend.family(str((payload.get("model") or {}).get("id") or "")), payload.get("prompt_cache") or {}
    hour = cache.get("ttl") == "1h"
    again, anew = (spend.dollars({name: [size if kind == at else 0 for at in records.KINDS]}, limits["prices"]) for kind in ("read", "write_hour" if hour else "write"))
    told = f"this conversation {size // 1000}K tokens{' (large)' if size > limits['conversation']['large'] else ''}: {money(again)} a step"
    if cache.get("warm") and cache.get("expires_at"):
        told += f", {money(anew)} once it is cold at {datetime.fromtimestamp(cache['expires_at']):%H:%M}"
    return told


def line(payload: dict, limits: dict, ledger: Ledger, state: Path, now: float) -> str:
    """Keep the client's own usage report, and say in one line where things stand. What is wrong comes first."""
    entries = ledger.entries()
    week = spend.this_week(HOME, state / "week.json", limits["week"]["resets"], now)
    spent = spend.dollars(week.families(), limits["prices"])
    windows = payload.get("rate_limits")
    if windows:
        spend.save(state / "client.json", {"at": now, "rate_limits": windows})
        used, reports = (windows.get("seven_day") or {}).get("used_percentage"), reports_of(entries, limits, now)
        if used is not None and (not reports or reports[-1]["used"] != used):
            ledger.write("reported", used=used, spent=round(spent, 2))
    else:
        windows = spend.load(state / "client.json").get("rate_limits") or {}
    failed = failures(entries, now - 86400)
    said = [f"LIMITER FAILED {len(failed)} times in a day, last: {failed[-1].get('command')}: {str(failed[-1].get('why'))[:90]}"] if failed else []
    said += [f"{name} OUT until {datetime.fromtimestamp(until):%a %H:%M}" for name, until in week.out.items()]
    working = sum(1 for one in (*state.glob("wf_*.json"), *state.glob("session.*.json")) if now - one.stat().st_mtime < 120)
    said += [f"{working} agents working"] if working else []
    for name, label in (("five_hour", "5h"), ("seven_day", "week")):
        used = (windows.get(name) or {}).get("used_percentage")
        if used is not None:
            worth = spend.percent_worth(used, spent, reports_of(entries, limits, now)) if name == "seven_day" else None
            said.append(f"{label} {used:.0f}%" + (f", about {money((100 - used) * worth)} left" if worth else ""))
    told = conversation(payload, limits)
    return " | ".join([*said, told] if told else said) or "no usage reported yet"


def status(limits: dict, ledger: Ledger, now: float) -> str:
    prices, entries = limits["prices"], ledger.entries()
    week = spend.this_week(HOME, STATE / "week.json", limits["week"]["resets"], now)
    allowance, whole = limits["week"].get("allowance", {}), spend.dollars(week.families(), prices)
    told = [f"Since {clock(spend.week_started(limits['week']['resets'], now))}, on this machine, in dollars at list price (limits {limits['stamp']}): {money(whole)}"]
    for place, families in week.tokens.items():
        cost, calls = spend.dollars(families, prices), week.calls[place]
        told.append(f"  {place:14s}{money(cost):>8s}  {cost / whole if whole else 0:4.0%}  {calls:6,d} steps at {money(cost / calls) if calls else '-'}")
    for name, tokens in sorted(week.families().items(), key=lambda one: -spend.dollars({one[0]: one[1]}, prices)):
        used = spend.dollars({name: tokens}, prices)
        told.append(f"  {name:14s}{money(used):>8s}" + (f" of about {money(allowance[name])}" if name in allowance else "") + ("" if name in prices else "; no price of its own, counted at the dearest")
                    + (f"; OUT until {clock(week.out[name])}" if name in week.out else ""))
    client = spend.load(STATE / "client.json")
    for name, held in (client.get("rate_limits") or {}).items():
        if isinstance(held, dict) and held.get("used_percentage") is not None:
            told.append(f"  the client reported {held['used_percentage']:.0f}% of its {name.replace('_', '-')} window at {datetime.fromtimestamp(client['at']):%H:%M}, until {clock(held.get('resets_at') or now)}")
            worth = spend.percent_worth(held["used_percentage"], whole, reports_of(entries, limits, now)) if name == "seven_day" else None
            if worth:
                told.append(f"  one percent of the week is worth about {money(worth)}, so about {money((100 - held['used_percentage']) * worth)} is left")
    coming = sum(still_to_spend(entries, STATE, now).values())
    if coming >= 0.01:
        told.append(f"  launches under way have yet to spend about {money(coming)}")
    counts = Counter(one["event"] for one in entries)
    told.append("Launches: " + (", ".join(f"{counts[event]} {event}" for event in ("admitted", "refused", "passed") if counts[event]) or "none yet")
                + "; agents: " + (", ".join(f"{counts[event]} {event}" for event in ("braked", "stopped") if counts[event]) or "none braked")
                + f"; this program failed {counts['failed']} times")
    for one in [entry for entry in entries if entry["event"] in ("refused", "braked", "stopped", "passed", "failed")][-6:]:
        told.append(f"  {datetime.fromtimestamp(one['at']):%m-%d %H:%M} {one['event']}: {one.get('what') or one.get('run') or one.get('command')}: {one.get('why') or one.get('over')}")
    told.append("Runs, newest first:")
    for run in records.runs(ROOT, now, HOME)[:8]:
        used = sum(spend.dollars(spend.read_on(agent.record, {})["families"], prices) for agent in run.agents if agent.record.exists())
        likely = admitted_for(run.id, entries)
        told.append(f"  {run.id}  {run.state():8s} {len(run.agents):3d} agents  {money(used):>7s}" + (f", admitted for {money(likely)}" if likely else ""))
    return "\n".join(told)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("launch", "started", "step", "line", "status"):
        commands.add_parser(name)
    commands.add_parser("allow").add_argument("reason", nargs="+")
    asked = parser.parse_args(argv)
    now, ledger = time.time(), Ledger(STATE / "ledger.jsonl")
    if asked.command == "allow":
        ledger.write("allowed", why=" ".join(asked.reason))
        print("the next launch is let through once, within ten minutes, and written down with its reason")
        return 0
    if asked.command == "status":
        print(status(read_limits(LIMITS), ledger, now))
        return 0
    payload = json.load(sys.stdin.buffer)  # UTF-8, whatever code page the console has
    answer = None
    try:
        limits = read_limits(LIMITS)
        if asked.command == "launch":
            answer = launch(payload, limits, ledger, now)
        elif asked.command == "started":
            started(payload, ledger)
        elif asked.command == "step":
            answer = step(payload, limits, ledger, STATE)
        else:
            print(line(payload, limits, ledger, STATE, now))
    except Exception as error:  # a launch that cannot be checked is refused; a step or a line that cannot be counted is let through, and said
        if asked.command == "launch":
            answer = deny(f"The spend limits could not check this launch, so it is refused: {type(error).__name__}: {error}")
        else:
            ledger.write("failed", command=asked.command, why=f"{type(error).__name__}: {error}")
            if asked.command == "line":
                print(f"LIMITER FAILED: {type(error).__name__}: {error}")
    if answer:
        print(json.dumps(answer))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
