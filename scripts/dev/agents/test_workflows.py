"""Tests for the workflows program and the reader of the client's records. No client, no agent: the records are made here."""
from __future__ import annotations

import json
import os
import sys
import tempfile
import time
import unittest
from datetime import datetime, timezone
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import claude_code_records as records  # noqa: E402
import trace as traces  # noqa: E402  (this folder's own, not Python's)
import workflows  # noqa: E402

LIMIT = "You've hit your Fable limit · resets Jan 4, 10am"
DECISIONS = [{"id": "one", "title": "First", "question": "Which?", "avenues": [{}, {}]},
             {"id": "two", "title": "Second", "question": "How?", "avenues": [{}, {}]}]
CAPTURE = {"requirement": "The requirement.", "decisions": DECISIONS}
FOUND = {"avenues": [{"evidence": [{"claim": "c"}, {"claim": "d"}]}], "ranking": ["a", "b"], "not_checked": ["x"]}
RANKED = {"options": [{"rank": 1, "title": "A | B", "why": "It fits. It is small.", "trend": "rising"}], "fold_back": "Take A."}


class Client:
    """A client's records for one project, as the client writes them."""

    def __init__(self, home: Path, root: Path):
        self.home, self.root = home, root
        self.session = records.records_folder(root, home) / "session"
        self.calls: list[dict] = []

    def call(self, run: str, given: dict) -> None:
        number = f"call-{len(self.calls)}"
        self.calls += [{"message": {"content": [{"type": "tool_use", "name": "Workflow", "id": number, "input": given}]}},
                       {"message": {"content": [{"type": "tool_result", "tool_use_id": number, "content": [{"type": "text", "text": f"Run ID: {run}\n"}]}]}}]
        self.session.parent.mkdir(parents=True, exist_ok=True)
        self.session.with_suffix(".jsonl").write_text("\n".join(map(json.dumps, self.calls)), encoding="utf-8")

    def run(self, run: str, agents: list[tuple[str, object]], age: float = 0) -> None:
        """Agents as (label, outcome): a result, `LIMIT`, or None for one that has not finished."""
        folder = self.session / "subagents" / "workflows" / run
        folder.mkdir(parents=True, exist_ok=True)
        journal = [{"type": "launched"}]
        for number, (label, outcome) in enumerate(agents):
            one = f"a{number}"
            journal.append({"type": "started", "key": f"k{number}", "agentId": one, "label": label})
            usage = {"input_tokens": 1, "cache_creation_input_tokens": 100, "cache_read_input_tokens": 1000, "output_tokens": 10}
            rows = [{"type": "assistant", "message": {"id": "m1", "usage": usage}}, {"type": "assistant", "message": {"id": "m1", "usage": usage}}]
            if outcome == LIMIT:
                rows.append({"type": "assistant", "message": {"id": "m2", "content": [{"type": "text", "text": LIMIT}]}})
            elif outcome is not None:
                journal.append({"type": "result", "key": f"k{number}", "agentId": one, "result": outcome})
            record = folder / f"agent-{one}.jsonl"
            record.write_text("\n".join(json.dumps(row, ensure_ascii=False) for row in rows), encoding="utf-8")
            record.with_suffix(".meta.json").write_text(json.dumps({"model": "opus"}), encoding="utf-8")
            os.utime(record, (time.time() - age, time.time() - age))
        (folder / "journal.jsonl").write_text("\n".join(map(json.dumps, journal)) + "\nnot a line of JSON\n", encoding="utf-8")


class WithRecords(unittest.TestCase):
    def setUp(self):
        place = tempfile.TemporaryDirectory()
        self.addCleanup(place.cleanup)
        self.root = Path(place.name) / "project"
        research = self.root / ".ai/workflows/research"
        research.mkdir(parents=True)
        (research / "workflow.js").write_text("const r = [{ lens: 'fit' }, { lens: 'trend' }]", encoding="utf-8")
        stub = self.root / ".claude/workflows/research-quick.js"
        stub.parent.mkdir(parents=True)
        stub.write_text("return await workflow({ scriptPath: 'x' },\n  Object.assign({\"lenses\": [\"fit\"]}, args))", encoding="utf-8")
        self.client = Client(Path(place.name) / "home", self.root)

    def only(self, run: str) -> records.Run:
        return next(one for one in records.runs(self.root, time.time(), self.client.home) if one.id == run)


