#!/usr/bin/env python3
"""Load a real project into an engine, and say when each thing of the baseline was there.

    python scripts/dev/real_project/load_proof.py --engine target/release/rrflow.exe \
        --project kubernetes --folder <a clean clone made for this> --out <folder>

The outcome and its plan are `.ai/plans/project-baseline.md`; what must hold, and by when, is
`load_targets.toml` beside this file. The program adds the project the way Connectome does
(`install plan`, `install apply`, `serve`), signs in as the project's operator, and asks the served
engine, through public operations only, until each thing holds or the time is up. It then reads the
graph, the map and the tables, edits one file, writes into a database, kills the engine and opens it
again.

Every line ends as one of four: `met`; `missed`, with what was found; `not offered`, when the engine
has no such operation; `not reached`, when something before it did not happen. The exit code is 0 only
when every line is met.

It needs a clone of its own. A folder with changes in it, or one that is already installed, is refused.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import time
import tomllib
from dataclasses import asdict, dataclass
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from process_cost import cost  # noqa: E402
from supply_vectors import PAGE, Engine, value_of  # noqa: E402

TARGETS = Path(__file__).resolve().with_name("load_targets.toml")
EDITED_FILE = "README.md"
DERIVED_COLLECTION = "source-files"
DATABASE = "baseline_proof"
DATABASE_ROWS = 1_000
IDLE_SECONDS = 20

# The timed lines, in the order a person sees them, and the stages of the load that each stands for.
TIMED = {
    "listening": ("the engine listens", ()),
    "first-files": ("the first files are there", ()),
    "files": ("every file and folder", ("files",)),
    "links": ("every link from an import", ("links",)),
    "tables": ("the project's tables and columns", ("tables",)),
    "vectors": ("the vectors and their map", ("vectors",)),
    "text-and-names": ("all text and names, and the links between names", ("text", "name-links")),
}


class NotYet(Exception):
    """Not there so far; the text says how far it is."""


class NotOffered(Exception):
    """The engine has no operation for this."""


class NotReached(Exception):
    """Something that had to come first did not happen."""


@dataclass
class Line:
    """One thing that must hold, what was found, and whether that is enough."""

    id: str
    what: str
    target: float | None = None
    unit: str = ""
    found: float | None = None
    state: str = "open"
    said: str = ""

    def settle(self, found: float | None, said: str) -> None:
        self.found, self.said = found, said
        self.state = "met" if self.target is None or (found is not None and found <= self.target) else "missed"

    def close(self, state: str, said: str) -> None:
        self.state, self.said = state, said[:300]

    def text(self) -> str:
        found = "" if self.found is None else f"{self.found:.1f} {self.unit}"
        target = "" if self.target is None else f"(at most {self.target:g} {self.unit})"
        return f"{self.state:12} {self.what:48} {found:>12} {target:20} {self.said}"


def call(engine, operation: str, payload: dict, mutation: bool = False) -> dict:
    """One public operation. The client knows every operation of the engine it was generated with."""
    try:
        return engine.call(operation, {"scope": engine.scope, **payload}, mutation)
    except KeyError as unknown:
        if unknown.args == (operation,):
            raise NotOffered(f"no operation `{operation}`") from None
        raise


def pages(engine, operation: str, payload: dict, items: str, after: str, state: str | None = None):
    """Every item of a read that answers by page, all from the state that the first page names."""
    position, seen = None, {}
    while True:
        page = call(engine, operation, {**payload, **seen, after: position})
        yield from page[items]
        position = page.get(f"next_{after}")
        if position is None:
            return
        if state:
            seen = {state: page[state]}


def stages_done(engine, names: tuple[str, ...]) -> str:
    """What the named stages of the load have done, once all of them have ended."""
    stages = {stage["stage"]: stage for stage in call(engine, "attunement-progress-read", {})["stages"]}
    said = []
    for name in names:
        stage = stages.get(name) or {"state": "waiting", "done": 0, "total": None}
        count = (f"{name}: {stage['done']} of {'?' if stage['total'] is None else stage['total']} files, "
                 f"{stage.get('made', 0)} made")
        if stage["state"] == "failed":
            raise NotReached(f"{count}, failed: {stage.get('reason')}")
        if stage["state"] == "not_needed":
            said.append(f"{name}: not needed, {stage.get('reason')}")
            continue
        if stage["state"] != "done":
            raise NotYet(f"{count}, {stage['state']}")
        said.append(count)
    return "; ".join(said)


def first_files(engine) -> str:
    rows = engine.query(f"FROM record:source-tree-entry AT VALID {int(time.time() * 1000)} KNOWN HEAD "
                        "PROJECT path LIMIT 1", 1)
    if not rows:
        raise NotYet("no file yet")
    return f"first: {value_of(rows[0], 'path')}"


def watch(lines: list[Line], ask, since: float, until: float, alive, clock=time.time, pause=time.sleep,
          tell=print) -> None:
    """Asks for each open line in turn, until it holds, cannot hold, or the time is up."""
    while waiting := [line for line in lines if line.state == "open"]:
        for line in waiting:
            try:
                said = ask(line.id)
                line.settle(clock() - since, said)
            except NotOffered as reason:
                line.close("not offered", str(reason))
            except NotReached as reason:
                line.close("not reached", str(reason))
            except Exception as reason:  # a busy engine refuses, and is asked again
                line.said = str(reason)[:300]
            if line.state != "open":
                tell(line.text())
        ended = None if alive() else "the engine ended"
        if ended is None and clock() > until:
            ended = "the time was up"
        if ended:
            for line in lines:
                if line.state == "open":
                    line.close("missed", f"{ended}; last: {line.said}")
                    tell(line.text())
            return
        pause(0.2)


def entries(engine) -> dict[str, str | None]:
    """Every entry of the project by its path, with the rule or reason that left it out, if one did."""
    found, now = {}, int(time.time() * 1000)
    while True:
        rows = engine.query(f"FROM record:source-tree-entry AT VALID {now} KNOWN HEAD PROJECT path, left_out "
                            f"ORDER BY id LIMIT {PAGE} OFFSET {len(found)}", PAGE)
        found.update((value_of(row, "path"), value_of(row, "left_out")) for row in rows)
        if len(rows) < PAGE:
            return found


def every_file(engine, folder: Path) -> str:
    """Each file on disk is loaded, or it or a folder above it was left out by a rule that is named.

    A file left out as secret is not named by the engine, only counted, so as many may be missing.
    """
    known, loaded, by_rule, missing = entries(engine), 0, {}, []
    for path in files_of(folder):
        parts = path.split("/")
        above = ("/".join(parts[:depth]) for depth in range(1, len(parts) + 1))
        rule = next((known[name] for name in above if known.get(name)), None)
        if rule:
            by_rule[rule] = by_rule.get(rule, 0) + 1
        elif path in known:
            loaded += 1
        else:
            missing.append(path)
    secret = sum(rule["files"] for rule in call(engine, "attunement-progress-read", {})["left_out"]
                 if rule["class"] == "secret")
    said = (f"{loaded} loaded, left out {by_rule}, {secret} secret, "
            f"missing {len(missing)} {[] if len(missing) == secret else missing[:3]}")
    if len(missing) != secret or not loaded:
        raise AssertionError(said)
    return said


def folder_of(engine, folder: str) -> tuple[list[dict], int]:
    """What is in a folder, and how many links run between those things."""
    children, links, position, seen = [], 0, None, {}
    while True:
        page = call(engine, "source-graph-read", {"folder": folder, **seen, "after_path": position, "limit": 200})
        children += page["children"]
        links += sum(link["count"] for link in page["links"])
        position, seen = page["next_after_path"], {"read_at": page["read_at"]}
        if position is None:
            return children, links


def links_of(engine, path: str, direction: str) -> list[str]:
    """The files and folders a file imports, or those that import it."""
    return [link["path"] for link in
            pages(engine, "source-file-links-read", {"path": path, "direction": direction, "limit": 200},
                  "links", "after_path", "read_at")]


def graph(engine, at_least: int) -> str:
    """The project's first folder opens with its links, and a file's links are found from both ends."""
    children, links = folder_of(engine, "")
    stages = call(engine, "attunement-progress-read", {})["stages"]
    counted = next((stage["made"] for stage in stages if stage["stage"] == "links"), 0)
    said = f"{len(children)} folders and files, {links} links between them, {counted} in the project"
    if not children or counted < max(at_least, 1):
        raise AssertionError(f"{said}; at least {at_least} are there")
    # Down to a file: what links out of a folder starts at something in it that links out as well.
    while linking := [child for child in children if child["links_out"]]:
        first = max(linking, key=lambda child: child["links_out"])
        if first["form"] == "file":
            imports = links_of(engine, first["path"], "imports")
            if not imports or first["path"] not in links_of(engine, imports[0], "importers"):
                raise AssertionError(f"{said}; {first['path']} imports {imports[:3]}, which does not name it back")
            return f"{said}; {first['path']} imports {len(imports)}"
        children, _ = folder_of(engine, first["path"])
    raise AssertionError(f"{said}; no file was found that the links start from")


def vector_map(engine) -> str:
    """Every loaded entry has a place on the map, and they do not lie on one spot."""
    spots: dict[str, tuple[float, float]] = {}
    for place in pages(engine, "vector-map-read", {"collection": DERIVED_COLLECTION, "limit": 5_000},
                       "places", "after_reference", "map"):
        spots[place["label"]] = (place["x"], place["y"])
    missing = [path for path, left_out in entries(engine).items() if left_out is None and path not in spots]
    said = f"{len(spots)} places, {len(missing)} files without one, {len(set(spots.values()))} different spots"
    if not spots or missing or len(set(spots.values())) < len(spots) // 2:
        raise AssertionError(said)
    return said


def listed_tables(text: str) -> dict[str, dict[str, bool]]:
    """The tables of a Diesel schema file: each column's name, and whether it may be empty."""
    tables = {}
    for block in re.findall(r"table!\s*\{(.*?)\n\}", text, re.S):
        name = re.search(r"^\s*([a-z_0-9.]+)\s*\(", block, re.M)
        if name:
            columns = re.findall(r"^\s*([a-z_0-9]+)\s*->\s*(Nullable<)?", block, re.M)
            tables[name.group(1)] = {column: bool(nullable) for column, nullable in columns}
    return tables


