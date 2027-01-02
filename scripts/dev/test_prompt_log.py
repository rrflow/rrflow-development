#!/usr/bin/env python3
"""Regressions for the owner prompt log."""

import io
import json
import subprocess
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

    def saved(self) -> str:
        return "".join(path.read_text(encoding="utf-8") for path in Path(self.folder.name).iterdir())

    def test_capture_saves_the_prompt_and_never_fails(self):
        output = io.StringIO()
        with mock.patch("sys.stdout", output):
            self.assertEqual(prompt_log.capture(io.BytesIO(json.dumps({"prompt": "go", "session_id": "s1"}).encode())), 0)
            self.assertEqual(prompt_log.capture(io.BytesIO(b"not json")), 0)
        self.assertIn("\n\ngo\n", self.saved())
        self.assertIn("Owner prompt saved", output.getvalue())
        self.assertIn("not saved", output.getvalue())

    def test_a_line_that_repeats_a_prompt_is_named_and_a_shared_phrase_is_not(self):
        with tempfile.TemporaryDirectory() as directory:
            chats = Path(directory)
            said = "please have every launch checked before it's spent, and the limits in one file for editing"
            (chats / "2027-01-01.md").write_text(
                "# Owner prompts, 2027-01-01 (UTC)\n\n" + prompt_log.render("2027-01-01T00:00:00.000Z", "abc", "Something else entirely.")
                + prompt_log.render("2027-01-01T00:00:01.000Z", "abc", said), encoding="utf-8")
            runs = prompt_log.owner_runs(chats)
        self.assertEqual(prompt_log.quoted(["Asked:", '- "every launch checked before its spent,', 'and the limits" (owner)'], runs),
                         ['- "every launch checked before its spent,'], "found across a line's end and whatever its punctuation")
        self.assertEqual(prompt_log.quoted(["Every launch is checked before it is spent.", "The limits are in one file."], runs), [], "the requirement restated")
        self.assertEqual(prompt_log.quoted(["every launch checked before its spent, and"], runs, lambda run: "spent" in run), [], "the repository already holds it")
        self.assertEqual(prompt_log.words("See docs/a-b.md or https://example.test/x, it's there"), ["see", "or", "its", "there"])

    def test_what_the_base_revision_holds_is_public_already(self):
        folder = Path(self.folder.name)
        (folder / "record.md").write_bytes("# A record \u2192 kept\n\nEvery launch is checked before\nit's spent, by one program.\n".encode("utf-8"))
        for command in (["init", "-q"], ["add", "."], ["-c", "user.name=t", "-c", "user.email=t@example.test", "commit", "-qm", "base"]):
            subprocess.run(["git", *command], cwd=folder, check=True, capture_output=True)
        held = tuple("launch is checked before its spent by one".split())
        self.assertTrue(prompt_log.tracked(held, "HEAD", folder), "across a line's end and whatever its punctuation")
        self.assertFalse(prompt_log.tracked((*held[:-1], "two"), "HEAD", folder))
        with self.assertRaises(subprocess.CalledProcessError):
            prompt_log.tracked(held, "no-such-revision", folder)

    def test_a_subagent_report_is_not_an_owner_prompt(self):
        # 2026-12-02: a subagent's hand-back reached the hook and was saved as the owner's words.
        report = ('<agent-message from="a3370e1131e8a21f0">\n[Subagent hand-back] The text below is the final '
                  'report of a subagent.\n  ## Nightly CI failures\n</agent-message>')
        self.assertIsNone(prompt_log.owner_text(report))
        transcript = [line(type="user", sessionId="abcdef123", timestamp="2026-12-02T15:13:16.468Z",
                           message={"role": "user", "content": report})]
        self.assertEqual(prompt_log.entries_from_transcript(transcript), [])
        with mock.patch("sys.stdout", io.StringIO()):
            prompt_log.capture(io.BytesIO(json.dumps({"prompt": report, "session_id": "s1"}).encode()))
        self.assertEqual(list(Path(self.folder.name).iterdir()), [])

    def test_the_hook_reads_its_utf8_payload_whatever_the_console_code_page(self):
        # Windows gives Python's text stdin the ANSI code page; 2026-12-02 saved "—" as "â€”".
        payload = json.dumps({"prompt": "ORDER BY — OFFSET", "session_id": "s1"}, ensure_ascii=False).encode("utf-8")
        stdin = io.TextIOWrapper(io.BytesIO(payload), encoding="cp1252")
        with mock.patch("sys.stdin", stdin), mock.patch("sys.stdout", io.StringIO()):
            self.assertEqual(prompt_log.main(["capture"]), 0)
        self.assertIn("\n\nORDER BY — OFFSET\n", self.saved())


if __name__ == "__main__":
    unittest.main()
