#!/usr/bin/env python3
"""Regressions for the read-closure check."""

import json
import unittest

from check_read_closure import ALLOWANCES, KINDS, ROOT, compare, count_bounded, expected, measure, poam_status

LOG = KINDS["causal_log_page"]
SINCE = KINDS["unstamped_causal_log_page"]
LEDGER = "| ID | Priority | Status | Title |\n|---|---|---|---|\n| POAM-001 | High | Open | a |\n| POAM-002 | High | Closed | b |\n"


class CountTests(unittest.TestCase):
    def test_a_call_is_counted_and_a_longer_identifier_is_not(self):
        self.assertEqual(count_bounded(f"x.{LOG}a);{LOG}b)", LOG), 2)
        self.assertEqual(count_bounded(f"x.my_{LOG}a)", LOG), 0)
        self.assertEqual(count_bounded(f"x.z{LOG}a)", LOG), 0)
        self.assertEqual(count_bounded(LOG, LOG), 1)

    def test_whitespace_does_not_hide_a_call(self):
        split = LOG[:-1] + "\n    (\n"
        self.assertEqual(measure({"rrflow/a/src/x.rs": f"store\n  .{split}0)"}), {("rrflow/a/src/x.rs", "causal_log_page"): 1})

    def test_each_kind_is_counted_on_its_own(self):
        found = measure({"rrd/a/src/x.rs": f"a.{LOG}1); b.{SINCE}0); c.{SINCE}1);", "rrd/a/src/y.rs": "fn quiet() {}"})
        self.assertEqual(found, {("rrd/a/src/x.rs", "causal_log_page"): 1, ("rrd/a/src/x.rs", "unstamped_causal_log_page"): 2})

    def test_the_alternate_name_is_not_also_counted_as_the_plain_one(self):
        alternate = KINDS["alternate_causal_log_page"]
        self.assertEqual(measure({"p.rs": f"x.{alternate}1)"}), {("p.rs", "alternate_causal_log_page"): 1})


class CompareTests(unittest.TestCase):
    def test_equal_counts_pass(self):
        self.assertEqual(compare({("a.rs", "causal_log_page"): 2}, {("a.rs", "causal_log_page"): 2}), [])

    def test_an_unlisted_read_fails(self):
        failures = compare({("rrflow/kv/tests/new.rs", "unstamped_causal_log_page"): 1}, {})
        self.assertEqual(len(failures), 1)
        self.assertIn("is not listed", failures[0])

    def test_a_listed_read_that_is_gone_fails(self):
        self.assertIn("no longer appears", compare({}, {("a.rs", "causal_log_page"): 1})[0])

    def test_a_changed_count_fails(self):
        self.assertIn("appears 3 time(s), listed 2", compare({("a.rs", "causal_log_page"): 3}, {("a.rs", "causal_log_page"): 2})[0])


class ExpectedTests(unittest.TestCase):
    def entry(self, **changes):
        return {"path": "a.rs", "kind": "causal_log_page", "count": 1, "operation": "an oracle", **changes}

    def test_a_good_list_has_no_failures(self):
        listed, failures = expected({"allowed": [self.entry()], "known_deficient": [self.entry(path="b.rs", poam="POAM-001")]}, LEDGER)
        self.assertEqual(failures, [])
        self.assertEqual(listed, {("a.rs", "causal_log_page"): 1, ("b.rs", "causal_log_page"): 1})

    def test_an_entry_needs_an_operation_a_count_and_a_known_kind(self):
        for bad in (self.entry(operation="  "), self.entry(count=0), self.entry(kind="anything")):
            with self.subTest(bad=bad):
                self.assertTrue(expected({"allowed": [bad]}, LEDGER)[1])

    def test_a_use_listed_twice_fails(self):
        self.assertTrue(expected({"allowed": [self.entry(), self.entry()]}, LEDGER)[1])

    def test_a_known_replay_needs_an_open_record(self):
        for poam in ("POAM-002", "POAM-404", ""):
            with self.subTest(poam=poam):
                self.assertTrue(expected({"known_deficient": [self.entry(poam=poam)]}, LEDGER)[1])

    def test_status_is_read_from_the_ledger_row(self):
        self.assertEqual(poam_status(LEDGER, "POAM-001"), "Open")
        self.assertIsNone(poam_status(LEDGER, "POAM-404"))


class RepositoryListTests(unittest.TestCase):
    def test_the_recorded_list_is_well_formed(self):
        allowances = json.loads((ROOT / ALLOWANCES).read_text(encoding="utf-8"))
        ledger = (ROOT / "docs/poam/rrflow-1.0-alpha.md").read_text(encoding="utf-8")
        listed, failures = expected(allowances, ledger)
        self.assertEqual(failures, [])
        self.assertTrue(listed)


if __name__ == "__main__":
    unittest.main()