def found_tables(engine, folder: Path, project: dict) -> str:
    """The tables found in the project's migrations are those its own tools list, column for column."""
    listed = listed_tables((folder / project["tables_listed_in"]).read_text(encoding="utf-8"))
    if len(listed) != project["tables"]:
        raise NotReached(f"{project['tables_listed_in']} lists {len(listed)} tables, not {project['tables']}")
    found: dict[str, dict[str, bool]] = {}
    for database in call(engine, "database-list", {})["databases"]:
        if database["origin"] != "declared":
            continue
        for table in pages(engine, "database-read", {"database": database["database"], "limit": 100},
                           "tables", "after_table"):
            found[table["table"]] = {column["column"]: column["nullable"] for column in table["columns"]}
    missing = sorted(listed.keys() - found.keys())
    more = sorted(found.keys() - listed.keys() - set(project["tables_not_listed"]))
    different = sorted(name for name in listed.keys() & found.keys() if listed[name] != found[name])
    said = f"{len(listed)} listed; missing {missing}; not in the list {more}; other columns {different}"
    if missing or more or different:
        raise AssertionError(said)
    return f"{len(listed)} tables, {sum(len(columns) for columns in listed.values())} columns, all as listed"


def own_database(served) -> str:
    """A table of the project's own: created, filled, and all there after the engine is killed."""
    def run(statement: str) -> dict:
        return call(served.signed_in(), "database-execute",
                    {"database": DATABASE, "statement": statement, "max_rows": 10}, mutation=True)

    call(served.signed_in(), "database-create", {"database": DATABASE}, mutation=True)
    run("CREATE TABLE book (id integer PRIMARY KEY, title text NOT NULL, price numeric(8, 2))")
    run("INSERT INTO book (id, title, price) VALUES "
        + ", ".join(f"({number}, 'Book {number}', {number}.25)" for number in range(DATABASE_ROWS)))
    served.kill()
    served.start()
    served.wait_until_listening(60)
    rows = run("SELECT count(*), max(price) FROM book")["rows"]
    if [str(cell) for cell in rows[0]] != [str(DATABASE_ROWS), f"{DATABASE_ROWS - 1}.25"]:
        raise AssertionError(f"after the kill: {rows}")
    read = sum(1 for _ in pages(served.signed_in(), "database-rows-read",
                                {"database": DATABASE, "table": "book", "limit": 200}, "rows", "after_row"))
    if read != DATABASE_ROWS:
        raise AssertionError(f"{read} rows read by page, {DATABASE_ROWS} written")
    listed = [database for database in call(served.signed_in(), "database-list", {})["databases"]
              if database["database"] == DATABASE]
    if [database["origin"] for database in listed] != ["rrflowdb"]:
        raise AssertionError(f"listed as {listed}")
    return f"{DATABASE_ROWS} rows, all there after the engine was killed"


