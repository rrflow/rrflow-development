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
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import claude_code_records as records  # noqa: E402
import limits  # noqa: E402
import spend  # noqa: E402

NOW = datetime(2027, 1, 1, 12, 16).timestamp()
M = 1_000_000
# A million new tokens of opus cost one dollar here, so that a cost can be read off a call.
PRICES = {"opus": {"input": 1, "write": 1.25, "write_hour": 2, "read": 0.1, "output": 5}, "fable": {"input": 2, "write": 2.5, "write_hour": 4, "read": 0.1, "output": 10}}
LIMITS = {
    "prices": PRICES, "stamp": "test",
    "launch": {"spend": 1000, "agents": 5, "a_minute": 3, "again": 500},
    "agent": {"steps": 10, "spend": 1000, "repeats": 3, "hand_in": 0.75, "stop": 1.25},
    "run": {"over": 1.5}, "week": {"resets": "Monday 10:00", "keep": 0.1, "allowance": {"fable": 1000}},
    "client": {"five_hour": 90, "seven_day": 92}, "conversation": {"large": 300_000},
}


def learned_from(*costs: float, kind: str = "research", family: str = "opus") -> dict:
    return {f"{kind}{family}{at}": {"kind": kind, "families": {family: [cost * M / PRICES[family]["input"], 0, 0, 0, 0]}, "calls": 1, "at": at} for at, cost in enumerate(costs)}


LEARNED = {**learned_from(100, 100, 100, 100), **learned_from(100, 100, 100, family="fable")}