class Runs(WithRecords):
    def test_an_agent_is_done_refused_working_or_stopped(self):
        self.client.run("wf_1", [("capture", CAPTURE), ("research:one:fit", LIMIT), ("research:one:trend", None)])
        states = {stage: agent.state for stage, agent in self.only("wf_1").latest().items()}
        self.assertEqual(states, {"capture": "done", "research:one:fit": "refused", "research:one:trend": "working"})
        self.client.run("wf_2", [("capture", None)], age=records.QUIET_SECONDS + 1)
        self.assertEqual(self.only("wf_2").state(), "stopped")

    def test_a_second_attempt_stands_for_its_stage_and_a_replay_does_not_hide_a_result(self):
        self.client.run("wf_1", [("research:one:fit", LIMIT), ("research:one:fit (opus)", FOUND), ("research:one:trend", FOUND), ("research:one:trend", None)])
        self.assertEqual({stage: agent.state for stage, agent in self.only("wf_1").latest().items()},
                         {"research:one:fit": "done", "research:one:trend": "done"})

    def test_the_arguments_are_the_variants_with_the_launch_laid_over_them(self):
        self.client.run("wf_1", [("capture", CAPTURE)])
        self.client.call("wf_1", {"name": "research-quick", "args": {"request": "r", "max_decisions": 1}})
        self.assertEqual(workflows.arguments(self.only("wf_1"), self.root), {"lenses": ["fit"], "request": "r", "max_decisions": 1})
        self.client.run("wf_2", [("capture", CAPTURE)])
        self.client.call("wf_2", {"scriptPath": str(self.root / ".claude/workflows/research-quick.js"), "args": "typed as text"})
        self.assertEqual(workflows.arguments(self.only("wf_2"), self.root), {"lenses": ["fit"], "request": "typed as text"})


class Pages(WithRecords):
    def test_it_shows_what_there_is_before_the_end(self):
        self.client.run("wf_1", [("capture", CAPTURE), ("research:one:fit", FOUND), ("research:one:trend", FOUND), ("collapse:one", RANKED),
                                 ("research:two:fit", FOUND), ("research:two:trend", None)])
        run = self.only("wf_1")
        text = workflows.page(run, workflows.results(run, {}))
        self.assertIn("5 finished, 1 working", text)
        self.assertIn("| 1 | A \\| B | It fits. It is small. | rising |", text, "a bar inside a cell is escaped")
        self.assertIn("Claims: not yet checked.", text)
        self.assertIn("Not ranked yet. Each finished researcher's own order, best first:", text)
        self.assertIn("| fit | a, b |", text)

    def test_it_shows_what_a_check_refuted_and_what_that_changes(self):
        verdicts = {"ranking_holds": False, "change": "B comes first.", "verdicts": [
            {"claim_id": "k1", "verdict": "refuted", "evidence": "e", "corrected": "It was 12, not 21."}, {"claim_id": "k2", "verdict": "confirmed", "evidence": "e"}]}
        self.client.run("wf_1", [("capture", CAPTURE), ("collapse:one", RANKED), ("verify:one", verdicts)])
        run = self.only("wf_1")
        text = workflows.page(run, workflows.results(run, {}))
        self.assertIn("Claims: 1 confirmed, 1 refuted; the ranking does not hold as it stands.", text)
        self.assertIn("**What the check changes.** B comes first.", text)
        self.assertIn("- Refuted: It was 12, not 21.", text)

    def test_a_long_text_is_cut_at_a_sentence(self):
        self.assertEqual(workflows.brief("One is short. Two is rather longer than that. Three.", 20), "One is short.")