def edit_learned(served, seconds: float, clock=time.time, pause=time.sleep) -> float:
    """Seconds from saving a file until a word that is new in it is found."""
    path = served.folder / EDITED_FILE
    before = path.read_bytes()
    word = f"baselineproof{time.time_ns()}"
    path.write_bytes(before + f"\n{word}\n".encode())
    try:
        since = clock()
        while clock() - since < seconds:
            rows = served.signed_in().query(
                f"FROM record:source-chunk AT VALID {int(time.time() * 1000)} KNOWN HEAD "
                f'WHERE text MATCH "{word}" PROJECT path LIMIT 1', 1)
            if rows:
                return clock() - since
            pause(0.05)
        raise NotYet(f"not after {seconds:.0f} seconds")
    finally:
        path.write_bytes(before)


def files_of(folder: Path):
    """Every file of the project on disk, by its path in the project."""
    for parent, folders, names in os.walk(folder):
        folders[:] = [name for name in folders if name not in (".git", ".rrflow")]
        for name in names:
            yield (Path(parent) / name).relative_to(folder).as_posix()


def bytes_of(folder: Path) -> int:
    return sum(entry.stat().st_size for entry in folder.rglob("*") if entry.is_file())


class Served:
    """The engine this program installs, serves, asks and stops. It touches no other."""

    def __init__(self, built: Path, folder: Path, out: Path, port: int):
        self.folder, self.out, self.url, self.port = folder, out, f"http://127.0.0.1:{port}", port
        out.mkdir(parents=True, exist_ok=True)
        # A copy, because the engine refuses an executable that has a second name, as Cargo's have.
        self.program = out / built.name
        shutil.copyfile(built, self.program)
        self.program.chmod(0o755)
        self.environment = dict(os.environ, RRFLOW_INSTANCE_REGISTRY=str(out / "registry"), RRFLOW_TRACE="info")
        (out / "registry").mkdir(exist_ok=True)
        self.process: subprocess.Popen | None = None
        self.session: Engine | None = None
        self.signed_in_at = 0.0
        self.peak_mb: float | None = None

    def run(self, *arguments: str) -> str:
        done = subprocess.run([str(self.program), *arguments], capture_output=True, text=True,
                              encoding="utf-8", env=self.environment)
        if done.returncode:
            raise RuntimeError(f"`rrflow {' '.join(arguments[:2])}`: {done.stderr.strip()[-300:]}")
        return done.stdout

    def install(self) -> None:
        identity = find(json.loads(self.run("install", "identity", "--json")), "installation_identity")
        plan = self.run("install", "plan", "--project", str(self.folder), "--identity", identity, "--mode",
                        "existing", "--allow-project-source-read", "--follow-interval-ms", "5000", "--json")
        (self.out / "plan.json").write_text(plan, encoding="utf-8")
        self.run("install", "apply", "--project", str(self.folder), "--mode", "existing", "--plan",
                 str(self.out / "plan.json"), "--expect", find(json.loads(plan), "plan_sha256"))

    def start(self) -> None:
        with (self.out / "engine.log").open("ab") as log:
            self.process = subprocess.Popen(
                [str(self.program), "serve", "--project", str(self.folder), "--bind", f"127.0.0.1:{self.port}"],
                stdout=log, stderr=log, env=self.environment)
        self.session = None

    def signed_in(self) -> Engine:
        """The operator's session, opened again before it can run out (ten minutes without a call, an hour in all)."""
        if self.session is None or time.time() - self.signed_in_at > 300:
            self.session, self.signed_in_at = Engine(self.url, self.folder), time.time()
        return self.session

    def wait_until_listening(self, seconds: float) -> None:
        until = time.time() + seconds
        while True:
            try:
                self.signed_in()
                return
            except Exception:
                if time.time() > until or not self.alive():
                    raise
                time.sleep(0.1)

    def alive(self) -> bool:
        """Whether it still runs. Each time it is asked, the highest memory so far is kept."""
        if self.process is None or self.process.poll() is not None:
            return False
        now = cost(self.process.pid)
        if now:
            self.peak_mb = max(self.peak_mb or 0.0, now.peak_mb)
        return True

    def idle_percent(self, seconds: float) -> float:
        """Share of one core that the engine uses while nothing is asked of it."""
        before = cost(self.process.pid)
        time.sleep(seconds)
        after = cost(self.process.pid)
        if before is None or after is None:
            raise NotReached("the processor time of a process is not read on this system")
        return (after.processor_seconds - before.processor_seconds) / seconds * 100

    def kill(self) -> None:
        if self.process is not None and self.process.poll() is None:
            self.process.kill()
            self.process.wait(30)