def call(number: int, cost: float = 100, model: str = "claude-opus-5-6", at: float = NOW, usage: dict | None = None) -> dict:
    """A model call as the client records it, of this cost in opus' new input, or with a usage of its own."""
    return {"type": "assistant", "timestamp": datetime.fromtimestamp(at, timezone.utc).isoformat().replace("+00:00", "Z"),
            "message": {"id": f"m{number}", "model": model, "usage": usage or {"input_tokens": int(cost * M)}}}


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
    def cost(self, known: dict) -> float:
        return spend.dollars(known["families"], PRICES)

    def test_every_kind_of_token_has_its_own_price_on_its_own_model(self):
        usage = {"input_tokens": M, "cache_creation_input_tokens": 5 * M, "cache_read_input_tokens": 10 * M, "output_tokens": M, "cache_creation": {"ephemeral_5m_input_tokens": 4 * M, "ephemeral_1h_input_tokens": M}}
        self.assertEqual(records.tokens(usage), [M, 4 * M, M, 10 * M, M])
        self.assertEqual(spend.dollars({"opus": records.tokens(usage)}, PRICES), 1 + 4 * 1.25 + 2 + 10 * 0.1 + 5)
        # Found in the records on 2027-01-01: 37 calls with nothing in the whole and all of it in the parts.
        self.assertEqual(records.tokens({"input_tokens": 0, "cache_read_input_tokens": 0, "iterations": [usage, usage]}), [2 * M, 8 * M, 2 * M, 20 * M, 2 * M])
        self.assertEqual(spend.dollars({"fable": [M, 0, 0, 0, 0]}, PRICES), 2)
        self.assertEqual(spend.dollars({"newer": [M, 0, 0, 0, 0]}, PRICES), 2, "a model without a price is counted at the dearest, not as nothing")

    def test_a_record_is_read_on_and_a_call_written_again_replaces_itself(self):
        record = self.record("a.jsonl", [call(1, 90), call(1, 100)])
        known = spend.read_on(record, {})
        self.assertEqual((known["calls"], self.cost(known)), (1, 100))
        self.record("a.jsonl", [call(1, 200), call(2, 100)], more=True)
        known = spend.read_on(record, json.loads(json.dumps(known)))
        self.assertEqual((known["calls"], self.cost(known)), (2, 300))

    def test_what_was_kept_in_another_form_is_read_again_from_the_start(self):
        record = self.record("a.jsonl", [call(1), call(2)])
        known = {**spend.read_on(record, {}), "kinds": ["input", "output"], "families": {"opus": [1, 2]}}
        self.assertEqual(self.cost(spend.read_on(record, known)), 200)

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
        self.record("projects/two/copy-of-s/subagents/workflows/wf_1/agent-a.jsonl", [call(4, 50)])
        for _ in range(2):  # the second time from what was kept
            week = spend.this_week(self.place, self.place / "week.json", "Monday 10:00", NOW)
            self.assertEqual(week.families(), {"fable": [100 * M, 0, 0, 0, 0], "opus": [150 * M, 0, 0, 0, 0]})
            self.assertEqual(week.tokens["agents"], {"opus": [50 * M, 0, 0, 0, 0]})
            self.assertEqual(week.calls, {"conversations": 2, "agents": 1})
            self.assertEqual(week.out, {"fable": datetime(2027, 1, 4, 10).timestamp()})
        later = spend.this_week(self.place, self.place / "week.json", "Monday 10:00", datetime(2027, 1, 4, 11).timestamp())
        self.assertEqual((later.families(), later.out), ({}, {}), "a new week begins empty")

    def test_when_a_limit_resets(self):
        self.assertEqual(spend.resets_at("Jan 4, 10am", NOW), datetime(2027, 1, 4, 10).timestamp())
        self.assertEqual(spend.resets_at("3pm", NOW), datetime(2027, 1, 1, 15).timestamp())
        self.assertEqual(spend.resets_at("2:30am", NOW), datetime(2027, 1, 2, 2, 30).timestamp())
        self.assertEqual(spend.resets_at("Jan 2, 9am", datetime(2026, 12, 30).timestamp()), datetime(2027, 1, 2, 9).timestamp())
        self.assertIsNone(spend.resets_at("soon", NOW))
        self.assertEqual(spend.week_started("Monday 10:00", NOW), datetime(2026, 12, 28, 10).timestamp())

    def test_one_percent_is_worth_what_was_spent_between_two_reports(self):
        self.assertEqual(spend.percent_worth(80, 1600, []), 20)
        self.assertEqual(spend.percent_worth(80, 1600, [{"used": 78, "spent": 1500}]), 20, "too near each other to tell more than the whole week")
        self.assertEqual(spend.percent_worth(80, 1600, [{"used": 40, "spent": 600}, {"used": 79, "spent": 1590}]), 25, "15 percent were used where this machine does not see")
        self.assertIsNone(spend.percent_worth(3, 50, []))

    def test_an_estimate_is_what_three_in_four_of_the_latest_like_agents_stayed_under(self):
        self.assertEqual(spend.likely("research", "opus", learned_from(*range(1, 101)), PRICES), 96, "the latest twenty are 81 to 100")
        both = {**learned_from(5, 5, 5), **learned_from(50, 50, 50, family="fable")}
        self.assertEqual([spend.likely("research", name, both, PRICES) for name in ("opus", "fable")], [5, 50])
        small = {**learned_from(900, 900, 900), **learned_from(1, 1, 1, kind="web-fetch")}
        self.assertEqual([spend.likely("web-fetch", name, small, PRICES) for name in ("opus", "fable")], [1, 2], "a kind that never ran on the model is known by its own, at that model's price")
        self.assertEqual(spend.likely("fork", "opus", {**small, **learned_from(9999, kind="fork")}, PRICES), 900, "one of a kind is no measure of it")


