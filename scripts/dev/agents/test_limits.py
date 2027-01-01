"""Tests for the spend limits: what is refused before it starts, and what is braked while it runs. No client, no agent."""
from __future__ import annotations

import json
import os
import subprocess
import sys
import tempfile
import time
import unittest
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import claude_code_records as records  # noqa: E402
import limits  # noqa: E402
import spend  # noqa: E402

NOW = datetime(2027, 1, 1, 12, 16).timestamp()
LIMITS = {
    "weights": {"input": 1, "write": 1.25, "read": 0.1, "output": 5}, "stamp": "test",
    "launch": {"spend": 1000, "agents": 5, "a_minute": 3, "again": 500},
    "agent": {"steps": 10, "spend": 1000, "repeats": 3, "stop": 1.25},
    "run": {"over": 1.5}, "week": {"resets": "Monday 10:00", "keep": 0.1, "allowance": {"fable": 1000}},
    "client": {"five_hour": 90, "seven_day": 92},
}
LEARNED = {f"a{at}": {"kind": "research", "tokens": [100, 0, 0, 0], "calls": 1, "at": at} for at in range(4)}


def call(number: int, tokens: tuple[int, int, int, int] = (100, 0, 0, 0), model: str = "claude-opus-5-6", at: float = NOW) -> dict:
    names = ("input_tokens", "cache_creation_input_tokens", "cache_read_input_tokens", "output_tokens")
    return {"type": "assistant", "timestamp": datetime.fromtimestamp(at, timezone.utc).isoformat().replace("+00:00", "Z"),
            "message": {"id": f"m{number}", "model": model, "usage": dict(zip(names, tokens))}}


def refusal(family: str, resets: str, at: float = NOW) -> dict:
    return {**call(0, at=at), "message": {"id": "r", "model": "<synthetic>", "content": [{"type": "text", "text": f"You've hit your {family} limit · resets {resets} (America/New_York). Run /usage-credits"}]}}


class Place(unittest.TestCase):
    def setUp(self):
        place = tempfile.TemporaryDirectory()
        self.addCleanup(place.cleanup)
        self.place = Path(place.name)

    def record(self, path: str, rows: list[dict], more: bool = False) -> Path:
        file = self.place / path
        file.parent.mkdir(parents=True, exist_ok=True)
        with open(file, "a" if more else "w", encoding="utf-8") as held:
            held.write("".join(json.dumps(row, ensure_ascii=False) + "\n" for row in rows))
        return file


