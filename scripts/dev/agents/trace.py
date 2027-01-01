"""What a workflow run took, stage by stage, and what it brought back: numbers only, from the client's records.

The client deletes its records after a while, 30 days unless it is told otherwise. A trace that is kept is one line in
`docs/evidence/agent-runs.jsonl`, which holds no text of the run, so that how long and how dear a stage may be is
decided from what stages took.
"""
from __future__ import annotations

import json
import statistics
from collections import Counter
from datetime import datetime
from pathlib import Path

import claude_code_records as records
import spend

KEPT = "docs/evidence/agent-runs.jsonl"


def moment(row: dict) -> float | None:
    at = row.get("timestamp")
    return datetime.fromisoformat(at.replace("Z", "+00:00")).timestamp() if isinstance(at, str) and at else None


def of_agent(agent: records.Agent, prices: dict) -> dict:
    """One agent: when it worked, its steps, its calls by tool, its tokens by kind, and its cost."""
    began = agent.record.with_suffix(".meta.json").stat().st_mtime
    answers: dict[str, dict] = {}
    calls, before, ended = Counter(), began, began
    for row in records.lines(agent.record):
        at, message = moment(row), row.get("message")
        if at is None or at < began - 1:
            continue  # the record opens with lines of the session that started the run
        if row.get("type") == "assistant" and isinstance(message, dict) and isinstance(message.get("usage"), dict):
            one = answers.setdefault(str(message.get("id")), {"from": before})
            one.update(to=at, model=spend.family(str(message.get("model") or "")), tokens=records.tokens(message["usage"]))
            calls.update(part["name"] for part in message.get("content") or [] if isinstance(part, dict) and part.get("type") == "tool_use")
        before = ended = at
    tokens = spend.total([{one["model"]: one["tokens"]} for one in answers.values()])
    last = list(answers.values())[-1]["tokens"] if answers else [0] * len(records.KINDS)
    return {"began": began, "ended": ended, "steps": len(answers), "calls": calls, "tokens": tokens, "dollars": spend.dollars(tokens, prices),
            "in_model": sum(one["to"] - one["from"] for one in answers.values()), "started_with": sum(next(iter(answers.values()))["tokens"][:4]) if answers else 0,
            "shown": sum(last)}


def busy(spans: list[tuple[float, float]]) -> float:
    """The minutes in which at least one agent worked. A run that was taken up again hours later did not take those hours."""
    whole, upto = 0.0, float("-inf")
    for began, ended in sorted(spans):
        whole, upto = whole + max(0.0, ended - max(began, upto)), max(upto, ended)
    return round(whole / 60, 1)


def measure(run: records.Run, prices: dict, have: dict | None = None, asked: dict | None = None) -> dict:
    """A run as numbers. `have` is what it found (`workflows.results`), `asked` the arguments that set its ceiling."""
    seen = [(agent, of_agent(agent, prices)) for agent in run.agents if agent.record.exists()]
    start = min((one["began"] for _, one in seen), default=run.started)
    stages: dict[str, list[tuple[records.Agent, dict]]] = {}
    for agent, one in seen:
        stages.setdefault(agent.stage.split(":")[0], []).append((agent, one))
    told = []
    for name, many in stages.items():
        ones, whole = [one for _, one in many], lambda field: sum(one[field] for one in ones)
        middle = lambda values, digits=0: round(statistics.median(values), digits) if digits else int(statistics.median(values))
        told.append({
            "stage": name, "agents": len(many), "ended": dict(Counter(agent.state for agent, _ in many)), "models": dict(Counter(name for one in ones for name in one["tokens"])),
            "from_minute": round((min(one["began"] for one in ones) - start) / 60, 1), "to_minute": round((max(one["ended"] for one in ones) - start) / 60, 1),
            "minutes": middle([(one["ended"] - one["began"]) / 60 for one in ones], 1), "longest": round(max(one["ended"] - one["began"] for one in ones) / 60, 1),
            "in_model": round(whole("in_model") / max(1e-9, sum(one["ended"] - one["began"] for one in ones)), 2),
            "steps": middle([one["steps"] for one in ones]), "calls": dict(sum((one["calls"] for one in ones), Counter()).most_common()), "started_with": middle([one["started_with"] for one in ones]),
            "tokens": dict(zip(records.KINDS, [sum(kind) for kind in zip(*(tokens for one in ones for tokens in one["tokens"].values()))] or [0] * len(records.KINDS))),
            "shown": whole("shown"), "dollars": round(whole("dollars"), 2), "dollars_each": middle([one["dollars"] for one in ones], 2)})
    whole = {"run": run.id, "day": f"{datetime.fromtimestamp(start):%Y-%m-%d}", "state": run.state(), "agents": len(seen),
             "minutes": busy([(one["began"], one["ended"]) for _, one in seen]), "dollars": round(sum(one["dollars"] for _, one in seen), 2),
             "tokens": {kind: sum(stage["tokens"][kind] for stage in told) for kind in records.KINDS}, "shown": sum(one["shown"] for _, one in seen)}
    held = {name: asked[name] for name in ("minutes", "spend", "max_decisions") if (asked or {}).get(name) is not None}
    return {**whole, **({"held_to": held} if held else {}), "stages": told, **({"found": found(have)} if have else {})}


