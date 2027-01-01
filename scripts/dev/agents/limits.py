#!/usr/bin/env python3
"""Hold what AI agents spend to this project's limits, before it is spent.

Run by the client's hooks, with the hook's JSON payload on stdin:

- `launch`: before a session starts a workflow or an agent. Finds what would start, without starting it, and what it is
  likely to spend, from what like agents spent before. It is refused when:
    1. a resume can run finished agents again: on resume the client runs every agent after the first changed one;
    2. it is over the limits for one launch: agents, spend, launches in a minute;
    3. its model family is out until a reset, or its week's allowance would not hold it;
    4. the client reports a usage window as nearly full.
  A launch that is admitted is written down with what it was admitted for. What cannot be checked is refused.
- `started`: after a workflow was started. Ties its run to what it was admitted for.
- `step`: before each call an agent makes. Counts its steps and what it and its run have spent. Over a limit, or when it
  repeats itself, its call is refused and it is told to finish with what it has; if it goes on, it is stopped.
- `line`: the client's status line. Keeps what the client reports about its usage windows, and prints one line.

And by hand:

    python scripts/dev/agents/limits.py status         what was spent, this week and by run, against the limits
    python scripts/dev/agents/limits.py allow REASON   the owner lets the next launch through, once, within ten minutes

The limits are data: `.ai/limits.toml`. The estimates are learned from the client's records (`spend.py`), so a new model
or a cheaper way of working changes them without a change here.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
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
FINISHING = {"StructuredOutput", "SubagentHandback"}
"""The calls with which an agent hands in what it has. They are never refused."""
SAID_ABOUT = {"description", "timeout", "run_in_background"}
"""What an agent says about a call, not what the call does. An agent that repeats itself often words these anew."""


class Refused(Exception):
    """Why a launch may not start."""


def millions(amount: float) -> str:
    return f"{amount / 1e6:.1f}M" if amount >= 1e5 else f"{amount / 1e3:.0f}K"


class Ledger:
    """What was admitted, refused, allowed and braked, one line each, in the order it happened."""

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
    again = sum(spend.spent(spend.read_on(agent.record, {}), limits["weights"]) for agent in finished if agent.record.exists())
    if again > limits["launch"]["again"]:
        raise Refused(f"{len(finished)} agents of {run.id} finished, for {millions(again)} weighted tokens, and {len(unfinished)} did not. A resume runs every agent after the first "
                      f"changed one again, finished or not. Keep what finished: python scripts/dev/agents/workflows.py complete {run.id}")


def admit(plan: list[dict], limits: dict, learned: dict, week: dict[str, float], out: dict[str, float], entries: list[dict], client: dict, now: float) -> dict:
    """What a launch is admitted for, or `Refused`."""
    launch = limits["launch"]
    for window, most in limits.get("client", {}).items():
        held = (client.get("rate_limits") or {}).get(window) or {}
        used, resets = held.get("used_percentage"), held.get("resets_at") or 0
        if used is not None and resets > now and used >= most:
            raise Refused(f"the client reports {used:.0f}% of its {window.replace('_', '-')} window used; no launch from {most}% on, until {datetime.fromtimestamp(resets):%a %H:%M}")
    recent = [one for one in entries if one["event"] == "admitted" and now - one["at"] < 60]
    if len(recent) >= launch["a_minute"]:
        raise Refused(f"{len(recent)} launches in the last minute; the limit is {launch['a_minute']}")
    if len(plan) > launch["agents"]:
        raise Refused(f"it would start {len(plan)} agents; the limit for one launch is {launch['agents']}")
    by_family: dict[str, float] = {}
    for one in plan:
        by_family[one["family"]] = by_family.get(one["family"], 0) + spend.likely(one["kind"], learned, limits["weights"])[0]
    likely = sum(by_family.values())
    if likely > launch["spend"]:
        raise Refused(f"its {len(plan)} agents are likely to spend {millions(likely)} weighted tokens; the limit for one launch is {millions(launch['spend'])}")
    window = (client.get("rate_limits") or {}).get("seven_day") or {}
    used, whole, most = window.get("used_percentage") or 0, sum(week.values()), limits.get("client", {}).get("seven_day", 100)
    after = None
    if used >= 5 and whole and (window.get("resets_at") or 0) > now:  # what this week spent, and the percentage the client gives it, say what one percent is worth
        after = used + likely / (whole / used)
        if after > most:
            raise Refused(f"the client reports {used:.0f}% of the week used, and this launch is likely to take {millions(likely)} weighted tokens, which makes it {after:.0f}%; the limit is {most}%")
    waiting = {name: until for name, until in out.items() if name in by_family}
    if waiting and set(by_family) <= set(waiting):
        name, until = next(iter(waiting.items()))
        raise Refused(f"{name} is out until {datetime.fromtimestamp(until):%a %b %d %H:%M}, and every agent of this launch asks for it")
    allowance, keep = limits["week"].get("allowance", {}), limits["week"]["keep"]
    for name, amount in by_family.items():
        if name in allowance and name not in waiting:
            left = allowance[name] * (1 - keep) - week.get(name, 0)
            if amount > left:
                raise Refused(f"{name} has used {millions(week.get(name, 0))} of about {millions(allowance[name])} this week; this launch is likely to take {millions(amount)}, "
                              f"and {keep:.0%} is kept for the conversation itself")
    return {"agents": len(plan), "likely": round(likely), "families": {name: round(amount) for name, amount in by_family.items()}, "waiting": waiting, "week_after": after and round(after, 1)}


def launch(payload: dict, limits: dict, ledger: Ledger, now: float) -> dict:
    """Decide on a launch: the hook's answer."""
    tool, given = payload["tool_name"], payload.get("tool_input") or {}
    entries = ledger.entries()
    what = str(given.get("name") or given.get("description") or given.get("scriptPath") or "a workflow")
    pass_held = next((one for one in reversed(entries) if one["event"] in ("allowed", "passed")), None)
    passed = bool(pass_held) and pass_held["event"] == "allowed" and now - pass_held["at"] < ALLOWED_FOR
    runs = records.runs(ROOT, now, HOME) if given.get("resumeFromRunId") else []
    try:
        session = session_family(Path(payload.get("transcript_path") or ""))
        plan = planned(tool, given, session, ROOT)
        learned = spend.learn(ROOT, STATE / "history.json", now, HOME, seconds=15)
        families, out = spend.this_week(HOME, STATE / "week.json", limits["week"]["resets"], now)
        week = {name: spend.weighted(tokens, limits["weights"]) for name, tokens in families.items()}
        try:
            run_again(given, runs, limits)
            held = admit(plan, limits, learned, week, out, entries, spend.load(STATE / "client.json"), now)
        except Refused as refused:
            if not passed:
                raise
            ledger.write("passed", what=what, over=str(refused))
            held = {"agents": len(plan), "likely": round(sum(spend.likely(one["kind"], learned, limits["weights"])[0] for one in plan)), "families": {}, "waiting": {}}
    except Refused as refused:
        ledger.write("refused", what=what, why=str(refused), call=payload.get("tool_use_id"), limits=limits["stamp"])
        return deny(f"{refused}.\nOnly the owner lifts this, for the next launch: ! python scripts/dev/agents/limits.py allow <reason>", f"Launch refused: {refused}.")
    ledger.write("admitted", what=what, call=payload.get("tool_use_id"), session=payload.get("session_id"), limits=limits["stamp"], **held)
    said = f"{what}: {held['agents']} agent{'s' if held['agents'] != 1 else ''}, likely {millions(held['likely'])} weighted tokens"
    if held.get("week_after"):
        said += f", which takes the week to about {held['week_after']:.0f}%"
    for name, until in held["waiting"].items():
        said += f"; {name} is out until {datetime.fromtimestamp(until):%a %H:%M}, so its stages must fall back"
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
    """Tie a run to what its launch was admitted for."""
    said = json.dumps(payload.get("tool_response"), ensure_ascii=False)
    found = spend.re.search(r"wf_[a-z0-9-]{6,}", said)
    if found:
        ledger.write("started", run=found.group(0), call=payload.get("tool_use_id"))


