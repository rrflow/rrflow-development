"""Tests for the client's workflow stubs. The workflows are made here."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import client_stubs  # noqa: E402


class Stubs(unittest.TestCase):
    def setUp(self):
        place = tempfile.TemporaryDirectory()
        self.addCleanup(place.cleanup)
        self.root = Path(place.name)
        research = self.root / ".ai/workflows/research"
        (research / "variants").mkdir(parents=True)
        for name in ("README.md", "workflow.js", "workflow.test.js"):
            (research / name).write_text("x", encoding="utf-8")
        self.variant("research", {})
        self.variant("research-quick", {"lenses": ["fit"]})
        client_stubs.render(self.root)

    def variant(self, name: str, given: dict) -> None:
        (self.root / f".ai/workflows/research/variants/{name}.json").write_text(
            json.dumps({"description": f"What {name} is for", "arguments": given}), encoding="utf-8")

    def test_every_variant_has_its_stub_and_the_form_holds(self):
        self.assertEqual(client_stubs.problems(self.root), [])
        self.assertEqual(client_stubs.render(self.root), [], "a second rendering changes nothing")
        text = (self.root / ".claude/workflows/research-quick.js").read_text(encoding="utf-8")
        self.assertTrue(text.startswith("export const meta = {"), "the client requires the meta block first")
        self.assertIn('"lenses": ["fit"]', text)
        self.assertIn("scriptPath: '.ai/workflows/research/workflow.js'", text)

    def test_a_changed_variant_makes_its_stub_stale(self):
        self.variant("research-quick", {"lenses": ["trend"]})
        self.assertEqual([line.split(";")[0] for line in client_stubs.problems(self.root)], [".claude/workflows/research-quick.js is stale"])

    def test_a_copy_saved_from_the_client_is_named_and_not_removed(self):
        copy = self.root / ".claude/workflows/what we have so far.js"
        copy.write_text("export const meta = {}", encoding="utf-8")
        said = client_stubs.problems(self.root)
        self.assertEqual(len(said), 1)
        self.assertIn("is made by no variant", said[0])
        client_stubs.render(self.root)
        self.assertTrue(copy.exists())

    def test_a_folder_out_of_form_is_named_part_by_part(self):
        research = self.root / ".ai/workflows/research"
        (research / "README.md").unlink()
        (research / "notes.md").write_text("x", encoding="utf-8")
        said = "\n".join(client_stubs.problems(self.root))
        self.assertIn("research has no README.md", said)
        self.assertIn("research/notes.md is not part of a workflow's form", said)


if __name__ == "__main__":
    unittest.main()