class Measuring(Place):
    def test_a_record_is_read_on_and_a_call_written_again_replaces_itself(self):
        record = self.record("a.jsonl", [call(1), call(1, (100, 0, 0, 10))])
        known = spend.read_on(record, {})
        self.assertEqual((known["calls"], spend.spent(known, LIMITS["weights"])), (1, 150))
        self.record("a.jsonl", [call(1, (100, 0, 0, 20)), call(2)], more=True)
        known = spend.read_on(record, json.loads(json.dumps(known)))
        self.assertEqual((known["calls"], spend.spent(known, LIMITS["weights"])), (2, 300))

    def test_a_line_still_being_written_waits_for_its_end(self):
        record = self.record("a.jsonl", [call(1)])
        with open(record, "a", encoding="utf-8") as held:
            held.write(json.dumps(call(2))[:40])
        known = spend.read_on(record, {})
        self.assertEqual(known["calls"], 1)
        with open(record, "a", encoding="utf-8") as held:
            held.write(json.dumps(call(2))[40:] + "\n")
        self.assertEqual(spend.read_on(record, known)["calls"], 2)

    def test_the_week_counts_every_project_once_and_knows_who_is_out(self):
        self.record("projects/one/s.jsonl", [call(1, model="claude-fable-5-2"), refusal("Fable", "Jan 4, 10am")])
        self.record("projects/two/copy-of-s.jsonl", [call(1, model="claude-fable-5-2"), call(2), call(3, at=NOW - 9 * 86400)])
        for _ in range(2):  # the second time from what was kept
            families, out = spend.this_week(self.place, self.place / "week.json", "Monday 10:00", NOW)
            self.assertEqual(families, {"fable": [100, 0, 0, 0], "opus": [100, 0, 0, 0]})
            self.assertEqual(out, {"fable": datetime(2027, 1, 4, 10).timestamp()})
        self.assertEqual(spend.this_week(self.place, self.place / "week.json", "Monday 10:00", datetime(2027, 1, 4, 11).timestamp()), ({}, {}), "a new week begins empty")

    def test_when_a_limit_resets(self):
        self.assertEqual(spend.resets_at("Jan 4, 10am", NOW), datetime(2027, 1, 4, 10).timestamp())
        self.assertEqual(spend.resets_at("3pm", NOW), datetime(2027, 1, 1, 15).timestamp())
        self.assertEqual(spend.resets_at("2:30am", NOW), datetime(2027, 1, 2, 2, 30).timestamp())
        self.assertEqual(spend.resets_at("Jan 2, 9am", datetime(2026, 12, 30).timestamp()), datetime(2027, 1, 2, 9).timestamp())
        self.assertIsNone(spend.resets_at("soon", NOW))
        self.assertEqual(spend.week_started("Monday 10:00", NOW), datetime(2026, 12, 28, 10).timestamp())

    def test_an_estimate_is_what_three_in_four_of_the_latest_stayed_under(self):
        learned = {f"a{at}": {"kind": "research", "tokens": [at, 0, 0, 0], "at": at} for at in range(1, 101)}
        self.assertEqual(spend.likely("research", learned, LIMITS["weights"]), (96, 20), "the latest twenty are 81 to 100")
        learned["b"] = {"kind": "fork", "tokens": [9999, 0, 0, 0], "at": 200}
        self.assertEqual(spend.likely("fork", learned, LIMITS["weights"])[1], 1)
        self.assertLess(spend.likely("fork", learned, LIMITS["weights"])[0], 9999, "one of a kind is no measure of it")


class Admission(unittest.TestCase):
    def admit(self, plan, week=None, out=None, entries=(), client=None):
        return limits.admit([{"kind": "research", "family": family} for family in plan], LIMITS, LEARNED, week or {}, out or {}, list(entries), client or {}, NOW)

    def refused(self, *given, **more) -> str:
        with self.assertRaises(limits.Refused) as held:
            self.admit(*given, **more)
        return str(held.exception)

    def test_within_the_limits_it_is_admitted_for_what_its_like_spent(self):
        self.assertEqual(self.admit(["opus"] * 3), {"agents": 3, "likely": 300, "families": {"opus": 300}, "waiting": {}, "week_after": None})

    def test_too_many_agents_too_dear_or_too_fast(self):
        self.assertIn("would start 6 agents; the limit for one launch is 5", self.refused(["opus"] * 6))
        dear = {**LIMITS, "launch": {**LIMITS["launch"], "spend": 250}}
        with self.assertRaisesRegex(limits.Refused, "likely to spend"):
            limits.admit([{"kind": "research", "family": "opus"}] * 3, dear, LEARNED, {}, {}, [], {}, NOW)
        self.assertIn("3 launches in the last minute", self.refused(["opus"], entries=[{"event": "admitted", "at": NOW - 5}] * 3))
        self.admit(["opus"], entries=[{"event": "admitted", "at": NOW - 61}] * 3)

    def test_a_family_that_is_out_is_waited_for_unless_a_stage_can_fall_back(self):
        out = {"fable": NOW + 3600}
        self.assertIn("fable is out until", self.refused(["fable"], out=out))
        self.assertEqual(self.admit(["fable", "opus"], out=out)["waiting"], out)

    def test_a_known_allowance_keeps_a_part_for_the_conversation(self):
        self.admit(["fable"], week={"fable": 800})
        self.assertIn("10% is kept for the conversation", self.refused(["fable"], week={"fable": 801}))

    def test_a_usage_window_the_client_reports_as_nearly_full(self):
        nearly = {"rate_limits": {"five_hour": {"used_percentage": 90.0, "resets_at": NOW + 60}}}
        self.assertIn("90% of its five-hour window used", self.refused(["opus"], client=nearly))
        nearly["rate_limits"]["five_hour"]["resets_at"] = NOW - 60
        self.admit(["opus"], client=nearly)


    def test_the_week_is_projected_with_what_one_percent_of_it_was_worth(self):
        at_80 = {"rate_limits": {"seven_day": {"used_percentage": 80, "resets_at": NOW + 60}}}
        self.assertEqual(self.admit(["opus"], week={"opus": 800}, client=at_80)["week_after"], 90, "800 spent is 80%, so 100 more is 10%")
        self.assertIn("which makes it 100%; the limit is 92%", self.refused(["opus"] * 2, week={"opus": 800}, client=at_80))


