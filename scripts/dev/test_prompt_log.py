#!/usr/bin/env python3
"""Regressions for the owner prompt log."""

import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import prompt_log


def line(**record) -> str:
    return json.dumps(record)


TRANSCRIPT = [
    line(type="user", sessionId="abcdef123", timestamp="2026-11-28T21:16:00.000Z",
         message={"role": "user", "content": "TX should be our time transaction"}),
    line(type="user", sessionId="abcdef123", timestamp="2026-11-28T21:17:00.000Z",
         message={"role": "user", "content": [{"type": "tool_result", "content": "ok"}]}),
    line(type="user", sessionId="abcdef123", timestamp="2026-11-28T21:18:00.000Z", isMeta=True,
         message={"role": "user", "content": "meta"}),
    line(type="queue-operation", operation="enqueue", sessionId="abcdef123", timestamp="2026-11-28T21:19:00.000Z",
         content="wait on the benchmark"),
    line(type="queue-operation", operation="enqueue", sessionId="abcdef123", timestamp="2026-11-28T21:20:00.000Z",
         content="<task-notification>done</task-notification>"),
    line(type="user", sessionId="abcdef123", timestamp="2026-11-29T00:54:00.000Z",
         message={"role": "user", "content": [{"type": "text", "text": "<system-reminder>x</system-reminder>merged?"}]}),
    "not json",
]


class LogTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.patch = mock.patch.object(prompt_log, "CHATS", Path(self.folder.name))
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        self.folder.cleanup()

    def test_only_the_owners_own_words_are_taken_including_queued_messages(self):
        texts = [text for _, _, text in prompt_log.entries_from_transcript(TRANSCRIPT)]
        self.assertEqual(texts, ["TX should be our time transaction", "wait on the benchmark", "merged?"])

    def test_each_day_has_one_file_and_a_second_backfill_adds_nothing(self):
        entries = prompt_log.entries_from_transcript(TRANSCRIPT)
        self.assertEqual(prompt_log.add(entries), 3)
        self.assertEqual(prompt_log.add(entries), 0)
        files = sorted(path.name for path in Path(self.folder.name).iterdir())
        self.assertEqual(files, ["2026-11-28.md", "2026-11-29.md"])
        self.assertIn("wait on the benchmark", (Path(self.folder.name) / "2026-11-28.md").read_text(encoding="utf-8"))

    def test_capture_saves_the_prompt_and_never_fails(self):
        output = io.StringIO()
        with mock.patch("sys.stdout", output):
            self.assertEqual(prompt_log.capture(io.StringIO(json.dumps({"prompt": "go", "session_id": "s1"}))), 0)
            self.assertEqual(prompt_log.capture(io.StringIO("not json")), 0)
        saved = "".join(path.read_text(encoding="utf-8") for path in Path(self.folder.name).iterdir())
        self.assertIn("\n\ngo\n", saved)
        self.assertIn("Owner prompt saved", output.getvalue())
        self.assertIn("not saved", output.getvalue())


if __name__ == "__main__":
    unittest.main()