class Admission(Place):
    def admit(self, plan, spent=None, out=None, held=None, entries=(), client=None, **changed):
        week = spend.Week({"agents": {name: [cost * M / PRICES[name]["input"], 0, 0, 0, 0] for name, cost in (spent or {}).items()}}, {}, out or {})
        plan = [one if isinstance(one, dict) else {"kind": "research", "family": one} for one in plan]
        return limits.admit(plan, {**LIMITS, **changed}, LEARNED, week, held or {}, list(entries), client or {}, NOW)

    def refused(self, *given, **more) -> str:
        with self.assertRaises(limits.Refused) as held:
            self.admit(*given, **more)
        return str(held.exception)

    def test_within_the_limits_it_is_admitted_for_what_its_like_spent(self):
        self.assertEqual(self.admit(["opus"] * 3), {"agents": 3, "dollars": 300, "families": {"opus": 300}, "waiting": {}, "week_after": None, "ceiling": {}, "stages": {}})

    def test_a_workflow_that_gives_its_agents_limits_is_admitted_for_no_more_than_those(self):
        given = lambda minutes, amount: {"steps": 20, "minutes": minutes, "spend": amount}
        plan = [{"kind": "research", "family": "opus", "limits": given(7, 60)}] * 2 + [{"kind": "research", "family": "fable", "limits": given(7, 250)}, {"kind": "verify", "family": "opus", "limits": given(4, 30)}]
        held = self.admit(plan)
        self.assertEqual(held["families"], {"opus": 150, "fable": 100}, "like agents took 100 each: the two of opus are held to 60 and 30")
        self.assertEqual(held["ceiling"], {"spend": 400, "minutes": 11}, "the agents of a stage work side by side, the stages one after another")
        self.assertEqual(held["stages"], {"research/opus": given(7, 60), "research/fable": given(7, 250), "verify/opus": given(4, 30)})

    def test_too_many_agents_too_dear_or_too_fast(self):
        self.assertIn("would start 6 agents; the limit for one launch is 5", self.refused(["opus"] * 6))
        self.assertIn("likely to spend $300 at list price; the limit for one launch is $250", self.refused(["opus"] * 3, launch={**LIMITS["launch"], "spend": 250}))
        self.assertIn("3 launches in the last minute", self.refused(["opus"], entries=[{"event": "admitted", "at": NOW - 5}] * 3))
        self.admit(["opus"], entries=[{"event": "admitted", "at": NOW - 61}] * 3)

    def test_a_family_that_is_out_is_waited_for_unless_a_stage_can_fall_back(self):
        out = {"fable": NOW + 3600}
        self.assertIn("fable is out until", self.refused(["fable"], out=out))
        self.assertEqual(self.admit(["fable", "opus"], out=out)["waiting"], out)

    def test_a_known_allowance_keeps_a_part_for_the_conversation(self):
        self.admit(["fable"], spent={"fable": 800})
        self.assertIn("10% is kept for the conversation", self.refused(["fable"], spent={"fable": 801}))

    def test_a_usage_window_the_client_reports_as_nearly_full(self):
        nearly = {"rate_limits": {"five_hour": {"used_percentage": 90.0, "resets_at": NOW + 60}}}
        self.assertIn("90% of its five-hour window used", self.refused(["opus"], client=nearly))
        nearly["rate_limits"]["five_hour"]["resets_at"] = NOW - 60
        self.admit(["opus"], client=nearly)

    def test_the_week_is_projected_with_what_one_percent_of_it_was_worth(self):
        at_80 = {"rate_limits": {"seven_day": {"used_percentage": 80, "resets_at": NOW + 60}}}
        self.assertEqual(self.admit(["opus"], spent={"opus": 800}, client=at_80)["week_after"], 90, "800 spent is 80%, so 100 more is 10%")
        self.assertIn("which makes it 100%; the limit is 92%", self.refused(["opus"] * 2, spent={"opus": 800}, client=at_80))

    def test_two_launches_that_fit_alone_and_not_together(self):
        # Found by the research run's critic on 2027-01-01: each was given the room that the other had been admitted for.
        self.admit(["fable"], spent={"fable": 750})
        self.assertIn("launches under way have yet to spend about $100", self.refused(["fable"], spent={"fable": 750}, held={"fable": 100}))
        at_80 = {"rate_limits": {"seven_day": {"used_percentage": 80, "resets_at": NOW + 60}}}
        self.assertIn("which makes it 100%", self.refused(["opus"], spent={"opus": 800}, held={"opus": 100}, client=at_80))

    def test_while_the_brake_is_failing_nothing_is_started(self):
        failing = [{"event": "failed", "command": "step", "at": NOW - 30, "why": "PermissionError: week.json"}] * 3
        self.assertIn("the brake failed 3 times in the last ten minutes, last with PermissionError", self.refused(["opus"], entries=failing))
        self.admit(["opus"], entries=failing[:2])
        self.admit(["opus"], entries=[{**one, "at": NOW - 700} for one in failing])

    def test_a_launch_under_way_holds_what_it_has_yet_to_spend(self):
        admitted = {"event": "admitted", "at": NOW - 300, "call": "t1", "dollars": 200, "families": {"opus": 150, "fable": 50}}
        begun = {"event": "started", "at": NOW - 299, "call": "t1", "run": "wf_1"}
        spend.save(self.place / "wf_1.a.json", {"spent": 50})

        def held(entries, now=NOW, working=True):
            return limits.still_to_spend(entries, self.place, now, lambda run, at, now: limits.has_ended(None, at, now) if run is None else not working)
        self.assertEqual(held([admitted, begun]), {"opus": 112.5, "fable": 37.5}, "a quarter of it was spent")
        self.assertEqual(held([admitted, begun], working=False), {})
        self.assertEqual(held([admitted, {**begun, "ended": True}]), {})
        self.assertEqual(held([admitted]), {"opus": 150, "fable": 50}, "its start is not written down yet")
        self.assertEqual(held([admitted], now=NOW + 400), {}, "and never was")


