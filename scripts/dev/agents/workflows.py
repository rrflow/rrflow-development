#!/usr/bin/env python3
"""This repository's agent workflows: what one would take, what its runs took and found, and completing one that stopped.

    python scripts/dev/agents/workflows.py plan NAME [ARGUMENT=VALUE ...]
                                                    what a workflow would start and may take, without starting it
    python scripts/dev/agents/workflows.py trace [RUN]     what a run took, stage by stage, and what it brought back; --keep writes
                                                    it down for good. Without a run: every one that was kept
    python scripts/dev/agents/workflows.py runs            the runs on this machine, newest first, and where each one is
    python scripts/dev/agents/workflows.py show [RUN]      what a run has found so far, as a page; --open puts it in the editor
    python scripts/dev/agents/workflows.py complete RUN    keep what a stopped run finished, and write the script that runs the rest
    python scripts/dev/agents/workflows.py record RUN DECISION FILE --title T --coordinate C
                                                    one decision's research as a tracked record, with every source and verdict

It reads the client's own records on this machine, starts no agent and uses no model. `show` and `complete` write under
`.ai/runs/`, which is not tracked; `trace --keep` writes numbers, and no text of a run, to a tracked file.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
import time
from datetime import datetime
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import claude_code_records as records  # noqa: E402
import clyffy  # noqa: E402
import limits  # noqa: E402
import spend  # noqa: E402
import trace  # noqa: E402

ROOT = HERE.parents[2]
WORKFLOWS = ".ai/workflows"
STUBS = ".claude/workflows"
KEPT = ".ai/runs"


# ---- What a run was asked, and what it has --------------------------------------

def inside(script: Path) -> dict:
    """The arguments a script carries inside it, as a stub and a completion do: the first object it lays others over."""
    text = script.read_text(encoding="utf-8") if script.is_file() else ""
    for found in re.finditer(r"Object\.assign\((?=\{)", text):
        try:
            return json.JSONDecoder().raw_decode(text, found.end())[0]
        except ValueError:
            continue
    return {}


def arguments(run: records.Run, root: Path) -> dict:
    """What a run worked from: the arguments its script carries, with what it was launched with laid over them."""
    call = records.launched_by(run)
    given = call.get("args")
    given = {"request": given} if isinstance(given, str) else dict(given or {})
    script = Path(call["scriptPath"]) if call.get("scriptPath") else root / STUBS / f"{call.get('name')}.js"
    return {**inside(script if script.is_absolute() else root / script), **given}


def lenses(root: Path, asked: dict) -> list[str]:
    """The lenses a research run has, by what it was asked or by the script's own."""
    if asked.get("lenses"):
        return list(asked["lenses"])
    if asked.get("researchers"):
        return [researcher["lens"] for researcher in asked["researchers"]]
    return re.findall(r"lens: '([a-z-]+)'", (root / WORKFLOWS / "research" / "workflow.js").read_text(encoding="utf-8"))


def results(run: records.Run, asked: dict) -> dict:
    """What is finished, here or in the run that this one completes: capture, research, collapse, verify, synthesis, critic."""
    earlier = asked.get("finished") or {}
    have = {"capture": earlier.get("capture"), "research": {k: dict(v) for k, v in (earlier.get("research") or {}).items()},
            "collapse": dict(earlier.get("collapse") or {}), "verify": dict(earlier.get("verify") or {}),
            "synthesis": None, "critic": None}
    for stage, agent in run.latest().items():
        if agent.state != "done" or not isinstance(agent.result, dict):
            continue
        kind, _, rest = stage.partition(":")
        if kind == "research":
            decision, _, lens = rest.rpartition(":")
            have["research"].setdefault(decision, {})[lens] = agent.result
        elif kind in ("collapse", "verify"):
            have[kind][rest] = agent.result
        elif kind in have:
            have[kind] = agent.result
    return have


# ---- What a run has found so far, as a page ---------------------------------------