class Records(WithRecords):
    def test_a_record_has_every_claim_with_its_source_and_verdict_and_no_path_of_the_machine(self):
        root = str(self.root)
        ranked = {**RANKED, "options": [{"rank": 1, "title": "A", "why": f"See {root}{os.sep}rrflow{os.sep}a.rs:3.", "trend": "rising", "first_step": "Build it."}],
                  "key_claims": [{"id": "k1", "claim": "It is 21.", "source": self.root.as_posix() + "/rrflow/b.rs:1"}, {"id": "k2", "claim": "c", "source": "https://example.test, 2026-12-01"}],
                  "agreement": ["all agree"], "disagreement": [], "unverified": ["a source behind a login"], "measurements": [{"what": "w", "how": "h", "settles": "s"}]}
        verdicts = {"ranking_holds": True, "verdicts": [{"claim_id": "k1", "verdict": "refuted", "evidence": "C:\\Users\\someone\\.claude\\x.jsonl says so", "corrected": "It is 12."}]}
        text = workflows.record(DECISIONS[0], ranked, verdicts, ["fit", "trend"], "One question", "rrflow://x/y", "2027-01-01", self.root)
        self.assertNotIn(root, text)
        self.assertNotIn(self.root.as_posix(), text)
        self.assertIn(f"See rrflow{os.sep}a.rs:3.", text)
        self.assertIn("| It is 21. | rrflow/b.rs:1 | refuted |", text)
        self.assertIn("| c | https://example.test, 2026-12-01 | not checked |", text)
        self.assertIn("- It is 12.", text)
        self.assertIn("**First step here.** Build it.", text)
        self.assertEqual(workflows.public("in C:\\Users\\someone\\.claude\\x.jsonl, line 3", self.root), "in a record on the development machine, line 3")


class Completion(WithRecords):
    def complete(self, agents, given=None):
        self.client.run("wf_1", agents)
        run, folder = self.only("wf_1"), self.root / ".ai/runs/wf_1"
        asked = given or {"request": "r"}
        whole, files, kept = workflows.completion(run, asked, workflows.results(run, asked), ["fit", "trend"], folder)
        return workflows.write_completion(folder, run.id, whole, files), whole, kept

    def test_what_finished_is_kept_and_the_rest_is_left_to_run(self):
        script, whole, kept = self.complete([("capture", CAPTURE), ("research:one:fit", FOUND), ("research:one:trend (opus)", FOUND),
                                             ("collapse:one", LIMIT), ("research:two:fit", LIMIT)])
        self.assertEqual(kept, ["capture", "research:one:fit", "research:one:trend"])
        entry = whole["finished"]["research"]["one"]["fit"]
        self.assertEqual((entry["avenues"], entry["evidence"], entry["not_checked"]), (1, 2, ["x"]))
        self.assertEqual(json.loads(Path(entry["file"]).read_text(encoding="utf-8")), FOUND)
        self.assertEqual(workflows.inside(script), whole, "a completion that stops can itself be completed")

    def test_a_collapse_made_while_a_lens_was_missing_is_not_kept(self):
        _, whole, _ = self.complete([("capture", CAPTURE), ("research:one:fit", FOUND), ("collapse:one", RANKED), ("verify:one", {"verdicts": []}),
                                     ("research:two:fit", FOUND), ("research:two:trend", FOUND), ("collapse:two", RANKED)])
        self.assertEqual(list(whole["finished"]["collapse"]), ["two"])
        self.assertEqual(whole["finished"]["verify"], {})

    def test_what_an_earlier_completion_kept_is_carried_on(self):
        earlier = {"capture": CAPTURE, "research": {"one": {"fit": {"file": "C:/kept/one.fit.json", "avenues": 1, "evidence": 2, "not_checked": []}}}}
        _, whole, kept = self.complete([("research:one:trend", FOUND)], {"request": "r", "finished": earlier})
        self.assertEqual(kept, ["capture", "research:one:fit", "research:one:trend"])
        self.assertEqual(whole["finished"]["research"]["one"]["fit"]["file"], "C:/kept/one.fit.json")