def find(value, key: str):
    """The first value of a key anywhere in an answer."""
    if isinstance(value, dict):
        if key in value:
            return value[key]
        value = list(value.values())
    if isinstance(value, list):
        for child in value:
            found = find(child, key)
            if found is not None:
                return found
    return None


def lines_for(project: dict) -> list[Line]:
    """The lines a project is judged by, from its targets."""
    seconds, at_most = project["seconds"], project["at_most"]
    lines = [Line(name, what, seconds[name], "s") for name, (what, _) in TIMED.items()]
    lines += [Line("complete", "no file is missing without a reason"),
              Line("graph", "the graph opens and has its links"),
              Line("map", "every file has a place on the map")]
    if "tables_listed_in" in project:
        lines.append(Line("found-tables", "the tables found are those the project lists"))
    return lines + [
        Line("idle", "an engine with nothing to do", at_most["idle_core_percent"], "% core"),
        Line("edit", "an edit is found", seconds["edit"], "s"),
        Line("own-database", "a table in rrflowDB survives a kill"),
        Line("memory", "memory, at its highest", at_most["memory_mb"], "MB"),
        Line("disk", "the store against the source", at_most["disk_times_source"], "times"),
    ]


def prove(served: Served, project: dict, minutes: float, tell=print) -> list[Line]:
    """Adds the project, and settles every line."""
    lines = {line.id: line for line in lines_for(project)}
    source_bytes = sum((served.folder / path).stat().st_size for path in files_of(served.folder))
    since = time.time()
    try:
        served.install()
        served.start()
    except RuntimeError as refusal:
        for line in lines.values():
            line.close("not reached", str(refusal) if line.id == "listening" else "the engine never listened")
            tell(line.text())
        return list(lines.values())

    def ask(name: str) -> str:
        if name == "listening":
            served.signed_in()
            return served.url
        if lines["listening"].state == "open":
            raise NotYet("the engine does not listen yet")
        if name == "first-files":
            return first_files(served.signed_in())
        return stages_done(served.signed_in(), TIMED[name][1])

    watch([lines[name] for name in TIMED], ask, since, since + minutes * 60, served.alive, tell=tell)

    loaded = lines["text-and-names"].found is not None

    def after_loading(action):
        def run():
            if not loaded:
                raise NotReached("the load did not end, or the engine does not say so")
            return action()
        return run

    def disk() -> tuple[float, str]:
        store = bytes_of(served.folder / ".rrflow")
        return store / source_bytes, f"{store / 1e6:.0f} MB for {source_bytes / 1e6:.0f}"

    def memory() -> tuple[float, str]:
        if served.peak_mb is None:
            raise NotReached("the memory of a process is not read on this system")
        return served.peak_mb, ""

    checks = {
        "complete": lambda: (None, every_file(served.signed_in(), served.folder)),
        "graph": lambda: (None, graph(served.signed_in(), project.get("links_at_least", 1))),
        "map": lambda: (None, vector_map(served.signed_in())),
        "found-tables": lambda: (None, found_tables(served.signed_in(), served.folder, project)),
        "idle": after_loading(lambda: (served.idle_percent(IDLE_SECONDS), "")),
        "edit": after_loading(lambda: (edit_learned(served, 60), "")),
        "disk": after_loading(disk),
        "own-database": lambda: (None, own_database(served)),
        "memory": after_loading(memory),
    }
    for name, check in checks.items():
        if name not in lines:
            continue
        line = lines[name]
        try:
            served.alive()
            line.settle(*check())
        except NotOffered as reason:
            line.close("not offered", str(reason))
        except NotReached as reason:
            line.close("not reached", str(reason))
        except Exception as reason:  # what was found instead is the point of the line
            line.close("missed", f"{type(reason).__name__}: {reason}")
        tell(line.text())
    return list(lines.values())