def brief(text: object, most: int = 420) -> str:
    """Whole sentences of a text, up to a length, on one line and safe in a table."""
    words = " ".join(str(text or "").split()).replace("|", "\\|")
    if len(words) <= most:
        return words
    kept = ""
    for sentence in re.split(r"(?<=[.!?;]) ", words):
        if kept and len(kept) + len(sentence) + 1 > most:
            break
        kept = f"{kept} {sentence}".strip()
    return kept if len(kept) <= 2 * most else kept[:most].rsplit(" ", 1)[0] + " ..."


def standing(run: records.Run) -> str:
    counts: dict[str, int] = {}
    for agent in run.latest().values():
        counts[agent.state] = counts.get(agent.state, 0) + 1
    said = {"done": "finished", "working": "working", "refused": "refused at a usage limit", "stopped": "stopped"}
    return ", ".join(f"{counts[state]} {said[state]}" for state in said if counts.get(state)) or "nothing started"


def checked(verdicts: dict | None) -> str:
    if not verdicts:
        return "not yet checked"
    by: dict[str, int] = {}
    for verdict in verdicts.get("verdicts") or []:
        by[verdict["verdict"]] = by.get(verdict["verdict"], 0) + 1
    told = ", ".join(f"{by[name]} {name}" for name in ("confirmed", "refuted", "unverifiable") if by.get(name))
    return f"{told or 'no claim to check'}; the ranking {'holds' if verdicts.get('ranking_holds') else 'does not hold as it stands'}"


def page(run: records.Run, have: dict) -> str:
    out = ["# What a research run has found so far", "",
           f"Run `{run.id}`, started {datetime.fromtimestamp(run.started):%Y-%m-%d %H:%M}. Agents: {standing(run)}. "
           f"This page is made from the client's records by `scripts/dev/agents/workflows.py show`; it is not tracked.", ""]
    capture = have["capture"]
    if not capture:
        return "\n".join(out + ["The request has not been captured yet, so there is nothing to show."]) + "\n"
    out += ["## What was asked, as captured", "", brief(capture.get("requirement"), 900), ""]
    synthesis, critic = have["synthesis"], have["critic"]
    if synthesis:
        out += ["## The route", "", synthesis.get("fold_back", ""), "", "| | Package | What is built | What proves it |", "|---|---|---|---|"]
        out += [f"| {step.get('order')} | {brief(step.get('package'), 120)} | {brief(step.get('builds'))} | {brief(step.get('proof'))} |"
                for step in synthesis.get("route") or []]
        out.append("")
        if synthesis.get("for_the_owner"):
            out += ["## Only you can decide", ""]
            for point in synthesis["for_the_owner"]:
                out.append(f"- **{brief(point.get('decision'))}** Options: {'; '.join(brief(option, 200) for option in point.get('options') or [])}."
                           + (f" Recommended: {brief(point['recommended'], 240)}" if point.get("recommended") else ""))
            out.append("")
    for number, decision in enumerate(capture.get("decisions") or [], 1):
        found, ranked = have["research"].get(decision["id"], {}), have["collapse"].get(decision["id"])
        out += [f"## {number}. {decision['title']}", "", brief(decision.get("question"), 500), ""]
        if ranked:
            verdicts = have["verify"].get(decision["id"])
            out += [ranked.get("fold_back", ""), "", f"Claims: {checked(verdicts)}.", ""]
            if (verdicts or {}).get("change"):
                out += [f"**What the check changes.** {brief(verdicts['change'], 900)}", ""]
            out += [f"- Refuted: {brief(one.get('corrected') or one.get('evidence'), 500)}" for one in (verdicts or {}).get("verdicts") or [] if one["verdict"] == "refuted"]
            out += ["", "| Rank | Option | Why | Where it is heading |", "|---|---|---|---|"]
            out += [f"| {option.get('rank')} | {brief(option.get('title'), 160)} | {brief(option.get('why'))} | {brief(option.get('trend'))} |"
                    for option in ranked.get("options") or []]
        elif found:
            out += ["Not ranked yet. Each finished researcher's own order, best first:", "", "| Researcher | Order |", "|---|---|"]
            out += [f"| {lens} | {', '.join(result['ranking']) if result.get('ranking') else 'finished in an earlier run'} |"
                    for lens, result in found.items()]
        else:
            out.append("One sensible way, so not researched." if decision.get("single_path") else "No researcher has finished yet.")
        out.append("")
    if critic:
        out += ["## What is still missing", ""] + [f"- {brief(gap.get('what'))} Next: {brief(gap.get('next_step'), 240)}" for gap in critic.get("missing") or []] + [""]
    return "\n".join(out)