class Traces(WithRecords):
    PRICES = {"opus": {"input": 1, "write": 2, "write_hour": 3, "read": 0.5, "output": 10}}

    def agent(self, run: str, number: int, label: str, outcome: object, began: float, steps: list[tuple[float, int]]) -> None:
        """An agent that gave an answer at each of `steps`, seconds after it began, with that many calls in it."""
        folder = self.client.session / "subagents" / "workflows" / run
        folder.mkdir(parents=True, exist_ok=True)
        rows = [{"type": "user", "timestamp": self.at(began - 900), "message": {"content": "a line of the session that started the run"}}]
        for step, (after, calls) in enumerate(steps):
            usage = {"input_tokens": 1_000_000, "cache_read_input_tokens": 2_000_000, "output_tokens": 100_000}
            # The client writes one line for each part of an answer, each with the whole answer's tokens.
            rows += [{"type": "assistant", "timestamp": self.at(began + after), "message": {"id": f"{label}-{step}", "model": "claude-opus-5-6", "usage": usage, "content": [{"type": "tool_use", "name": "Read"}]}} for _ in range(max(1, calls))]
            rows.append({"type": "user", "timestamp": self.at(began + after + 10), "message": {"content": "what the tools said"}})
        record = folder / f"agent-a{number}.jsonl"
        record.write_text("\n".join(map(json.dumps, rows)), encoding="utf-8")
        record.with_suffix(".meta.json").write_text(json.dumps({"model": "opus", "description": label}), encoding="utf-8")
        os.utime(record.with_suffix(".meta.json"), (began, began))
        with open(folder / "journal.jsonl", "a", encoding="utf-8") as journal:
            journal.write(json.dumps({"type": "started", "key": f"k{number}", "agentId": f"a{number}", "label": label}) + "\n")
            journal.write(json.dumps({"type": "result", "key": f"k{number}", "agentId": f"a{number}", "result": outcome}) + "\n")

    @staticmethod
    def at(moment: float) -> str:
        return datetime.fromtimestamp(moment, timezone.utc).strftime("%Y-%m-%dT%H:%M:%S.000Z")

    def setUp(self):
        super().setUp()
        start = float(int(time.time()) - 3600)
        self.agent("wf_1", 0, "capture", CAPTURE, start, [(60, 3), (120, 1)])
        self.agent("wf_1", 1, "research:one:fit", {**FOUND, "avenues": [{"evidence": [{"claim": "c", "verified": True}, {"claim": "d"}]}]}, start + 120, [(30, 1), (60, 1), (290, 2)])
        self.agent("wf_1", 2, "research:one:trend", FOUND, start + 120, [(50, 1)])
        run = self.only("wf_1")
        self.trace = traces.measure(run, self.PRICES, workflows.results(run, {}), {"minutes": 25, "spend": 35, "request": "not kept"})

    def test_a_trace_says_when_each_stage_ran_what_it_did_and_what_it_cost(self):
        capture, research = self.trace["stages"]
        self.assertEqual((capture["stage"], capture["agents"], capture["steps"], capture["calls"]), ("capture", 1, 2, {"Read": 4}), "an answer with three calls is one step")
        self.assertEqual((capture["from_minute"], capture["to_minute"]), (0.0, 2.2), "the lines of the session that started it are not the agent's")
        self.assertEqual((research["agents"], research["from_minute"], research["longest"], research["steps"]), (2, 2.0, 5.0, 2))
        self.assertEqual(capture["dollars"], 2 * (1 + 2 * 0.5 + 0.1 * 10), "each answer counts once however many lines it has")
        self.assertEqual((self.trace["minutes"], self.trace["dollars"], self.trace["held_to"]), (7.0, 18.0, {"minutes": 25, "spend": 35}))

    def test_the_hours_before_a_run_was_taken_up_again_are_not_its_own(self):
        self.assertEqual(traces.busy([(0, 120), (60, 180), (7200, 7260)]), 4.0)
        self.assertEqual(traces.busy([]), 0.0)

    def test_it_counts_what_was_brought_back_and_keeps_no_text_of_the_run(self):
        self.assertEqual({name: self.trace["found"][name] for name in ("decisions", "evidence", "opened_at_its_source", "ranked")}, {"decisions": 2, "evidence": 4, "opened_at_its_source": 1, "ranked": 0})
        (self.root / traces.KEPT).parent.mkdir(parents=True)
        for _ in range(2):
            traces.keep(self.root, self.trace)
        self.assertEqual(traces.kept(self.root), [self.trace], "a run that is kept again takes its own place")
        written = (self.root / traces.KEPT).read_text(encoding="utf-8")
        for said in ("not kept", "The requirement.", "Which?", str(self.root)):
            self.assertNotIn(said, written)
        self.assertIn("wf_1", traces.compared([self.trace]))
        self.assertIn("7.0 minutes of 25, $18.00 of $35 at list price, 3 agents", traces.text(self.trace))


class Plans(unittest.TestCase):
    def test_a_plan_shows_every_stage_with_what_it_may_take_before_anything_starts(self):
        held = workflows.limits.read_limits(workflows.limits.LIMITS)
        said = workflows.planned("research", {"request": "r", "minutes": 10, "spend": 12, "max_decisions": 1}, held, {})
        for stage in ("capture", "research", "collapse", "verify", "synthesis", "critic"):
            self.assertRegex(said, rf"(?m)^{stage}\b")
        self.assertRegex(said, r"held to 10 minutes and \$1[12]")


if __name__ == "__main__":
    unittest.main()
