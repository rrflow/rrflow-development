"""Tests for the landing command: what it reads from CI's file, and that nothing is pushed that was not checked."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent))
import land  # noqa: E402

JOB = """
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@abc # v7
        with:
          fetch-depth: 0
      - name: Checks side by side
        run: |
          set -euo pipefail
          # said why
          python3 scripts/a.py
          python3 scripts/b.py
          python3 scripts/b.py --check
      - name: One after another
        if: ${{ env.PACKAGES != '' }}
        env:
          LEVEL: "0"
        run: cargo test $PACKAGES
      - name: Only on a runner
        run: sudo apt-get install -y x
      - name: From the run
        run: echo ${{ github.sha }}
      - name: Into the runner's folder
        run: tar -xzf one.tar.gz -C "$RUNNER_TEMP"
      - name: A condition this cannot tell
        if: ${{ needs.other.result == 'success' }}
        run: true
"""


class Reading(unittest.TestCase):
    def test_checks_are_split_and_what_cannot_run_here_is_named(self):
        told, left = land.commands(JOB, "job", {"PACKAGES": "-p one"})
        self.assertEqual([(command.line, command.group) for command in told], [
            ("python3 scripts/a.py", "scripts/a.py"), ("python3 scripts/b.py", "scripts/b.py"), ("python3 scripts/b.py --check", "scripts/b.py"), ("cargo test $PACKAGES", "job")])
        self.assertEqual(told[-1].env, {"LEVEL": "0"})
        self.assertEqual(left, ["job: Only on a runner", "job: From the run", "job: Into the runner's folder", "job: A condition this cannot tell"])
        self.assertEqual([command.line for command in land.commands(JOB, "job", {})[0]][-1], "python3 scripts/b.py --check", "no crate is named, so none is tested")

    def test_a_job_whose_tools_are_not_here_is_named_and_not_started(self):
        with mock.patch.object(land, "TOOLS", {"actions/checkout": "a-program-nobody-has"}):
            self.assertEqual(land.commands(JOB, "job", {}), ([], ["job, all of it: a-program-nobody-has is not on this machine"]))

    def test_the_process_tests_drive_this_checkouts_engine(self):
        job = """
    steps:
      - name: The receipt of the engine that was kept
        run: node verify.mjs "$HOME/.rrflow-kept/rrflow-build-receipt.json" --binary "$HOME/.rrflow-kept/rrflow"
      - name: The process tests
        run: |
          export RRFLOW_BIN="$HOME/.rrflow-kept/rrflow"
          cargo test process:: -- --ignored
"""
        told, left = land.commands(job, "rrd-process", {"ENGINE": "D:/one/rrflow.exe"})
        self.assertEqual([command.line for command in told], ['export RRFLOW_BIN="D:/one/rrflow.exe"\ncargo test process:: -- --ignored'])
        self.assertEqual(left, ["rrd-process: The receipt of the engine that was kept"])

    def test_staging_the_shipped_engine_is_left_to_a_release_and_its_own_test_is_not(self):
        job = """
    steps:
      - name: The staging program's own test
        run: node --test scripts/engine/build-sidecar.test.mjs
      - name: Stage it
        run: node scripts/engine/build-sidecar.mjs --from "$HOME/.rrflow-kept/rrflow"
      - name: It is the staged one
        run: node scripts/engine/build-sidecar.mjs --check
"""
        told, left = land.commands(job, "native", {"ENGINE": "D:/one/rrflow.exe"})
        self.assertEqual([command.line for command in told], ["node --test scripts/engine/build-sidecar.test.mjs"])
        self.assertEqual(left, ["native: Stage it", "native: It is the staged one"])

    def test_the_tests_of_the_shipped_engine_are_named_and_every_other_process_test_runs(self):
        job = """
    steps:
      - name: The process tests
        run: |
          export RRFLOW_BIN="$HOME/.rrflow-kept/rrflow"
          cargo test --locked rrd::client::process:: -- --ignored