# ---- One decision's research, as a record of the repository --------------------------

def public(text: object, root: Path) -> str:
    """A finding's text as the repository may hold it: paths from its root, and no path of this machine."""
    said = str(text or "").strip()
    for prefix in {str(root), root.as_posix(), str(root).replace("\\", "\\\\")}:
        said = re.sub(re.escape(prefix) + r"[\\/]*", "", said, flags=re.I)
    said = re.sub(r"[A-Za-z]:[\\/]+Users[\\/]+[^\s`),;]+", "a record on the development machine", said)
    return re.sub(r"\n{2,}", "\n\n", said)


def bullets(entries: list, root: Path) -> list[str]:
    return [f"- {' '.join(public(entry, root).split())}" for entry in entries or []] or ["- Nothing."]


def cell(text: object, root: Path) -> str:
    return " ".join(public(text, root).split()).replace("|", "\\|")


def record(decision: dict, ranked: dict, verdicts: dict | None, lenses_read: list[str], title: str, coordinate: str, days: str, root: Path) -> str:
    """A research record: what was asked, what was found, how it was checked, and what it does not settle."""
    by_claim = {one["claim_id"]: one for one in (verdicts or {}).get("verdicts") or []}
    out = [f"# {title}", "", "**Status:** active research; it ranks ways to build and decides nothing",
           f"**Coordinate:** `{coordinate}`", f"**Owner:** research on one question, {days}; a decision is the owner's and is held by a decision record",
           f"**Method:** researched independently from {len(lenses_read)} sides ({', '.join(lenses_read)}), collapsed into one ranking, and the claims it rests on checked at their sources by another session ([the workflow](WORKFLOW))",
           "", "## Question", "", public(decision.get("question"), root), "", "## In brief", "", public(ranked.get("fold_back"), root), "",
           "## What the check changed", "", f"{checked(verdicts)[:1].upper()}{checked(verdicts)[1:]}.", ""]
    if (verdicts or {}).get("change"):
        out += [public(verdicts["change"], root), ""]
    refuted = [one for one in by_claim.values() if one["verdict"] == "refuted"]
    if refuted:
        out += ["Corrected statements:", ""] + bullets([one.get("corrected") or one.get("evidence") for one in refuted], root) + [""]
    out += ["## Options, ranked", "", "The order and its reasons are as they were before the check; read them with the section above.", ""]
    for option in ranked.get("options") or []:
        out += [f"### {option.get('rank')}. {cell(option.get('title'), root)}", "", public(option.get("why"), root), "", f"**Where it is heading.** {public(option.get('trend'), root)}", ""]
        for name, label in (("first_step", "First step here"), ("proof", "Proof")):
            if option.get(name):
                out += [f"**{label}.** {public(option[name], root)}", ""]
    for heading, name in (("Settled already in this repository", "already_established"), ("Where the researchers agree", "agreement"), ("Where they differ", "disagreement")):
        out += [f"## {heading}", ""] + bullets(ranked.get(name), root) + [""]
    out += ["## To be measured here", "", "| What | How | What it settles |", "|---|---|---|"]
    out += [f"| {cell(one.get('what'), root)} | {cell(one.get('how'), root)} | {cell(one.get('settles'), root)} |" for one in ranked.get("measurements") or []]
    out += ["", "## The claims it rests on", "", "| Claim | Source | Check |", "|---|---|---|"]
    for one in ranked.get("key_claims") or []:
        verdict = by_claim.get(one["id"], {}).get("verdict", "not checked")
        out.append(f"| {cell(one.get('claim'), root)} | {cell(one.get('source'), root)} | {verdict} |")
    out += ["", "## Not verified", ""] + bullets([*(ranked.get("unverified") or []), *[f"Not checked by the verifier: {one}" for one in (verdicts or {}).get("not_checked") or []]], root)
    return "\n".join(out) + "\n"


# ---- Completing a run that stopped ------------------------------------------------

