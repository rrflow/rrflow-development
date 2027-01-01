"""Unit tests for the landing watch's decisions. No network: the facts are given."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import alarm_gate as gate  # noqa: E402
import landing_watch as watch  # noqa: E402

ENGINE, UI = watch.REPOSITORIES
OPEN = watch.PullRequest(UI, 205, "Layers", True, ())
ALARM = gate.Alarm(UI, 202, "Main is red: Connectome CI", "https://example.test/202", None)
GREEN = [watch.MainRun(ENGINE, "green", "https://example.test/e"), watch.MainRun(UI, "green", "https://example.test/u")]


class Verdicts(unittest.TestCase):
    def test_landed_is_said_only_of_what_was_seen_open_and_github_says_has_merged(self):
        merged = watch.Gone("MERGED", f"{ENGINE} #717 Agent workflows as c25dc96e8")
        landed = watch.verdict([], [], GREEN, gone=[merged])
        self.assertEqual(landed.kind, "landed")
        self.assertIn("merged: " + merged.said, landed.lines)
        # Found on 2027-01-01: a watch that began before its pull request was opened found nothing open, said
        # "landed", and the pull request was reported as merged while its checks were still running.
        self.assertEqual(watch.verdict([], [], GREEN).kind, "nothing")

    def test_a_branch_pushed_and_not_yet_opened_is_waited_for(self):
        waiting = watch.verdict([], [], GREEN, unopened=[f"{ENGINE} tooling/x"])
        self.assertEqual((waiting.kind, waiting.lines), ("waiting", (f"pushed, and no pull request yet: {ENGINE} tooling/x",)))

    def test_a_pull_request_closed_without_merging_is_a_repair(self):
        closed = watch.Gone("CLOSED", f"{ENGINE} #9 By hand")
        found = watch.verdict([], [], GREEN, gone=[closed, watch.Gone("MERGED", "another")])
        self.assertEqual((found.kind, found.lines), ("repair", (f"CLOSED WITHOUT MERGING: {ENGINE} #9 By hand",)))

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


class Looking(unittest.TestCase):
    """One watch over several looks, with GitHub answering as it did."""

    def test_what_was_open_and_is_gone_is_asked_after(self):
        answers = {"open": [OPEN], "state": "OPEN"}
        with (mock.patch.object(watch, "open_pull_requests", lambda: answers["open"]), mock.patch.object(gate, "open_alarms", lambda: []),
              mock.patch.object(watch, "main_runs", lambda: GREEN), mock.patch.object(watch, "without_pull_request", lambda pulls: []),
              mock.patch.object(gate, "run", lambda arguments, cwd=None: json.dumps({"state": answers["state"], "mergeCommit": {"oid": "c25dc96e8aa"}}))):
            seen: dict = {}
            self.assertEqual(watch.look(seen).kind, "waiting")
            answers["open"] = []
            behind = watch.look(seen)
            self.assertEqual(behind.kind, "waiting", "the list is behind: the pull request itself is still open")
            self.assertIn("open, though not listed", behind.lines[0])
            answers["state"] = "MERGED"
            self.assertEqual(watch.look(seen).lines[0], f"merged: {UI} #205 Layers as c25dc96e8")
            answers["state"] = "CLOSED"
            self.assertEqual(watch.look(seen).kind, "repair")
            self.assertEqual(watch.look().kind, "nothing", "a look of its own remembers nothing")


class Stopping(unittest.TestCase):
    LINES = ("open: " + UI + " #205 Layers",)

    def test_a_session_with_nothing_in_flight_may_stop(self):
        for kind in ("landed", "nothing"):
            self.assertIsNone(watch.stop_decision(kind, ("done",), False, False))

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