# ---- Before a step -----------------------------------------------------------------------

def find_record(session: Path, agent: str) -> Path | None:
    for folder in (session / "subagents", *sorted((session / "subagents" / "workflows").glob("*"), reverse=True)):
        if (folder / f"agent-{agent}.jsonl").is_file():
            return folder / f"agent-{agent}.jsonl"
    return None


def admitted_for(run: str, entries: list[dict]) -> float | None:
    """What a run was admitted for, or nothing when it was started before there was a limit."""
    call = next((one.get("call") for one in entries if one["event"] == "started" and one.get("run") == run), None)
    return next((one["likely"] for one in entries if call and one["event"] == "admitted" and one.get("call") == call), None)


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
    run = record.parent.name if record.parent.name.startswith("wf_") else "session"
    known["record"], known["steps"] = str(record), known.get("steps", 0) + 1
    given = payload.get("tool_input")
    does = {name: value for name, value in given.items() if name not in SAID_ABOUT} if isinstance(given, dict) else given
    call = hashlib.sha256(json.dumps([tool, does], sort_keys=True, default=str).encode()).hexdigest()[:12]
    known["calls_made"] = [*known.get("calls_made", []), call][-10:]
    known["read"] = spend.read_on(record, known.get("read", {}))
    known["spent"] = spend.spent(known["read"], limits["weights"])
    most = limits["agent"]
    over = max(known["steps"] / most["steps"], known["spent"] / most["spend"])
    why = f"{known['steps']} steps and {millions(known['spent'])} weighted tokens; the limits for one agent are {most['steps']} and {millions(most['spend'])}"
    last = known["calls_made"][-most["repeats"]:]
    if len(last) == most["repeats"] and len(set(last)) == 1:
        over, why = max(over, 1.0), f"the same {tool} call {most['repeats']} times in a row"
    if over < 1 and run != "session":
        likely = admitted_for(run, ledger.entries())
        if likely:
            whole = known["spent"] + sum(spend.load(one).get("spent", 0) for one in state.glob(f"{run}.*.json") if f".{agent}." not in one.name)
            if whole > likely * limits["run"]["over"]:
                over, why = 1.0, f"its run has spent {millions(whole)} weighted tokens and was admitted for {millions(likely)}"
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