class Resuming(Place):
    def run_of(self, agents: list[tuple[str, str]], tokens: int = 100) -> records.Run:
        return records.Run("wf_1", self.place, tuple(
            records.Agent(f"a{at}", stage, "opus", state, self.record(f"agent-a{at}.jsonl", [call(at, (tokens, 0, 0, 0))])) for at, (stage, state) in enumerate(agents)))

    def test_a_resume_that_can_run_finished_work_again_is_refused_with_its_price(self):
        run = self.run_of([(f"research:{at}", "done") for at in range(6)] + [("collapse:1", "refused")])
        with self.assertRaises(limits.Refused) as held:
            limits.run_again({"resumeFromRunId": "wf_1"}, [run], LIMITS)
        self.assertIn("6 agents of wf_1 finished", str(held.exception))
        self.assertIn("workflows.py complete wf_1", str(held.exception))

    def test_a_resume_with_little_or_nothing_to_lose_is_let_through(self):
        limits.run_again({"resumeFromRunId": "wf_1"}, [self.run_of([("a", "done"), ("b", "refused")])], LIMITS)
        limits.run_again({"resumeFromRunId": "wf_1"}, [self.run_of([(str(at), "done") for at in range(9)])], LIMITS)
        limits.run_again({"resumeFromRunId": "wf_unknown"}, [], LIMITS)