def refuse_unfit(folder: Path, project: dict) -> str:
    """The commit of a folder that may be used for this, or an error that says why it may not."""
    def git(*arguments: str) -> str:
        return subprocess.run(["git", "-C", str(folder), *arguments], capture_output=True, text=True,
                              encoding="utf-8", check=True).stdout.strip()

    if (folder / ".rrflow").exists():
        raise SystemExit(f"{folder} is already installed; this needs a clean clone made for it")
    if git("status", "--porcelain"):
        raise SystemExit(f"{folder} has changes in it; this needs a clean clone made for it")
    commit = git("rev-parse", "HEAD")
    if project.get("commit", commit) != commit:
        raise SystemExit(f"{folder} is at {commit}, and the targets are for {project['commit']}")
    count = sum(1 for _ in files_of(folder))
    if project.get("files", count) != count:
        raise SystemExit(f"{folder} has {count} files, and the targets are for {project['files']}")
    return commit


def report(name: str, commit: str, program: Path, lines: list[Line]) -> str:
    met = sum(line.state == "met" for line in lines)
    digest = hashlib.sha256(program.read_bytes()).hexdigest()
    text = [f"# The baseline on {name}: {time.strftime('%Y-%m-%d %H:%M')}", "",
            f"**{met} of {len(lines)} lines are met.** Commit `{commit}`, engine `{digest}`.", "",
            "| | Found | At most | | |", "|---|---|---|---|---|"]
    for line in lines:
        found = "" if line.found is None else f"{line.found:.1f} {line.unit}"
        target = "" if line.target is None else f"{line.target:g} {line.unit}"
        text.append(f"| {line.what} | {found} | {target} | {line.state} | {line.said.replace('|', '/')} |")
    return "\n".join(text) + "\n"