def line(payload: dict, limits: dict, state: Path, now: float) -> str:
    """Keep the client's own usage report, and say in one line where things stand."""
    windows = payload.get("rate_limits")
    if windows:
        spend.save(state / "client.json", {"at": now, "rate_limits": windows})
    else:
        windows = spend.load(state / "client.json").get("rate_limits") or {}
    families, out = spend.this_week(HOME, state / "week.json", limits["week"]["resets"], now)
    said = [f"{name} {millions(spend.weighted(tokens, limits['weights']))} this week"
            for name, tokens in sorted(families.items(), key=lambda one: -sum(one[1])) if name in ("fable", "opus") or name in limits["week"].get("allowance", {})]
    said += [f"{name} OUT until {datetime.fromtimestamp(until):%a %H:%M}" for name, until in out.items()]
    said += [f"{label} {windows[name]['used_percentage']:.0f}%" for name, label in (("five_hour", "5h"), ("seven_day", "week")) if (windows.get(name) or {}).get("used_percentage") is not None]
    working = sum(1 for one in state.glob("wf_*.json") if now - one.stat().st_mtime < 120)
    return " | ".join(([f"{working} agents working"] if working else []) + said)


def status(limits: dict, ledger: Ledger, now: float) -> str:
    families, out = spend.this_week(HOME, STATE / "week.json", limits["week"]["resets"], now)
    began = spend.week_started(limits["week"]["resets"], now)
    allowance = limits["week"].get("allowance", {})
    told = [f"Since {datetime.fromtimestamp(began):%a %b %d %H:%M}, in weighted tokens (limits {limits['stamp']}):"]
    for name, tokens in sorted(families.items(), key=lambda one: -spend.weighted(one[1], limits["weights"])):
        used = spend.weighted(tokens, limits["weights"])
        of = f" of about {millions(allowance[name])}, {used / allowance[name]:.0%}" if name in allowance else ", allowance not measured"
        told.append(f"  {name:8s} {millions(used):>8s}{of}" + (f"; OUT until {datetime.fromtimestamp(out[name]):%a %b %d %H:%M}" if name in out else ""))
    windows = spend.load(STATE / "client.json")
    for name, held in (windows.get("rate_limits") or {}).items():
        if isinstance(held, dict) and held.get("used_percentage") is not None:
            told.append(f"  the client reported {held['used_percentage']:.0f}% of its {name.replace('_', '-')} window at {datetime.fromtimestamp(windows['at']):%H:%M}, until {datetime.fromtimestamp(held.get('resets_at') or now):%a %b %d %H:%M}")
            if name == "seven_day" and held["used_percentage"] >= 5:
                worth = sum(spend.weighted(tokens, limits["weights"]) for tokens in families.values()) / held["used_percentage"]
                told.append(f"  one percent of the week is worth about {millions(worth)}, so about {millions((100 - held['used_percentage']) * worth)} is left")
    entries = ledger.entries()
    counts = Counter(one["event"] for one in entries)
    told.append("Launches: " + (", ".join(f"{counts[event]} {event}" for event in ("admitted", "refused", "passed") if counts[event]) or "none yet")
                + "; agents: " + (", ".join(f"{counts[event]} {event}" for event in ("braked", "stopped") if counts[event]) or "none braked"))
    for one in [entry for entry in entries if entry["event"] in ("refused", "braked", "stopped", "passed")][-6:]:
        told.append(f"  {datetime.fromtimestamp(one['at']):%m-%d %H:%M} {one['event']}: {one.get('what') or one.get('run')}: {one.get('why') or one.get('over')}")
    told.append("Runs, newest first:")
    for run in records.runs(ROOT, now, HOME)[:8]:
        used = sum(spend.spent(spend.read_on(agent.record, {}), limits["weights"]) for agent in run.agents if agent.record.exists())
        likely = admitted_for(run.id, entries)
        told.append(f"  {run.id}  {run.state():8s} {len(run.agents):3d} agents  {millions(used):>7s}" + (f", admitted for {millions(likely)}" if likely else ""))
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
            print(line(payload, limits, STATE, now))
    except Exception as error:  # a launch that cannot be checked is refused; a step or a line that cannot be counted is let through
        if asked.command == "launch":
            answer = deny(f"The spend limits could not check this launch, so it is refused: {type(error).__name__}: {error}")
        else:
            ledger.write("failed", command=asked.command, why=f"{type(error).__name__}: {error}")
    if answer:
        print(json.dumps(answer))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