"""
        told, left = land.commands(job, "rrd-process", {"ENGINE": "D:/one/rrflow.exe"})
        self.assertEqual(told[0].line.splitlines()[-1], "cargo test --locked rrd::client::process:: -- --ignored --skip " + " --skip ".join(land.SHIPPED_ENGINE_ONLY))
        self.assertEqual(left, [f"rrd-process: {test}" for test in land.SHIPPED_ENGINE_ONLY])
        self.assertEqual(told[0].group, "native", "both build the app's test program, so they take turns")
        source = "".join(path.read_text(encoding="utf-8") for path in (land.CONNECTOME.folder / "src-tauri/src/rrd/client").rglob("*.rs"))
        if source:  # a checkout without the submodule has nothing to hold the names against
            for test in land.SHIPPED_ENGINE_ONLY:
                self.assertIn(f"fn {test}()", source)

    def test_all_that_a_check_said_is_kept(self):
        with tempfile.TemporaryDirectory() as folder, mock.patch.object(land, "KEPT", Path(folder) / "land"):
            long = "; ".join(f"echo line-{number}" for number in range(land.SHOWN * 2))
            [(_, code, _, said)] = land.run_group([land.Command(f"{long}; exit 3", "one")], Path(folder), {})
            [kept] = (Path(folder) / "land").iterdir()
            self.assertEqual((code, len(said.split())), (3, land.SHOWN * 2))
            self.assertEqual(kept.read_text(encoding="utf-8"), said, "the whole of it, not the lines that are shown")

    def test_the_files_in_force_are_read_whole(self):
        """Every step of the jobs a branch can call for is either run here or named."""
        engine = land.jobs((land.ROOT / land.ENGINE.workflow).read_text(encoding="utf-8"))
        for name in (*land.JOBS.values(), land.ALWAYS):
            with self.subTest(job=name):
                self.assertEqual(len(land.steps(engine[name])), engine[name].count("\n        run:"))
        documents, left = land.commands(engine["docs-policy"], "docs-policy", {})
        self.assertIn("python3 scripts/ci/check_documentation.py", [command.line for command in documents])
        self.assertEqual(left, [])


class Landing(unittest.TestCase):
    """A repository and a GitHub that answer as told, and write down what they were asked."""

    def setUp(self):
        self.asked: list[str] = []
        self.answers = {"branch --show-current": "feat/one", "rev-list --count HEAD..development/main": "0", "rev-list --count development/main..HEAD": "1",
                        "rev-parse HEAD": "abcdef1234567", "rev-parse --short=9 HEAD": "fedcba987", "status --porcelain --untracked-files=no": "",
                        "remote get-url --push development": "https://example.test/one.git", "rev-list --count development/main..abcdef1234567": "0"}
        self.states = [{"state": "OPEN", "mergeable": "UNKNOWN"}, {"state": "OPEN", "mergeable": "MERGEABLE"}, {"state": "MERGED", "mergeable": "UNKNOWN"}]

    def call(self, words, cwd=None):
        said = " ".join(words)
        self.asked.append(said)
        if said.startswith("gh pr view"):
            return json.dumps(self.states.pop(0) if len(self.states) > 1 else self.states[0])
        if said.startswith("gh pr create"):
            return "https://github.com/rrflow/rrflow-development/pull/41\n"
        return self.answers.get(said.removeprefix("git "), "")

    def land(self, failed=(), refused=None) -> str:
        def gate(payload):
            return refused and {"hookSpecificOutput": {"permissionDecisionReason": refused}}
        return land.land(land.ENGINE, "T", "B", checks=lambda *_: list(failed), call=self.call, gate=gate, pause=lambda _: None)

    def pushed(self) -> bool:
        return any(said.startswith("git push") for said in self.asked)

    def test_what_was_checked_is_pushed_merged_and_confirmed(self):
        self.assertEqual(self.land(), "landed: rrflow/rrflow-development #41, abcdef123 is in main at fedcba987; feat/one is deleted here")
        doing = [said for said in self.asked if said.startswith(("git push", "gh pr create", "gh pr merge", "git switch", "git branch -d"))]
        self.assertEqual([said.split(" --repo")[0] for said in doing], ["git push --set-upstream development feat/one:feat/one", "gh pr create", "gh pr merge 41", "git switch main", "git branch -d feat/one"])
        self.assertIn("--match-head-commit abcdef1234567", doing[2])

    def test_nothing_is_pushed_when_a_check_fails_the_gate_refuses_or_main_has_moved(self):
        for how, says in (({"failed": ["a check"]}, "1 checks failed"), ({"refused": "an alarm is open"}, "an alarm is open")):
            with self.subTest(says), self.assertRaisesRegex(land.Stopped, says):
                self.land(**how)
        self.answers["rev-list --count HEAD..development/main"] = "3"
        with self.assertRaisesRegex(land.Stopped, "has moved on"):
            self.land()
        self.answers["branch --show-current"] = "main"
        with self.assertRaisesRegex(land.Stopped, "not on a branch of its own"):
            self.land()
        self.assertFalse(self.pushed())

    def test_a_checkout_that_changed_while_it_was_checked_is_not_pushed(self):
        self.answers["status --porcelain --untracked-files=no"] = " M one.py"
        with self.assertRaisesRegex(land.Stopped, "changed while it was checked"):
            self.land()
        self.assertFalse(self.pushed())

    def test_a_merge_that_github_does_not_confirm_is_not_called_landed(self):
        self.states = [{"state": "OPEN", "mergeable": "MERGEABLE"}]
        with self.assertRaisesRegex(land.Stopped, "pull request 41 is OPEN"):
            self.land()
        self.assertFalse(any(said.startswith("git branch -d") for said in self.asked), "the branch is kept")


if __name__ == "__main__":
    unittest.main()