class Resuming(Place):
    def run_of(self, agents: list[tuple[str, str]], cost: float = 100) -> records.Run:
        return records.Run("wf_1", self.place, tuple(
            records.Agent(f"a{at}", stage, "opus", state, self.record(f"agent-a{at}.jsonl", [call(at, cost)])) for at, (stage, state) in enumerate(agents)))

    def test_a_resume_that_can_run_finished_work_again_is_refused_with_its_price(self):
        run = self.run_of([(f"research:{at}", "done") for at in range(6)] + [("collapse:1", "refused")])
        with self.assertRaises(limits.Refused) as held:
            limits.run_again({"resumeFromRunId": "wf_1"}, [run], LIMITS)
        self.assertIn("6 agents of wf_1 finished, for $600 at list price", str(held.exception))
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

    def ask(self, tool="Read", given=None, agent="x", now=None):
        payload = {"agent_id": agent, "tool_name": tool, "tool_input": given, "transcript_path": str(self.place / "s.jsonl")}
        return limits.step(payload, LIMITS, self.ledger, self.place / "state", now or time.time())

    def step(self, tool="Read", given=None, agent="x", cost=0, now=None):
        """One more answer of the agent's model, and the call it makes."""
        self.answers = getattr(self, "answers", 1) + 1
        self.record(f"{self.folder}/agent-{agent}.jsonl", [call(self.answers, cost)], more=True)
        return self.ask(tool, given, agent, now)

    def told(self, answer) -> str:
        return answer["hookSpecificOutput"]["permissionDecisionReason"]

    def test_an_agent_is_told_to_finish_at_its_steps_and_stopped_well_past_them(self):
        answers = [self.step(given=at) for at in range(12)]
        self.assertEqual(answers[:8], [None] * 8, "the first step was in the record before the first call")
        self.assertIn("return your result now from what you have", self.told(answers[8]))
        self.assertEqual(answers[11]["continue"], False, "1.25 times ten steps")
        self.assertEqual([one["event"] for one in self.ledger.entries()], ["braked", "stopped"])

    def test_the_calls_of_one_step_count_as_one_and_are_told_as_one(self):
        # Found on 2027-01-01: agents made up to 18 calls in one step, and five refusals in one step would have stopped them.
        self.assertEqual([self.ask(given=at) for at in range(18)], [None] * 18)
        self.step(cost=9000)
        self.assertTrue(all("return your result now" in self.told(self.ask(given=at)) for at in range(18)))
        self.assertEqual([one["event"] for one in self.ledger.entries()], ["braked"])

    def test_an_agent_far_over_when_first_seen_is_told_before_it_is_stopped(self):
        answers = [self.step(given=at, cost=9000) for at in range(3)]
        self.assertTrue(all("return your result now" in self.told(one) for one in answers[:2]))
        self.assertEqual(answers[2]["continue"], False)

    def test_an_agent_is_told_to_finish_at_its_spend(self):
        self.assertIsNone(self.step(given=1))
        self.assertIn("3 of 10 steps, $1,050 of $1,000 at list price", self.told(self.step(given=2, cost=950)))

    def test_an_agent_is_held_to_what_its_workflow_gave_its_stage_and_model(self):
        self.ledger.write("admitted", call="t1", dollars=900, ceiling={"spend": 900}, stages={
            "research/opus": {"steps": 8, "minutes": 20, "spend": 400}, "research/fable": {"steps": 8, "minutes": 20, "spend": 800}})
        self.ledger.write("started", call="t1", run="wf_run1")
        started = time.time()
        for agent, model, spent, minutes, said in (("a", "opus", 250, 1, "$350 of $400"), ("b", "fable", 250, 1, None), ("c", "fable", 0, 15.5, "15.5 of 20.0 minutes"), ("d", "sonnet", 250, 1, None)):
            with self.subTest(agent=agent):
                self.record(f"{self.folder}/agent-{agent}.jsonl", [call(f"{agent}1")])
                self.record(f"{self.folder}/agent-{agent}.meta.json", [{"description": "research:storage:fit (opus)" if agent == "a" else "research:storage:fit", "model": model}])
                self.ask(agent=agent)
                answer = self.step(agent=agent, cost=spent, now=started + 60 * minutes)
                self.assertEqual(answer, None) if said is None else self.assertIn(said, self.told(answer))
                (self.place / f"state/wf_run1.{agent}.json").unlink()

    def test_the_same_call_again_and_again_is_braked_and_another_between_is_not(self):
        self.assertEqual([self.step(given="a"), self.step(given="a"), self.step(given="b"), self.step(given="a"), self.step(given="a")], [None] * 5)
        self.assertIn("the same Read call 3 times in a row", self.told(self.step(given="a")))

    def test_an_agent_that_goes_in_a_circle_of_two_or_three_calls_is_braked(self):
        for way in ("ab", "abc"):
            with self.subTest(way=way):
                agent = f"x{len(way)}"
                answers = [self.step(given=given, agent=agent) for given in way * 3]
                self.assertEqual(answers[:-1], [None] * (len(answers) - 1))
                self.assertIn(f"the same {len(way)} calls 3 times in a row", self.told(answers[-1]))
        self.assertEqual(limits.circle(list("abacab"), 3), 0)

    def test_a_repeated_call_is_known_though_it_is_described_anew(self):
        # Found live on 2027-01-01: an agent ran one command twelve times, each time with another description.
        answers = [self.step("Bash", {"command": "echo probe", "description": f"Probe {at}"}) for at in range(3)]
        self.assertEqual(answers[:2], [None, None])
        self.assertIn("the same Bash call 3 times in a row", self.told(answers[2]))

    def test_a_run_over_what_it_was_admitted_for_brakes_all_its_agents(self):
        self.ledger.write("admitted", call="t1", dollars=200)
        self.ledger.write("started", call="t1", run="wf_run1")
        self.record(f"{self.folder}/agent-y.jsonl", [call(5, 250)])
        self.assertIsNone(self.step(agent="y"))
        self.assertIn("its run has spent $350 at list price and may spend $300", self.told(self.step(agent="x")))

    def test_a_run_with_a_ceiling_is_held_to_it_and_the_status_line_says_how_far_it_is(self):
        self.ledger.write("admitted", call="t1", what="research", dollars=200, ceiling={"spend": 330, "minutes": 25})
        self.ledger.write("started", call="t1", run="wf_run1")
        self.record(f"{self.folder}/agent-y.jsonl", [call(5, 250)])
        self.assertIsNone(self.step(agent="y"))
        self.assertIn("may spend $330", self.told(self.step(agent="x")))
        entries = self.ledger.entries()
        self.assertEqual(limits.progress("wf_run1", entries, self.place / "state", entries[0]["at"] + 720), "research: 12.0 of 25.0 minutes, $350 of $330 at list price")
        self.assertEqual(limits.progress("wf_other", entries, self.place / "state", NOW), "")

    def test_handing_in_the_result_is_never_refused_and_the_conversation_is_not_counted(self):
        for at in range(12):
            self.step(given=at)
        self.assertIsNone(self.step(tool="StructuredOutput"))
        self.assertIsNone(limits.step({"tool_name": "Read", "transcript_path": "s.jsonl"}, LIMITS, self.ledger, self.place / "state", NOW))