class Steps(Place):
    def setUp(self):
        super().setUp()
        self.folder = "s/subagents/workflows/wf_run1"
        self.record(f"{self.folder}/agent-x.jsonl", [call(1)])
        self.ledger = limits.Ledger(self.place / "state/ledger.jsonl")

    def step(self, tool="Read", given=None, agent="x"):
        payload = {"agent_id": agent, "tool_name": tool, "tool_input": given, "transcript_path": str(self.place / "s.jsonl")}
        return limits.step(payload, LIMITS, self.ledger, self.place / "state")

    def told(self, answer) -> str:
        return answer["hookSpecificOutput"]["permissionDecisionReason"]

    def test_an_agent_is_told_to_finish_at_its_steps_and_stopped_well_past_them(self):
        answers = [self.step(given=at) for at in range(13)]
        self.assertEqual(answers[:9], [None] * 9)
        self.assertIn("return your result now from what you have", self.told(answers[9]))
        self.assertEqual(answers[12]["continue"], False, "1.25 times ten steps")
        self.assertEqual([one["event"] for one in self.ledger.entries()], ["braked", "stopped"])

    def test_an_agent_far_over_when_first_seen_is_told_before_it_is_stopped(self):
        self.record(f"{self.folder}/agent-x.jsonl", [call(2, (9000, 0, 0, 0))], more=True)
        answers = [self.step(given=at) for at in range(3)]
        self.assertTrue(all("return your result now" in self.told(one) for one in answers[:2]))
        self.assertEqual(answers[2]["continue"], False)

    def test_an_agent_is_told_to_finish_at_its_spend(self):
        self.assertIsNone(self.step(given=1))
        self.record(f"{self.folder}/agent-x.jsonl", [call(2, (950, 0, 0, 0))], more=True)
        self.assertIn("1K weighted tokens", self.told(self.step(given=2)))

    def test_the_same_call_again_and_again_is_braked_and_another_between_is_not(self):
        self.assertEqual([self.step(given="a"), self.step(given="a"), self.step(given="b"), self.step(given="a"), self.step(given="a")], [None] * 5)
        self.assertIn("the same Read call 3 times in a row", self.told(self.step(given="a")))

    def test_a_repeated_call_is_known_though_it_is_described_anew(self):
        # Found live on 2027-01-01: an agent ran one command twelve times, each time with another description.
        answers = [self.step("Bash", {"command": "echo probe", "description": f"Probe {at}"}) for at in range(3)]
        self.assertEqual(answers[:2], [None, None])
        self.assertIn("the same Bash call 3 times in a row", self.told(answers[2]))

    def test_a_run_over_what_it_was_admitted_for_brakes_all_its_agents(self):
        self.ledger.write("admitted", call="t1", likely=200)
        self.ledger.write("started", call="t1", run="wf_run1")
        self.record(f"{self.folder}/agent-y.jsonl", [call(5, (250, 0, 0, 0))])
        self.assertIsNone(self.step(agent="y"))
        self.assertIn("its run has spent", self.told(self.step(agent="x")), "350 is over one and a half times 200")

    def test_handing_in_the_result_is_never_refused_and_the_conversation_is_not_counted(self):
        for at in range(12):
            self.step(given=at)
        self.assertIsNone(self.step(tool="StructuredOutput"))
        self.assertIsNone(limits.step({"tool_name": "Read", "transcript_path": "s.jsonl"}, LIMITS, self.ledger, self.place / "state"))


class Hook(unittest.TestCase):
    def setUp(self):
        self.place = tempfile.TemporaryDirectory()
        self.addCleanup(self.place.cleanup)

    def test_a_payload_is_read_as_utf8_and_answered_in_ascii_whatever_the_console_code_page(self):
        payload = {"tool_name": "Workflow", "tool_input": {"script": "export const meta = {name: 'x'}\nfor (let i = 0; i < 99; i++) await agent('look', {label: '\u010d \u2192 \u201d'})"}, "transcript_path": ""}
        ran = subprocess.run([sys.executable, str(Path(limits.__file__)), "launch"], input=json.dumps(payload, ensure_ascii=False).encode(), capture_output=True,
                             env={**os.environ, "PYTHONUTF8": "0", "PYTHONIOENCODING": "cp1252", "CLAUDE_CONFIG_DIR": self.place.name, "AGENT_LIMITS_STATE": self.place.name})
        answer = json.loads(ran.stdout.decode("ascii"))["hookSpecificOutput"]
        self.assertEqual(answer["permissionDecision"], "deny")
        self.assertIn("would start 99 agents", answer["permissionDecisionReason"])


class Policy(unittest.TestCase):
    def test_the_limits_in_force_are_whole_and_sane(self):
        held = limits.read_limits(limits.LIMITS)
        self.assertEqual(held["version"], 1)
        self.assertEqual({name: set(held[name]) for name in ("weights", "launch", "agent", "run", "client")}, {
            "weights": {"input", "write", "read", "output"}, "launch": {"spend", "agents", "a_minute", "again"},
            "agent": {"steps", "spend", "repeats", "stop"}, "run": {"over"}, "client": {"five_hour", "seven_day"}})
        self.assertLess(held["agent"]["spend"], held["launch"]["spend"])
        spend.week_started(held["week"]["resets"], time.time())


if __name__ == "__main__":
    unittest.main()
