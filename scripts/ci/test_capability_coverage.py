"""Unit tests for the capability coverage check."""
from __future__ import annotations

import copy
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check_capability_coverage as checker  # noqa: E402

VALID = {
    "contract_version": 1,
    "measured_at": {"revision": "abc1234", "date": "2026-12-05"},
    "statuses": ["built", "partial", "missing", "rejected"],
    "increments": [{"id": "I1", "title": "First", "state": "planned"}],
    "sections": [
        {
            "id": "demo",
            "component": "demo",
            "crate": "rrflow/demo",
            "reference": {"product": "P", "surface": "S", "version": None, "source": ""},
            "capabilities": [
                {
                    "id": "read.one",
                    "group": "read",
                    "capability": "Read one",
                    "reference_term": "READ",
                    "status": "built",
                    "rrflow_form": "READ one",
                    "proof": [{"file": "rrflow/demo/tests/read.rs", "test": "reads_one"}],
                },
                {
                    "id": "read.two",
                    "group": "read",
                    "capability": "Read two",
                    "reference_term": "READ TWO",
                    "status": "missing",
                    "rrflow_form": "",
                    "proof": [],
                    "closes_in": "I1",
                },
            ],
        },
        {"id": "later", "component": "later", "crate": "rrflow/demo", "reference": None, "capabilities": []},
    ],
}


class CapabilityCoverage(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.root = Path(self.directory.name)
        test = self.root / "rrflow/demo/tests/read.rs"
        test.parent.mkdir(parents=True)
        test.write_text("#[test]\nfn reads_one() {}\n", encoding="utf-8")

    def tearDown(self):
        self.directory.cleanup()

    def errors(self, document) -> list[str]:
        path = self.root / checker.LIST
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(json.dumps(document), encoding="utf-8")
        return checker.check(self.root)

    def changed(self, edit) -> list[str]:
        document = copy.deepcopy(VALID)
        edit(document)
        return self.errors(document)

    def row(self, document, index=0):
        return document["sections"][0]["capabilities"][index]

    def test_a_valid_list_passes(self):
        self.assertEqual(self.errors(VALID), [])

    def test_a_proof_naming_no_test_fails(self):
        errors = self.changed(lambda d: self.row(d)["proof"][0].update(test="reads_none"))
        self.assertTrue(any("defines no fn reads_none" in e for e in errors), errors)

    def test_a_proof_in_a_missing_file_fails(self):
        errors = self.changed(lambda d: self.row(d)["proof"][0].update(file="rrflow/demo/gone.rs"))
        self.assertTrue(any("does not exist" in e for e in errors), errors)

    def test_built_without_proof_fails(self):
        errors = self.changed(lambda d: self.row(d).update(proof=[]))
        self.assertTrue(any("needs a proving test" in e for e in errors), errors)

    def test_missing_without_an_increment_fails(self):
        errors = self.changed(lambda d: self.row(d, 1).pop("closes_in"))
        self.assertTrue(any("needs closes_in" in e for e in errors), errors)

    def test_an_undeclared_increment_fails(self):
        errors = self.changed(lambda d: self.row(d, 1).update(closes_in="I9"))
        self.assertTrue(any("no declared increment" in e for e in errors), errors)

    def test_rejected_without_a_reason_fails(self):
        def edit(d):
            self.row(d, 1).update(status="rejected")
            self.row(d, 1).pop("closes_in")
        errors = self.changed(edit)
        self.assertTrue(any("needs a note" in e for e in errors), errors)

    def test_an_unknown_status_fails(self):
        errors = self.changed(lambda d: self.row(d).update(status="done"))
        self.assertTrue(any("unknown status" in e for e in errors), errors)

    def test_a_repeated_capability_fails(self):
        errors = self.changed(lambda d: self.row(d, 1).update(id="read.one"))
        self.assertTrue(any("repeated" in e for e in errors), errors)

    def test_capabilities_without_a_reference_fail(self):
        def edit(d):
            d["sections"][1]["capabilities"] = copy.deepcopy(d["sections"][0]["capabilities"])
        errors = self.changed(edit)
        self.assertTrue(any("no reference" in e for e in errors), errors)

    def test_an_unknown_key_fails(self):
        errors = self.changed(lambda d: self.row(d).update(owner="me"))
        self.assertTrue(any("unknown keys" in e for e in errors), errors)

    def test_the_repository_list_passes(self):
        self.assertEqual(checker.check(), [])


if __name__ == "__main__":
    unittest.main()
