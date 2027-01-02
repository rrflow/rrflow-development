"""Tests of the baseline proof. No engine runs: a stand-in answers, and time is counted here."""
from __future__ import annotations

import os
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import load_proof as proof  # noqa: E402
from process_cost import cost  # noqa: E402

SCHEMA = """
diesel::table! {
    use diesel::sql_types::*;

    person (id) {
        id -> Int4,
        #[max_length = 255]
        name -> Varchar,
        bio -> Nullable<Text>,
    }
}

diesel::table! {
    follow (person_id, target_id) {
        person_id -> Int4,
        target_id -> Int4,
    }
}

diesel::joinable!(follow -> person (person_id));
"""


class StandIn:
    """Answers the baseline's reads from plain values; an operation without one does not exist."""

    scope = "instance:test"

    def __init__(self, answers: dict, entries: dict | None = None):
        self.answers, self.entries = answers, entries or {}

    def call(self, operation, payload, mutation=False, paths=None):
        answer = self.answers[operation]
        return answer(payload) if callable(answer) else answer

    def query(self, text, rows):
        offset = int(text.rsplit("OFFSET ", 1)[1])
        text_cell = lambda value: {"type": "string", "value": value} if value else {"type": "null"}  # noqa: E731
        return [{"values": {"path": text_cell(path), "left_out": text_cell(rule)}}
                for path, rule in list(self.entries.items())[offset:offset + rows]]


def stages(states: dict[str, tuple[str, int]], secret: int = 0) -> dict:
    return {"stages": [{"stage": name, "state": state, "done": done, "total": 4, "made": done * 2, "reason": "why"}
                       for name, (state, done) in states.items()],
            "left_out": [{"rule": "vendor-dependencies", "class": "output", "files": 1, "folders": 1},
                         {"rule": "private-keys", "class": "secret", "files": secret, "folders": 0}]}


class Clock:
    def __init__(self):
        self.now = 100.0

    def __call__(self):
        return self.now

    def pause(self, seconds):
        self.now += seconds


class Watching(unittest.TestCase):
    def watched(self, answers, target=5.0, until=110.0, alive=lambda: True):
        clock, line = Clock(), proof.Line("files", "every file", target, "s")
        remaining = iter(answers)

        def ask(_):
            answer = next(remaining)
            if isinstance(answer, Exception):
                raise answer
            return answer

        proof.watch([line], ask, 100.0, until, alive, clock, clock.pause, tell=lambda _: None)
        return line

    def test_a_line_that_holds_in_time_is_met(self):
        line = self.watched([proof.NotYet("1 of 4"), "4 of 4"])
        self.assertEqual((line.state, round(line.found, 1), line.said), ("met", 0.2, "4 of 4"))

    def test_a_line_that_holds_too_late_is_missed_and_says_when(self):
        line = self.watched([proof.NotYet("1 of 4")] * 30 + ["4 of 4"])
        self.assertEqual((line.state, round(line.found, 1)), ("missed", 6.0))

    def test_an_operation_the_engine_has_not_is_not_offered(self):
        line = self.watched([proof.NotOffered("no operation `x`")])
        self.assertEqual((line.state, line.found), ("not offered", None))

    def test_a_refusal_is_asked_again(self):
        self.assertEqual(self.watched([RuntimeError("busy"), "4 of 4"]).state, "met")

    def test_the_end_of_the_time_closes_what_is_open(self):
        line = self.watched([proof.NotYet("2 of 4")] * 100)
        self.assertEqual((line.state, line.found), ("missed", None))
        self.assertIn("the time was up; last: 2 of 4", line.said)

    def test_an_engine_that_ended_closes_what_is_open(self):
        line = self.watched([proof.NotYet("2 of 4")] * 100, alive=lambda: False)
        self.assertIn("the engine ended", line.said)


class Stages(unittest.TestCase):
    def test_all_named_stages_must_be_done(self):
        engine = StandIn({"attunement-progress-read": stages({"text": ("done", 4), "name-links": ("running", 3)})})
        with self.assertRaisesRegex(proof.NotYet, "name-links: 3 of 4 files"):
            proof.stages_done(engine, ("text", "name-links"))
        self.assertIn("text: 4 of 4", proof.stages_done(engine, ("text",)))

    def test_a_stage_the_project_has_no_need_of_says_why(self):
        engine = StandIn({"attunement-progress-read": stages({"tables": ("not_needed", 0)})})
        self.assertEqual(proof.stages_done(engine, ("tables",)), "tables: not needed, why")

    def test_a_stage_that_failed_is_not_waited_for(self):
        engine = StandIn({"attunement-progress-read": stages({"links": ("failed", 1)})})
        with self.assertRaises(proof.NotReached):
            proof.stages_done(engine, ("links",))

    def test_an_unknown_operation_is_told_from_another_missing_key(self):
        with self.assertRaises(proof.NotOffered):
            proof.stages_done(StandIn({}), ("files",))
        with self.assertRaises(KeyError):
            proof.call(StandIn({"database-list": lambda payload: payload["absent"]}), "database-list", {})


