#!/usr/bin/env python3
"""Regressions for the pull-request admission check."""

import dataclasses
import unittest

from check_pr_governance import (
    MAX_AGE_DAYS,
    MAX_LINES,
    Facts,
    advisories,
    evaluate,
    generated_line_count,
)


def facts(**overrides) -> Facts:
    base = dict(number=10, author="agent", base_ref="main", changed_files=3, changed_lines=120,
                merge_base_age_days=0.5)
    base.update(overrides)
    return Facts(**base)


class GovernanceTests(unittest.TestCase):
    def test_a_small_fresh_single_pull_request_is_admitted(self):
        self.assertEqual(evaluate(facts()), [])

    def test_an_empty_diff_is_refused(self):
        self.assertTrue(any("changes no files" in v for v in evaluate(facts(changed_files=0, changed_lines=0))))

    def test_a_stacked_pull_request_is_refused(self):
        self.assertTrue(any("no stacks" in v for v in evaluate(facts(base_ref="agent/other"))))

    def test_size_is_advisory_and_never_blocks_a_complete_package(self):
        big = facts(changed_lines=MAX_LINES + 1)
        self.assertEqual(evaluate(big), [])
        self.assertTrue(any("hand-written changed lines" in a for a in advisories(big)))
        self.assertEqual(advisories(facts(changed_lines=MAX_LINES)), [])

    def test_generated_lines_do_not_count_as_hand_written(self):
        numstat = "\n".join([
            "120\t30\tsdks/python/src/rrd_client/generated/endpoints.py",
            "10\t2\teval/schemas/storage-manifest-v1.json",
            "5\t5\tCargo.lock",
            "40\t1\trrd/engine/src/engine/context.rs",
            "-\t-\tdocs/evidence/image.png",
        ])
        self.assertEqual(generated_line_count(numstat), 172)
        mostly_generated = facts(changed_lines=MAX_LINES + 100, generated_lines=200)
        self.assertEqual(advisories(mostly_generated), [])

    def test_how_many_pull_requests_are_open_is_not_a_fact_the_check_holds(self):
        # Owner, 2026-12-08: the cap on open pull requests is removed. The
        # check cannot refuse on a count it never reads.
        names = {field.name for field in dataclasses.fields(Facts)}
        self.assertFalse({"open_pull_requests", "labels", "created_at"} & names)
        self.assertFalse(any("open" in violation for violation in evaluate(facts())))

    def test_a_stale_branch_is_refused_even_when_small(self):
        stale = facts(merge_base_age_days=MAX_AGE_DAYS + 0.1)
        self.assertTrue(any("Merge main into the branch first" in v for v in evaluate(stale)))
        self.assertEqual(evaluate(facts(merge_base_age_days=MAX_AGE_DAYS)), [])

    def test_every_violation_is_reported_at_once(self):
        violations = evaluate(facts(changed_files=0, changed_lines=MAX_LINES + 50, base_ref="dev",
                                    merge_base_age_days=10))
        self.assertEqual(len(violations), 3, "size is an advisory, so it is not among the violations")


class LiveFactsCases(unittest.TestCase):
    def test_facts_read_the_live_pull_request_not_the_frozen_event(self):
        import tempfile
        from pathlib import Path
        from unittest.mock import patch
        import check_pr_governance as governance

        event = {"pull_request": {"number": 7, "user": {"login": "stale"}}}
        live = {"number": 7, "user": {"login": "owner"}, "base": {"ref": "main", "sha": "b"},
                "head": {"sha": "h"}, "changed_files": 3, "additions": 10, "deletions": 2}
        calls = []

        def fake_json(url, token):
            calls.append(url)
            return live
        numstat = "8\t0\tsdks/go/generated/endpoints.go\n"
        with patch.object(governance, "github_json", side_effect=fake_json), \
                patch.object(governance, "merge_base_age_days", return_value=0.5), \
                patch.object(governance, "diff_numstat", return_value=numstat):
            facts = governance.facts_from_github(event, "rrflow/rrflow-development", None, Path(tempfile.gettempdir()))
        self.assertEqual(facts.author, "owner")
        self.assertEqual(facts.changed_lines, 12)
        self.assertEqual(facts.generated_lines, 8)
        self.assertEqual(len(calls), 1, "only the pull request itself is read; the list of open ones is not")
        self.assertTrue(calls[0].endswith("/pulls/7"))


if __name__ == "__main__":
    unittest.main()