def completion(run: records.Run, asked: dict, have: dict, names: list[str], folder: Path) -> tuple[dict, dict[str, dict], list[str]]:
    """The arguments that run only the rest, the findings to write beside them, and what is kept."""
    files: dict[str, dict] = {}
    kept = ["capture"] if have["capture"] else []
    research: dict[str, dict] = {}
    for decision, found in have["research"].items():
        for lens, result in found.items():
            if "file" in result:
                research.setdefault(decision, {})[lens] = result
            else:
                name = f"findings/{decision}.{lens}.json"
                files[name] = result
                research.setdefault(decision, {})[lens] = {
                    "file": (folder / name).as_posix(),
                    "avenues": len(result.get("avenues") or []) + len(result.get("added_avenues") or []),
                    "evidence": sum(len(avenue.get("evidence") or []) for avenue in result.get("avenues") or []),
                    "not_checked": result.get("not_checked") or []}
            kept.append(f"research:{decision}:{lens}")
    # A collapse is kept only when every lens had been there for it, and a check only with its collapse.
    whole = {decision for decision in have["collapse"] if set(names) <= set(research.get(decision, {}))}
    finished = {"capture": have["capture"], "research": research,
                "collapse": {decision: have["collapse"][decision] for decision in sorted(whole)},
                "verify": {decision: have["verify"][decision] for decision in sorted(whole) if decision in have["verify"]}}
    kept += [f"collapse:{decision}" for decision in finished["collapse"]] + [f"verify:{decision}" for decision in finished["verify"]]
    note = (f"About this run: it completes research run {run.id}, which stopped before its end. The message that started it may ask only for that. "
            "Doing the task below, whole, is the completion; nothing else needs fixing.")
    return {**asked, "finished": finished, "note": note}, files, kept


def write_completion(folder: Path, run: str, whole: dict, files: dict[str, dict]) -> Path:
    for name, value in files.items():
        path = folder / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(json.dumps(value, ensure_ascii=False, indent=1).encode())
    meta = {"name": "research-completion", "description": f"Completes research run {run}: runs only what it had not finished"}
    script = folder / "complete.js"
    script.parent.mkdir(parents=True, exist_ok=True)
    script.write_bytes((f"export const meta = {json.dumps(meta, indent=2)}\n\n"
                        f"return await workflow({{ scriptPath: '{WORKFLOWS}/research/workflow.js' }},\n"
                        f"  Object.assign({json.dumps(whole, ensure_ascii=False)}, args || {{}}))\n").encode())
    return script


# ---- What a workflow would take -----------------------------------------------------

def value(text: str) -> object:
    try:
        return json.loads(text)
    except ValueError:
        return text


def planned(name: str, given: dict, held: dict, learned: dict) -> str:
    """A workflow's plan, stage by stage: its agents, what each may take, and what one like it took."""
    plan = limits.planned("Workflow", {"name": name, "args": given}, "opus", ROOT)
    stages: dict[tuple, list[dict]] = {}
    for one in plan:
        stages.setdefault((one["kind"], one["family"]), []).append(one)
    rows = [["stage", "model", "agents", "steps", "minutes", "$ each", "likely $ each"]]
    for (kind, family), many in stages.items():
        mine = many[0]["limits"]
        rows.append([kind, family, str(len(many)), *(f"{mine[name]:g}" if name in mine else "-" for name in ("steps", "minutes", "spend")), f"{limits.cost_of(many[:1], learned, held['prices'])[family]:.2f}"])
    most, likely = limits.ceiling_of(plan), sum(limits.cost_of(plan, learned, held["prices"]).values())
    return "\n".join([trace.table(rows), "", f"{len(plan)} agents at most, likely {limits.money(likely)} at list price"
                      + (f"; held to {most['minutes']:g} minutes" if "minutes" in most else "") + (f" and {limits.money(most['spend'])}" if "spend" in most else "")])


# ---- The commands ------------------------------------------------------------------

