"""Unit tests for the landing watch's decisions. No network: the facts are given."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import alarm_gate as gate  # noqa: E402
import landing_watch as watch  # noqa: E402

ENGINE, UI = watch.REPOSITORIES
OPEN = watch.PullRequest(UI, 205, "Layers", True, ())
ALARM = gate.Alarm(UI, 202, "Main is red: Connectome CI", "https://example.test/202", None)
GREEN = [watch.MainRun(ENGINE, "green", "https://example.test/e"), watch.MainRun(UI, "green", "https://example.test/u")]


class Verdicts(unittest.TestCase):
    def test_nothing_open_and_a_green_main_is_landed(self):
        self.assertEqual(watch.verdict([], [], GREEN).kind, "landed")

    def test_an_open_pull_request_or_a_running_main_is_waiting(self):
        self.assertEqual(watch.verdict([OPEN], [], GREEN).kind, "waiting")
        running = [GREEN[0], watch.MainRun(UI, "pending", "https://example.test/u")]
        waiting = watch.verdict([], [], running)
        self.assertEqual(waiting.kind, "waiting")
        self.assertIn("main still running", waiting.lines[0])

    def test_a_pull_request_that_will_not_merge_by_itself_is_said(self):
        manual = watch.PullRequest(ENGINE, 9, "By hand", False, ())
        self.assertIn("auto-merge is OFF", watch.verdict([manual], [], GREEN).lines[0])

    def test_an_alarm_a_failed_check_or_a_red_main_is_repair_whatever_else_is_waiting(self):
        failed = watch.PullRequest(UI, 199, "Gate", True, ("Native macos-15", "ci-gate"))
        red = [GREEN[0], watch.MainRun(UI, "red", "https://example.test/run")]
        for pulls, alarms, mains, said in (
            ([OPEN], [ALARM], GREEN, "ALARM: Main is red"),
            ([OPEN, failed], [], GREEN, "FAILED: " + UI + " #199 (Native macos-15, ci-gate)"),
            ([OPEN], [], red, "MAIN IS RED: " + UI + " https://example.test/run"),
        ):
            with self.subTest(said=said):
                found = watch.verdict(pulls, alarms, mains)
                self.assertEqual(found.kind, "repair")
                self.assertTrue(any(said in line for line in found.lines), found.lines)
                self.assertFalse(any(line.startswith("open:") for line in found.lines))


    def test_an_alarm_whose_repair_is_pushed_and_running_is_waited_on_not_repaired_again(self):
        blocked = gate.Alarm(UI, 207, "Merge blocked: PR #205", "https://example.test/207", "feat/x")
        waiting = watch.verdict([OPEN], [blocked], GREEN)
        self.assertEqual(waiting.kind, "waiting")
        self.assertIn("repair pushed, checks running", waiting.lines[0])
        # The same alarm while its pull request still shows a failed check is still a repair.
        failing = watch.PullRequest(UI, 205, "Layers", True, ("ci-gate",))
        self.assertEqual(watch.verdict([failing], [blocked], GREEN).kind, "repair")
        # An alarm for a pull request in the other repository is not excused by this one.
        elsewhere = gate.Alarm(ENGINE, 9, "Merge blocked: PR #205", "https://example.test/9", "repo/y")
        self.assertEqual(watch.verdict([OPEN], [elsewhere], GREEN).kind, "repair")


    def test_an_alarm_whose_pull_request_has_merged_is_closing_not_a_repair(self):
        blocked = gate.Alarm(UI, 207, "Merge blocked: PR #206", "https://example.test/207", "feat/x")
        self.assertEqual(watch.verdict([], [blocked], GREEN).kind, "repair")
        closing = watch.verdict([], [blocked], GREEN, frozenset({(UI, 206)}))
        self.assertEqual(closing.kind, "waiting")
        self.assertIn("the alarm is closing", closing.lines[0])


class Stopping(unittest.TestCase):
    LINES = ("open: " + UI + " #205 Layers",)

    def test_a_session_with_nothing_in_flight_may_stop(self):
        self.assertIsNone(watch.stop_decision("landed", ("done",), False, False))

    def test_work_in_flight_with_nothing_watching_it_holds_the_session(self):
        held = watch.stop_decision("waiting", self.LINES, False, False)
        self.assertEqual(held["decision"], "block")
        self.assertIn("#205", held["reason"])
        self.assertIn("landing_watch.py wait", held["reason"])
        self.assertIn("needs repair", watch.stop_decision("repair", ("ALARM: x",), False, False)["reason"])

    def test_a_running_watch_lets_the_session_stop_and_it_is_told_only_once(self):
        self.assertIsNone(watch.stop_decision("waiting", self.LINES, True, False))
        self.assertIsNone(watch.stop_decision("waiting", self.LINES, False, True))

    def test_a_watch_is_alive_only_while_its_mark_is_fresh(self):
        with tempfile.TemporaryDirectory() as folder:
            mark = Path(folder) / "mark.json"
            self.assertFalse(watch.watcher_alive(1_000.0, mark))
            mark.write_text(json.dumps({"pid": 1, "at": 1_000.0}), encoding="utf-8")
            self.assertTrue(watch.watcher_alive(1_000.0 + watch.MARK_STALE_AFTER_SECONDS - 1, mark))
            self.assertFalse(watch.watcher_alive(1_000.0 + watch.MARK_STALE_AFTER_SECONDS + 1, mark))
            mark.write_text("not json", encoding="utf-8")
            self.assertFalse(watch.watcher_alive(1_000.0, mark))


if __name__ == "__main__":
    unittest.main()