class Seen(Place):
    """What the status line says, from the payload the client gave it on 2027-01-01."""
    PAYLOAD = {"model": {"id": "claude-opus-5-6"}, "rate_limits": {"seven_day": {"used_percentage": 80, "resets_at": NOW + 60}},
               "context_window": {"current_usage": {"input_tokens": 0, "output_tokens": 8, "cache_creation_input_tokens": 50_000, "cache_read_input_tokens": 450_000}},
               "prompt_cache": {"warm": True, "ttl": "1h", "expires_at": datetime(2027, 1, 1, 13, 16).timestamp()}}

    def setUp(self):
        super().setUp()
        self.ledger = limits.Ledger(self.place / "state/ledger.jsonl")
        home = mock.patch.object(limits, "HOME", self.place)
        home.start()
        self.addCleanup(home.stop)
        self.record("projects/one/s.jsonl", [call(1, 1600)])

    def line(self, **changed) -> str:
        return limits.line({**self.PAYLOAD, **changed}, LIMITS, self.ledger, self.place / "state", NOW)

    def test_it_says_what_is_left_and_what_the_conversation_costs_at_every_step(self):
        self.assertEqual(self.line(), "week 80%, about $400 left | this conversation 500K tokens (large): $0.05 a step, $1.00 once it is cold at 13:16")

    def test_each_new_report_of_the_week_is_kept_once_with_what_had_been_spent(self):
        with mock.patch.object(limits.time, "time", lambda: NOW):
            self.line(), self.line()
            self.line(rate_limits={"seven_day": {"used_percentage": 81, "resets_at": NOW + 60}})
        self.assertEqual([(one["used"], one["spent"]) for one in self.ledger.entries()], [(80, 1600), (81, 1600)])

    def test_that_the_limiter_itself_failed_comes_first(self):
        with mock.patch.object(limits.time, "time", lambda: NOW - 60):
            self.ledger.write("failed", command="step", why="KeyError: 'kinds'")
        self.assertTrue(self.line().startswith("LIMITER FAILED 1 times in a day, last: step: KeyError: 'kinds' | "), self.line())

    def test_what_was_started_is_tied_to_what_it_was_admitted_for(self):
        for answer, held in ({"status": "async_launched", "agentId": "a7"}, ("a7", False)), ({"status": "completed", "agentId": "a8", "content": "wf_notthis1"}, ("a8", True)), ("Run ID: wf_12ab34cd-5ef", ("wf_12ab34cd-5ef", False)):
            limits.started({"tool_use_id": "t", "tool_response": answer}, self.ledger)
            entry = self.ledger.entries()[-1]
            self.assertEqual((entry["run"], entry["ended"]), held)