class WithAFolder(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.folder = Path(held.name)
        for path in ("README.md", "src/main.rs", "vendor/a/lib.go", ".git/HEAD", ".rrflow/config.toml"):
            (self.folder / path).parent.mkdir(parents=True, exist_ok=True)
            (self.folder / path).write_bytes(b"text\n")

    def test_the_files_of_a_project_are_neither_gits_nor_the_engines(self):
        self.assertEqual(sorted(proof.files_of(self.folder)), ["README.md", "src/main.rs", "vendor/a/lib.go"])

    def test_a_file_is_loaded_or_left_out_by_a_named_rule_above_it(self):
        known = {"README.md": None, "src": None, "src/main.rs": None, "vendor": "vendor-dependencies"}
        said = proof.every_file(StandIn({"attunement-progress-read": stages({})}, known), self.folder)
        self.assertEqual(said, "2 loaded, left out {'vendor-dependencies': 1}, 0 secret, missing 0 []")

    def test_a_file_nobody_mentions_is_missing_unless_it_was_counted_as_secret(self):
        known = {"README.md": None, "vendor": "vendor-dependencies"}
        with self.assertRaisesRegex(AssertionError, "missing 1 .'src/main.rs'"):
            proof.every_file(StandIn({"attunement-progress-read": stages({})}, known), self.folder)
        said = proof.every_file(StandIn({"attunement-progress-read": stages({}, secret=1)}, known), self.folder)
        self.assertIn("1 secret, missing 1 []", said)

    def test_every_loaded_file_needs_a_place_of_its_own_on_the_map(self):
        known = {"README.md": None, "src/main.rs": None, "vendor": "vendor-dependencies"}
        places = [{"label": "README.md", "x": 0.0, "y": 1.0}, {"label": "src/main.rs", "x": 2.0, "y": 1.0}]

        def by_page(payload):
            first = payload["after_reference"] is None
            self.assertEqual(payload.get("map"), None if first else "one")
            return {"places": places[:1] if first else places[1:], "map": "one",
                    "next_after_reference": "a" if first else None}

        self.assertIn("2 places, 0 files without one", proof.vector_map(StandIn({"vector-map-read": by_page}, known)))
        with self.assertRaisesRegex(AssertionError, "1 files without one"):
            proof.vector_map(StandIn({"vector-map-read": {"places": places[:1]}}, known))

    def test_the_graph_needs_the_links_that_are_known_to_be_there(self):
        inside = {"": [{"path": "docs", "form": "folder", "links_out": 0},
                       {"path": "src", "form": "folder", "links_out": 3}],
                  "src": [{"path": "src/main.rs", "form": "file", "links_out": 3}]}
        named_back = ["src/main.rs"]

        def folder(payload):
            return {"children": inside[payload["folder"]], "links": [{"count": 3}], "read_at": 7,
                    "next_after_path": None}

        def links(payload):
            paths = {"imports": ["docs"], "importers": named_back}[payload["direction"]]
            return {"links": [{"path": path} for path in paths], "read_at": 7, "next_after_path": None}

        engine = StandIn({"source-graph-read": folder, "source-file-links-read": links,
                          "attunement-progress-read": stages({"links": ("done", 4)})})
        self.assertIn("3 links between them, 8 in the project; src/main.rs imports 1", proof.graph(engine, 8))
        with self.assertRaisesRegex(AssertionError, "at least 9 are there"):
            proof.graph(engine, 9)
        named_back.clear()
        with self.assertRaisesRegex(AssertionError, "does not name it back"):
            proof.graph(engine, 8)

    def test_found_tables_are_compared_column_for_column(self):
        (self.folder / "schema.rs").write_text(SCHEMA, encoding="utf-8")
        project = {"tables_listed_in": "schema.rs", "tables": 2, "tables_not_listed": ["seen"]}
        person = {"table": "person", "columns": [{"column": "id", "nullable": False},
                                                 {"column": "name", "nullable": False},
                                                 {"column": "bio", "nullable": True}]}
        follow = {"table": "follow", "columns": [{"column": "person_id", "nullable": False},
                                                 {"column": "target_id", "nullable": False}]}

        def engine(*tables):
            listed = {"databases": [{"database": "main", "origin": "declared"}, {"database": "own", "origin": "rrflowdb"}]}
            return StandIn({"database-list": listed,
                            "database-read": {"tables": [*tables, {"table": "seen", "columns": []}]}})

        self.assertEqual(proof.found_tables(engine(person, follow), self.folder, project),
                         "2 tables, 5 columns, all as listed")
        with self.assertRaisesRegex(AssertionError, r"missing \['follow'\]"):
            proof.found_tables(engine(person), self.folder, project)
        person["columns"][2]["nullable"] = False
        with self.assertRaisesRegex(AssertionError, r"other columns \['person'\]"):
            proof.found_tables(engine(person, follow), self.folder, project)

    def test_only_a_clean_clone_made_for_this_is_taken(self):
        with self.assertRaisesRegex(SystemExit, "already installed"):
            proof.refuse_unfit(self.folder, {})
        (self.folder / ".rrflow/config.toml").unlink()
        (self.folder / ".rrflow").rmdir()
        (self.folder / ".git/HEAD").unlink()
        git = ["git", "-c", "user.name=test", "-c", "user.email=test@localhost", "-C", str(self.folder)]
        for arguments in (["init", "-q"], ["add", "-A"], ["commit", "-q", "-m", "one"]):
            subprocess.run([*git, *arguments], check=True, capture_output=True)
        commit = proof.refuse_unfit(self.folder, {"files": 3})
        for project, reason in (({"commit": "0" * 40}, "the targets are for 0000"), ({"files": 4}, "has 3 files")):
            with self.assertRaisesRegex(SystemExit, reason):
                proof.refuse_unfit(self.folder, project)
        self.assertEqual(len(commit), 40)
        (self.folder / "README.md").write_bytes(b"changed\n")
        with self.assertRaisesRegex(SystemExit, "has changes in it"):
            proof.refuse_unfit(self.folder, {})


class Targets(unittest.TestCase):
    def setUp(self):
        self.projects = tomllib.loads(proof.TARGETS.read_text(encoding="utf-8"))["projects"]

    def test_every_project_has_a_target_for_every_line(self):
        for name, project in self.projects.items():
            lines = proof.lines_for(project)
            self.assertEqual(len({line.id for line in lines}), len(lines), name)
            self.assertEqual({line.id for line in lines if line.target is None},
                             {"complete", "graph", "map", "own-database"}
                             | ({"found-tables"} if "tables_listed_in" in project else set()), name)

    def test_the_targets_are_those_of_the_plan(self):
        plan = (proof.TARGETS.parents[3] / ".ai/plans/project-baseline.md").read_text(encoding="utf-8")
        rows = [[cell.strip() for cell in line.strip("|").split("|")] for line in plan.splitlines()
                if line.startswith("| ") and line.count("|") == 6]
        in_plan = {row[0]: (row[2], row[4]) for row in rows}
        for what, name in (("the engine listens", "listening"), ("first files", "first-files"),
                           ("every file and folder", "files"), ("every link from an import", "links"),
                           ("the vector map", "vectors"), ("the project's tables and columns", "tables"),
                           ("all text and names, and the links between names", "text-and-names"),
                           ("an edit is learned", "edit")):
            for cell, project in zip(in_plan[what], ("kubernetes", "rrflow")):
                number, unit = cell.split()
                self.assertEqual(float(number) * {"s": 1, "min": 60}[unit],
                                 self.projects[project]["seconds"][name], f"{project}, {what}")


class Names(unittest.TestCase):
    def setUp(self):
        plan = (proof.TARGETS.parents[3] / ".ai/plans/project-baseline.md").read_text(encoding="utf-8")
        self.first_cells = {heading: re.findall(r"^\| `([a-z-]+)` \|", plan.split(heading, 1)[1].split("\n### ", 1)[0], re.M)
                            for heading in ("### 4.2 ", "### 4.3 ")}

    def test_the_stages_waited_for_are_those_of_the_plan(self):
        waited = {stage for _, names in proof.TIMED.values() for stage in names}
        self.assertEqual(waited, set(self.first_cells["### 4.3 "]))

    def test_the_operations_asked_for_are_those_of_the_plan(self):
        source = Path(proof.__file__).read_text(encoding="utf-8")
        planned = set(self.first_cells["### 4.2 "])
        self.assertEqual({name for name in planned if f'"{name}"' in source}, planned)
        self.assertEqual(len(planned), 9)


class Costs(unittest.TestCase):
    def test_this_process_has_used_memory_and_time(self):
        spent = cost(os.getpid())
        if spent is None:
            self.skipTest("the cost of a process is read on Windows and Linux")
        self.assertGreater(spent.memory_mb, 1)
        self.assertGreaterEqual(spent.peak_mb, spent.memory_mb * 0.5)
        self.assertGreater(spent.processor_seconds, 0)


if __name__ == "__main__":
    unittest.main()
