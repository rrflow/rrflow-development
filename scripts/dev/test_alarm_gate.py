"""Unit tests for the alarm gate's decisions. No network and no git: the facts are given."""
from __future__ import annotations

import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import alarm_gate as gate  # noqa: E402

ALARM = gate.Alarm("rrflow/rrflow-development", 678, "Merge blocked: PR #677",
                   "https://example.test/issues/678", "repo/wire-parser")


class PushingTests(unittest.TestCase):
    def test_only_a_push_or_a_pull_request_command_is_looked_at(self):
        for command in ("git push -q -u development repo/x", "cd connectome && git push origin feat/y",
                        "gh pr create --repo a/b --title t", "gh pr merge 5 --auto --merge",
                        "git -C connectome push origin z"):
            self.assertTrue(gate.is_pushing(command), command)
        for command in ("git status", "git fetch development main", "gh pr view 5", "gh pr list",
                        "echo pushing to the remote", "cargo test -p push",
                        'git commit -q -m "the gate refuses it"', "git add -A && git commit -m done",
                        "git log --grep=release", "git commit -m 'words about a push in a message'"):
            self.assertFalse(gate.is_pushing(command), command)

    def test_a_command_that_does_not_push_is_let_through_without_any_check(self):
        self.assertIsNone(gate.gate_output({"tool_name": "Bash", "tool_input": {"command": "git status"}}))
        self.assertIsNone(gate.gate_output({"tool_name": "Read", "tool_input": {"command": "git push"}}))


class RefusalTests(unittest.TestCase):
    def test_an_open_alarm_refuses_a_push_of_other_work(self):
        reason = gate.refusal("git push development repo/new-feature", [ALARM], ["repo/new-feature"], [], [])
        self.assertIn("MERGE ALARM OPEN (1)", reason)
        self.assertIn("issues/678", reason)

    def test_the_alarmed_branch_itself_may_be_pushed_to_repair_it(self):
        self.assertIsNone(gate.refusal("git push development repo/wire-parser", [ALARM], ["main"], [], []))
        self.assertIsNone(gate.refusal("git push", [ALARM], ["repo/wire-parser"], [], []))

    def test_an_alarm_that_names_no_pull_request_refuses_every_push(self):
        red = gate.Alarm("rrflow/rrflow-development", 9, "Main is red: ci", "https://example.test/9", None)
        self.assertIsNotNone(gate.refusal("git push development anything", [red], ["anything"], [], []))

    def test_uncommitted_work_refuses_a_push(self):
        reason = gate.refusal("git push", [], ["repo/x"], ["rrflow: M scripts/a.py"], [])
        self.assertIn("not committed", reason)
        self.assertIn("scripts/a.py", reason)

    def test_what_a_command_prints_is_read_as_utf8_whatever_the_console_code_page(self):
        # A diff that held a character outside the Windows code page came back as nothing, and every push was refused.
        said = gate.run([sys.executable, "-c", "import sys; sys.stdout.buffer.write('a \u00b7 b \u010f \u201d'.encode())"])
        self.assertEqual(said, "a \u00b7 b \u010f \u201d")

    def test_a_line_that_quotes_the_owner_refuses_a_push(self):
        runs = {hash(tuple("this is what the owner said word for word".split()[:gate.prompt_log.RUN]))}
        found = gate.quoted_lines(self.adding("docs/a.md", "> This is what the owner said, word for word"), runs)
        self.assertEqual(found, ["docs/a.md: > This is what the owner said, word for word"])
        self.assertIn("repeat an owner prompt", gate.refusal("git push", [], ["repo/x"], [], [], found))
        self.assertEqual(gate.quoted_lines(self.adding("docs/a.md", "The owner requires it."), runs), [])

    @staticmethod
    def adding(path: str, line: str) -> str:
        return f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -0,0 +1 @@\n+{line}\n"

    def test_code_marked_unfinished_refuses_a_push_and_finished_code_passes(self):
        reason = gate.refusal("gh pr create", [], ["repo/x"], [], ["src/a.rs: later"])
        self.assertIn("marked as unfinished", reason)
        self.assertIsNone(gate.refusal("gh pr create", [], ["repo/x"], [], []))


class UnfinishedTests(unittest.TestCase):
    def diff(self, path: str, added: str) -> str:
        return f"diff --git a/{path} b/{path}\n--- a/{path}\n+++ b/{path}\n@@ -1 +1,2 @@\n context\n+{added}\n"

    def test_markers_are_found_in_added_lines_of_code_only(self):
        marker = "TO" + "DO"
        macro = "to" + "do!()"
        self.assertEqual(gate.unfinished_lines(self.diff("src/a.rs", f"fn later() {{ {macro} }}")),
                         [f"src/a.rs: fn later() {{ {macro} }}"])
        self.assertEqual(len(gate.unfinished_lines(self.diff("scripts/b.py", f"# {marker}: write this"))), 1)
        self.assertEqual(gate.unfinished_lines(self.diff("docs/notes.md", f"{marker}: write this")), [])
        self.assertEqual(gate.unfinished_lines(self.diff("src/a.rs", "let todo_list = load();")), [])

    def test_a_removed_or_untouched_line_is_not_counted(self):
        marker = "FIX" + "ME"
        diff = f"--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,2 +1 @@\n-// {marker} old\n // {marker} context\n"
        self.assertEqual(gate.unfinished_lines(diff), [])


class AlarmReadingTests(unittest.TestCase):
    def test_alarms_are_read_from_both_repositories_with_the_branch_they_name(self):
        def call(arguments, cwd=None):
            if arguments[:3] == ["gh", "issue", "list"]:
                if arguments[4] == "rrflow/rrflow-development":
                    return json.dumps([
                        {"number": 678, "title": "Merge blocked: PR #677", "url": "u1", "labels": [{"name": "merge-blocked"}]},
                        {"number": 5, "title": "An ordinary issue", "url": "u2", "labels": []},
                    ])
                return json.dumps([{"number": 3, "title": "Main is red: Connectome CI", "url": "u3", "labels": []}])
            self.assertEqual(arguments[:4], ["gh", "pr", "view", "677"])
            return json.dumps({"headRefName": "repo/wire-parser"})

        alarms = gate.open_alarms(call)
        self.assertEqual([(alarm.number, alarm.branch) for alarm in alarms], [(678, "repo/wire-parser"), (3, None)])

    def test_the_prompt_hook_shows_an_alarm_to_the_owner_and_to_the_session_and_is_silent_when_clear(self):
        self.assertIsNone(gate.prompt_output([]))
        shown = gate.prompt_output([ALARM])
        self.assertIn("MERGE ALARM OPEN (1)", shown["systemMessage"])
        self.assertEqual(shown["hookSpecificOutput"]["additionalContext"], shown["systemMessage"])
        self.assertEqual(shown["hookSpecificOutput"]["hookEventName"], "UserPromptSubmit")


if __name__ == "__main__":
    unittest.main()