class Hook(Place):
    def asked(self, command: str, payload: dict) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, str(Path(limits.__file__)), command], input=json.dumps(payload, ensure_ascii=False).encode(), capture_output=True,
                              env={**os.environ, "PYTHONUTF8": "0", "PYTHONIOENCODING": "cp1252", "CLAUDE_CONFIG_DIR": str(self.place), "AGENT_LIMITS_STATE": str(self.place)})

    def test_a_payload_is_read_as_utf8_and_answered_in_ascii_whatever_the_console_code_page(self):
        payload = {"tool_name": "Workflow", "tool_input": {"script": "export const meta = {name: 'x'}\nfor (let i = 0; i < 99; i++) await agent('look', {label: '\u010d \u2192 \u201d'})"}, "transcript_path": ""}
        answer = json.loads(self.asked("launch", payload).stdout.decode("ascii"))["hookSpecificOutput"]
        self.assertEqual(answer["permissionDecision"], "deny")
        self.assertIn("would start 99 agents", answer["permissionDecisionReason"])

    def test_a_line_that_cannot_be_made_says_so_and_is_written_down(self):
        self.assertIn(b"LIMITER FAILED", self.asked("line", {"rate_limits": "not a table"}).stdout)
        self.assertEqual([one["command"] for one in limits.Ledger(self.place / "ledger.jsonl").entries()], ["line"])


class Policy(unittest.TestCase):
    def test_the_limits_in_force_are_whole_and_sane(self):
        held = limits.read_limits(limits.LIMITS)
        self.assertEqual(held["version"], 2)
        self.assertEqual({name: set(held[name]) for name in ("launch", "agent", "run", "client", "conversation")}, {
            "launch": {"spend", "agents", "a_minute", "again"}, "agent": {"steps", "spend", "repeats", "hand_in", "stop"},
            "run": {"over"}, "client": {"five_hour", "seven_day"}, "conversation": {"large"}})
        for name, price in held["prices"].items():
            self.assertEqual(set(price), set(records.KINDS), name)
            self.assertTrue(price["read"] < price["input"] < price["write"] < price["write_hour"] < price["output"], name)
        self.assertLess(held["agent"]["spend"], held["launch"]["spend"])
        spend.week_started(held["week"]["resets"], time.time())


if __name__ == "__main__":
    unittest.main()