def found(have: dict) -> dict:
    """What a research run brought back, counted. What an earlier run had finished is not counted again."""
    research = [result for lenses in have["research"].values() for result in lenses.values() if "file" not in result]
    evidence = [one for result in research for avenue in result.get("avenues") or [] for one in avenue.get("evidence") or []]
    verdicts = Counter(one["verdict"] for checked in have["verify"].values() for one in checked.get("verdicts") or [])
    return {"decisions": len((have["capture"] or {}).get("decisions") or []), "evidence": len(evidence), "opened_at_its_source": sum(1 for one in evidence if one.get("verified")),
            "ranked": len(have["collapse"]), "claims": dict(verdicts), "rankings_that_did_not_hold": sum(1 for checked in have["verify"].values() if not checked.get("ranking_holds")),
            "packages": len((have["synthesis"] or {}).get("route") or []), "gaps_named": len((have["critic"] or {}).get("missing") or [])}


# ---- As text --------------------------------------------------------------------------

def millions(count: float) -> str:
    return f"{count / 1e6:.1f}M" if count >= 1e6 else f"{count / 1e3:.0f}K"


def table(rows: list[list[str]]) -> str:
    wide = [max(len(row[at]) for row in rows) for at in range(len(rows[0]))]
    return "\n".join("  ".join(cell.ljust(wide[at]) if at == 0 else cell.rjust(wide[at]) for at, cell in enumerate(row)).rstrip() for row in rows)


def text(trace: dict) -> str:
    """A run's trace, as a person reads it."""
    held, got = trace.get("held_to") or {}, trace.get("found")
    out = [f"{trace['run']}  {trace['day']}  {trace['state']}: {trace['minutes']} minutes{' of ' + str(held['minutes']) if 'minutes' in held else ''}, ${trace['dollars']:.2f}"
           f"{' of $' + str(held['spend']) if 'spend' in held else ''} at list price, {trace['agents']} agents",
           f"tokens: {millions(trace['shown'])} as the client shows them; {millions(sum(trace['tokens'].values()))} with everything read again at each step "
           f"({', '.join(f'{kind} {millions(count)}' for kind, count in trace['tokens'].items() if count)})", ""]
    rows = [["stage", "agents", "from", "to", "minutes", "longest", "in model", "steps", "starts with", "tokens", "$ each", "$"]]
    rows += [[stage["stage"], str(stage["agents"]), f"{stage['from_minute']:.1f}", f"{stage['to_minute']:.1f}", f"{stage['minutes']:.1f}", f"{stage['longest']:.1f}", f"{stage['in_model']:.0%}", str(stage["steps"]),
              millions(stage["started_with"]), millions(sum(stage["tokens"].values())), f"{stage['dollars_each']:.2f}", f"{stage['dollars']:.2f}"] for stage in trace["stages"]]
    out.append(table(rows))
    lost = {state: sum(stage["ended"].get(state, 0) for stage in trace["stages"]) for state in ("refused", "stopped", "working")}
    if any(lost.values()):
        out += ["", "not finished: " + ", ".join(f"{count} {state}" for state, count in lost.items() if count)]
    if got:
        out += ["", f"brought back: {got['evidence']} pieces of evidence, {got['opened_at_its_source']} opened at their source; {got['ranked']} of {got['decisions']} decisions ranked; claims checked: "
                + (", ".join(f"{count} {verdict}" for verdict, count in got["claims"].items()) or "none") + f"; rankings that did not hold: {got['rankings_that_did_not_hold']}; packages in the route: {got['packages']}"]
    return "\n".join(out)


def kept(root: Path) -> list[dict]:
    return list(records.lines(root / KEPT)) if (root / KEPT).exists() else []


def keep(root: Path, trace: dict) -> None:
    """Write a trace down, in the place of an earlier one of the same run."""
    rows = [one for one in kept(root) if one["run"] != trace["run"]] + [trace]
    (root / KEPT).write_bytes("".join(json.dumps(one, ensure_ascii=False) + "\n" for one in rows).encode())


def compared(traces: list[dict]) -> str:
    """Every kept run on a line, the first first."""
    rows = [["run", "day", "state", "minutes", "agents", "tokens shown", "tokens in all", "$", "evidence", "claims confirmed", "refuted"]]
    for one in traces:
        got = one.get("found") or {}
        rows.append([one["run"], one["day"], one["state"], f"{one['minutes']:.0f}", str(one["agents"]), millions(one["shown"]), millions(sum(one["tokens"].values())), f"{one['dollars']:.0f}",
                     str(got.get("evidence", "")), str((got.get("claims") or {}).get("confirmed", "")), str((got.get("claims") or {}).get("refuted", ""))])
    return table(rows)