def main(argv: list[str] | None = None) -> int:
    targets = tomllib.loads(TARGETS.read_text(encoding="utf-8"))["projects"]
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--engine", required=True, type=Path, help="the built `rrflow` program")
    parser.add_argument("--project", required=True, choices=sorted(targets), help="whose targets count")
    parser.add_argument("--folder", required=True, type=Path, help="a clean clone of it, made for this")
    parser.add_argument("--out", required=True, type=Path, help="folder for the evidence and the engine's log")
    parser.add_argument("--port", type=int, default=9378)
    parser.add_argument("--minutes", type=float, default=15, help="when to stop waiting for the load")
    parser.add_argument("--keep-serving", action="store_true", help="leave the engine running, to look at it")
    arguments = parser.parse_args(argv)
    project, folder = targets[arguments.project], arguments.folder.resolve()
    commit = refuse_unfit(folder, project)
    served = Served(arguments.engine, folder, arguments.out.resolve(), arguments.port)
    try:
        lines = prove(served, project, arguments.minutes)
    finally:
        if arguments.keep_serving and served.alive():
            print(f"still serving {folder} at {served.url}, process {served.process.pid}")
        else:
            served.kill()
    text = report(arguments.project, commit, served.program, lines)
    (served.out / "evidence.md").write_bytes(text.encode())
    (served.out / "evidence.json").write_bytes(json.dumps(
        {"project": arguments.project, "commit": commit, "lines": [asdict(line) for line in lines]},
        indent=2).encode())
    print("\n" + text.splitlines()[2])
    return 0 if all(line.state == "met" for line in lines) else 1


if __name__ == "__main__":
    sys.exit(main())