def chosen(found: list[records.Run], asked: str | None) -> records.Run:
    """The run that was named, by its whole id or its beginning, or the newest research run."""
    if asked:
        matches = [run for run in found if run.id.startswith(asked) or run.id.startswith(f"wf_{asked}")]
    else:
        matches = [run for run in found if any(stage == "capture" or stage.startswith("collapse:") for stage in run.latest())][:1]
    if len(matches) != 1:
        raise SystemExit(f"{'no run' if not matches else 'more than one run'} {f'matches {asked}' if asked else 'of research is recorded here'}")
    return matches[0]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("runs")
    plan = commands.add_parser("plan")
    plan.add_argument("name")
    plan.add_argument("arguments", nargs="*")
    traced = commands.add_parser("trace")
    traced.add_argument("run", nargs="?")
    traced.add_argument("--keep", action="store_true")
    show = commands.add_parser("show")
    show.add_argument("run", nargs="?")
    show.add_argument("--open", action="store_true")
    commands.add_parser("complete").add_argument("run")
    kept_record = commands.add_parser("record")
    for name in ("run", "decision", "file"):
        kept_record.add_argument(name)
    for name in ("--title", "--coordinate"):
        kept_record.add_argument(name, required=True)
    asked = parser.parse_args(argv)

    if asked.command == "plan":
        given = {"request": "a request", **{name: value(text) for name, _, text in (one.partition("=") for one in asked.arguments)}}
        print(planned(asked.name, given, limits.read_limits(limits.LIMITS), spend.learn(ROOT, limits.STATE / "history.json", time.time())))
        return 0
    if asked.command == "trace" and not asked.run:
        print(trace.compared(trace.kept(ROOT)) if trace.kept(ROOT) else "no trace was kept yet: trace RUN --keep")
        return 0
    found = records.runs(ROOT, time.time())
    if asked.command == "runs":
        for run in found:
            capture = results(run, {})["capture"] or {}
            about = brief(", ".join(decision["title"] for decision in capture.get("decisions") or []), 110)
            print(f"{run.id}  {datetime.fromtimestamp(run.started):%Y-%m-%d %H:%M}  {run.state():8s} {standing(run)}{'  | ' + about if about else ''}")
        return 0
    run = chosen(found, asked.run)
    given = arguments(run, ROOT)
    have = results(run, given)
    if asked.command == "trace":
        measured = trace.measure(run, limits.read_limits(limits.LIMITS)["prices"], have if have["capture"] else None, given)
        print(trace.text(measured))
        if asked.keep:
            trace.keep(ROOT, measured)
            print(f"\nkept in {trace.KEPT}")
        return 0
    if asked.command == "show":
        where = f"{KEPT}/{run.id}.md"
        (ROOT / KEPT).mkdir(parents=True, exist_ok=True)
        (ROOT / where).write_bytes(page(run, have).encode())
        print(where)
        return clyffy.main(["show", where]) if asked.open else 0
    if asked.command == "record":
        decision = next((one for one in (have["capture"] or {}).get("decisions") or [] if one["id"] == asked.decision), None)
        if not decision or asked.decision not in have["collapse"]:
            print(f"{run.id} has no ranked decision {asked.decision}; it has: {', '.join(have['collapse']) or 'none'}")
            return 1
        file = ROOT / asked.file
        days = " to ".join(sorted({f"{datetime.fromtimestamp(when):%Y-%m-%d}" for when in (run.started, time.time())}))
        text = record(decision, have["collapse"][asked.decision], have["verify"].get(asked.decision), list(have["research"].get(asked.decision, {})), asked.title, asked.coordinate, days, ROOT)
        link = Path(os.path.relpath(ROOT / WORKFLOWS / "research" / "README.md", file.parent)).as_posix()
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_bytes(text.replace("](WORKFLOW)", f"]({link})").encode())
        print(f"wrote {asked.file}: {len(text.splitlines())} lines")
        return 0
    if run.state() == "working":
        print(f"{run.id} is still working ({standing(run)}). Stop it before completing it, or the same work runs twice.")
        return 1
    folder = ROOT / KEPT / run.id
    whole, files, kept = completion(run, given, have, lenses(ROOT, given), folder)
    script = write_completion(folder, run.id, whole, files)
    print(f"kept, and not run again: {', '.join(kept) or 'nothing'}")
    print(f"start it in the client with the Workflow tool, scriptPath: {script}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
