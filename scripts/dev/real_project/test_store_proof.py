"""Unit tests for the store proof's record of a run. No engine: the steps are given."""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import store_proof as proof  # noqa: E402


class FakeEngine:
    """Answers the calls the proof makes, and refuses one, as a busy engine did on 2026-12-29."""

    scope = "instance:test"

    def __init__(self):
        self.memories: dict[str, dict] = {}
        self.sent: list[str] = []
        self.miscount = 0

    def call(self, operation, payload, mutation=False, paths=None):
        self.sent.append(operation)
        if operation == "memory-save":
            identity = f"memory-{len(self.memories)}"
            if payload.get("replaces"):
                self.memories[payload["replaces"]]["closed"] = True
            self.memories[identity] = {"memory_id": identity, "body": payload["body"], "closed": False}
            return {"memory": self.memories[identity]}
        if operation == "memory-read":
            return {"memory": self.memories[payload["memory_id"]]}
        if operation == "memory-list":
            return {"memories": [memory for memory in self.memories.values() if not memory["closed"]]}
        if operation == "context-assemble":
            return {"items": [{"identity": f"record:rrflow-memory:{identity}"} for identity in self.memories]}
        if operation == "data-schema-read":
            return {"schema": {"revision": 3, "statements": "TABLE other document SCHEMALESS;\n"}}
        if operation == "query-transaction-execute":
            raise RuntimeError("RRD API 504: deadline_exceeded: deadline exceeded")
        if operation == "developer-feature-list":
            return {"features": [{"feature": "project-branches", "enabled": False, "revision": 0}]}
        if operation == "developer-feature-set":
            return {"changed": True}
        if operation == "project-branches-read":
            return {"repository": True, "head": {"branch": "main"}, "branches": [1, 2], "remote_branches": [1]}
        if operation == "diagnostics-storage-read":
            return {"profile": "rrflow_kv", "observed_at_unix_ms": 1}
        if operation == "metrics-read":
            counted: dict[str, int] = {}
            for name in self.sent[:-1]:
                counted[name] = counted.get(name, 0) + 1
            # A miscount that happens between the two reads, so it shows in their difference.
            if "metrics-read" in self.sent[:-1]:
                counted["memory-list"] = counted.get("memory-list", 0) + self.miscount
            histogram = {"bounds_micros": [], "counts": [], "sum_micros": 9_000, "max_micros": 5_000}
            return {"operations": [{"operation": name, "succeeded": count, "refused": 0, "in_flight": 0,
                                    "duration": histogram} for name, count in sorted(counted.items())],
                    "writer_slot": {"waiting": 0, "held": False, "admitted": 3, "refused": 1,
                                    "wait": histogram, "refused_wait": histogram},
                    "process": {"resident_bytes": 1}}
        raise AssertionError(operation)

    def query(self, text, rows):
        return [{"values": {"n": {"type": "unsigned", "value": 1617}}}] if "COUNT" in text else []


class Steps(unittest.TestCase):
    def setUp(self):
        self.engine = FakeEngine()
        self.steps = {entry["step"]: entry for entry in proof.run_steps(self.engine)}

    def test_a_memory_is_saved_read_back_replaced_and_found(self):
        self.assertTrue(self.steps["memory-read"]["result"]["same_text"])
        self.assertEqual(self.steps["memory-list"]["result"],
                         {"open_memories": 1, "newer_is_open": True, "older_is_open": False})
        self.assertTrue(self.steps["memory-found-by-words"]["result"]["found"])

    def test_a_step_the_engine_refuses_is_written_down_and_the_rest_still_run(self):
        failed = self.steps["row-write"]
        self.assertFalse(failed["ok"])
        self.assertIn("deadline exceeded", failed["error"])
        self.assertIn("milliseconds", failed)
        self.assertTrue(self.steps["project-branches"]["ok"])
        self.assertEqual(self.steps["count-source-parse"]["result"], {"count": 1617})

    def test_a_feature_that_is_off_is_turned_on_before_the_branches_are_read(self):
        self.assertTrue(self.steps["project-branches"]["result"]["feature_turned_on_now"])
        self.assertLess(self.engine.sent.index("developer-feature-set"), self.engine.sent.index("project-branches-read"))

    def test_what_the_engine_counted_is_compared_with_what_was_sent(self):
        measured = self.steps["metrics"]["result"]
        self.assertTrue(measured["engine_counted_what_was_sent"])
        self.assertEqual(measured["by_operation"]["memory-save"], {"sent": 2, "engine_counted": 2})
        self.assertNotIn("metrics-read", measured["by_operation"])
        self.assertEqual(measured["writers"]["longest_wait_ms"], 5.0)

    def test_a_count_that_differs_from_what_was_sent_is_said(self):
        engine = FakeEngine()
        engine.miscount = 1
        steps = {entry["step"]: entry for entry in proof.run_steps(engine)}
        self.assertFalse(steps["metrics"]["result"]["engine_counted_what_was_sent"])

    def test_the_plain_record_says_how_many_steps_held_and_names_the_failure(self):
        text = proof.plain(list(self.steps.values()), "http://127.0.0.1:1", "a project")
        self.assertIn("of 14 steps did what they say", text)
        self.assertIn("FAILED: RuntimeError: RRD API 504", text)
        self.assertIn("| Read that memory back and compare its text | {\"same_text\": true} |", text)


if __name__ == "__main__":
    unittest.main()
