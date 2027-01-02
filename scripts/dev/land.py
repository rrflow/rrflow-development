#!/usr/bin/env python3
"""Land a branch from this machine: the checks its changes call for, then push, pull request, merge, and the proof of it.

    python scripts/dev/land.py check                          the checks alone
    python scripts/dev/land.py land --title T --body FILE     the checks and, when every one passed, the landing

CI waits for a release (`docs/operations/ci.md`), so a change is held to its checks here. They are CI's own: the lanes
are picked by `scripts/ci/select_ci_lanes.py` and their commands are read from the workflow file, so there is one list,
and a release puts the same one back on the runners. Commands that do not depend on each other run side by side. What
cannot run on this machine is named, never passed over.

A landing goes through the alarm gate (`alarm_gate.py`) like any push, and ends only when GitHub says that the commit
that was checked is in `main`. With `--connectome` all of this is for the Connectome checkout.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
import alarm_gate  # noqa: E402
import connectome_dev  # noqa: E402

AT_ONCE = 8
BUILT_WITH = {"CARGO_BUILD_JOBS": "3", "CARGO_PROFILE_DEV_DEBUG": "0", "CARGO_PROFILE_TEST_DEBUG": "0"}
"""How the checks build, unless the environment says otherwise. Three compilers at once, because the machine has other
work. No debug information, as in CI: with it, linking one test program takes over 5 GB and one example does not link."""
SHOWN = 30
"""Of a command that failed, this many of its last lines are shown. All it said is in `KEPT`."""
KEPT = ROOT / "target" / "land"
ASKED_AGAIN = 30


class Stopped(Exception):
    """Why the landing did not go on."""


@dataclass(frozen=True)
class Repository:
    name: str
    folder: Path
    remote: str
    workflow: str


ENGINE = Repository("rrflow/rrflow-development", ROOT, "development", ".github/workflows/ci-reusable.yml")
CONNECTOME = Repository("rrflow/connectome-development", ROOT / "connectome", "origin", ".github/workflows/connectome-ci.yml")
JOBS = {"docs": "docs-policy", "scripts": "scripts-policy", "engine": "engine-fast", "sdk": "sdk-conformance"}
ALWAYS = "repository-invariants"
ONE_BUILD = {"rrd-process": "native"}
"""Jobs that build one program. Each has a runner of its own on GitHub and they share a folder here, so the first runs after the second."""
TOOLS = {"actions/setup-java": "java", "actions/setup-go": "go", "actions/setup-dotnet": "dotnet", "astral-sh/setup-uv": "uv", "pnpm/action-setup": "pnpm", "actions/setup-node": "node"}
"""What a job installs on a runner before its first check, and the program that must be here instead."""
KEPT_ENGINE = re.compile(r"\$HOME/\.rrflow-[a-z]+/rrflow(?![\w-])")
"""The engine that Connectome's process job builds and keeps in the runner's home folder. Here it is the one this checkout builds."""
FOR_A_RELEASE = re.compile(r"build-sidecar\.mjs --(from|check)\b")
"""Staging the engine the app ships with. It takes the release build of the pinned revision, and refuses the development build used here."""
PROCESS_TESTS = "rrd::client::process:: -- --ignored"
SHIPPED_ENGINE_ONLY = ("the_bundled_engine_serves_as_the_verified_sidecar", "selected_source_worker_roundtrips_through_installed_ui_adapter")
"""The process tests that prove which engine the app ships with. Each one refuses any other than the release build of the pinned revision."""
RUNNER_ONLY = re.compile(r"\b(sudo|apt-get)\b|\$\{?(GITHUB|RUNNER)_|\$HOME/\.rrflow-")


@dataclass(frozen=True)
class Step:
    """One step of a CI job that runs something."""
    name: str
    run: str
    condition: str = ""
    shell: str = "bash"
    env: dict = field(default_factory=dict)


@dataclass(frozen=True)
class Command:
    line: str
    group: str
    """Commands of one group run one after another, groups side by side."""
    env: dict = field(default_factory=dict)


# ---- The checks, read from CI's own file ------------------------------------------------

def jobs(workflow: str) -> dict[str, str]:
    """Each job's text, by its name."""
    text = workflow.split("\njobs:\n", 1)[1]
    starts = list(re.finditer(r"(?m)^  ([a-z][a-z0-9-]*):\s*$", text))
    return {at.group(1): text[at.end():(starts[number + 1].start() if number + 1 < len(starts) else len(text))] for number, at in enumerate(starts)}


def steps(job: str) -> list[Step]:
    """The steps of a job that run something. It reads the plain form these files are written in, not any YAML."""
    found = []
    for text in re.split(r"(?m)^      - ", job.split("\n    steps:\n", 1)[1])[1:]:
        fields: dict[str, list[str]] = {}
        name = None
        for line in ("        " + text).splitlines():
            head = re.fullmatch(r" {8}([a-z-]+):(?: (.*))?", line)
            if head:
                name = head.group(1)
                fields[name] = [head.group(2) or ""]
            elif name and not re.match(r" {0,7}\S", line):
                fields[name].append(line)
        if "run" not in fields:
            continue
        first, *more = fields["run"]
        run = "\n".join(line[10:] for line in more) if first in ("|", ">-", ">") else first
        env = dict(re.fullmatch(r' {10}([A-Z0-9_]+): "?(.*?)"?', line).groups() for line in fields.get("env", [])[1:] if line.strip())
        found.append(Step(fields.get("name", [""])[0], run.strip(), fields.get("if", [""])[0], fields.get("shell", ["bash"])[0], env))
    return found


def holds(condition: str, env: dict) -> bool | None:
    """Whether a step's condition is met here, or nothing when this program cannot tell."""
    said = condition.removeprefix("${{").removesuffix("}}").strip()
    if not said:
        return True
    if found := re.fullmatch(r"env\.([A-Z_]+) != ''", said):
        return bool(env.get(found.group(1)))
    if found := re.fullmatch(r"contains\(env\.([A-Z_]+), '([^']+)'\)", said):
        return found.group(2) in env.get(found.group(1), "")
    if found := re.fullmatch(r"runner\.os == '(Linux|Windows|macOS)'", said):
        return {"Linux": "linux", "Windows": "win32", "macOS": "darwin"}[found.group(1)] == sys.platform
    return None


def commands(job: str, name: str, env: dict) -> tuple[list[Command], list[str]]:
    """What a job's steps run, and what of it cannot run here."""
    missing = [tool for action, tool in TOOLS.items() if f"uses: {action}@" in job and not shutil.which(tool)]
    if missing:
        return [], [f"{name}, all of it: {', '.join(missing)} is not on this machine"]
    told, left = [], []
    for step in steps(job):
        run = KEPT_ENGINE.sub(lambda _: env["ENGINE"], step.run) if env.get("ENGINE") else step.run
        met = holds(step.condition, env)
        if met is False:
            continue
        if met is None or "${{" in run + "".join(step.env.values()) or RUNNER_ONLY.search(run) or FOR_A_RELEASE.search(run) or (step.shell == "pwsh" and not shutil.which("pwsh")):
            left.append(f"{name}: {step.name}")
            continue
        if PROCESS_TESTS in run and env.get("ENGINE"):
            run = run.replace(PROCESS_TESTS, PROCESS_TESTS + "".join(f" --skip {test}" for test in SHIPPED_ENGINE_ONLY))
            left += [f"{name}: {test}" for test in SHIPPED_ENGINE_ONLY]
        lines = [line for line in run.splitlines() if line.strip() and not line.startswith(("set -", "#"))]
        if all(re.match(r"(python3|node|git diff) ?", line) for line in lines):
            # Each is a check of its own. Two calls of one program stay in order: one writes what the other checks.
            told += [Command(line, line.split()[1], step.env) for line in lines]
        else:
            told.append(Command(f"pwsh -NoProfile -File {run}" if step.shell == "pwsh" else run, ONE_BUILD.get(name, name), step.env))
    return told, left


def selected(repository: Repository, base: str) -> tuple[list[str], dict]:
    """The jobs that the branch's changes call for, and the crates they name."""
    if repository is CONNECTOME:
        print("building this checkout's engine, which the process tests drive", flush=True)
        return ["frontend", "native", "rrd-process"], {"ENGINE": connectome_dev.build_engine(jobs=int(BUILT_WITH["CARGO_BUILD_JOBS"])).as_posix()}
    said = subprocess.run([sys.executable, "scripts/ci/select_ci_lanes.py", "--base", base, "--head", "HEAD"], cwd=repository.folder, capture_output=True, text=True, check=True).stdout
    lanes = dict(line.split("=", 1) for line in said.splitlines() if "=" in line)
    return [job for lane, job in JOBS.items() if lanes.get(lane) == "true"] + [ALWAYS], {name.upper(): lanes.get(name, "") for name in ("packages", "dependents", "binaries")}


# ---- Running them ----------------------------------------------------------------------

def bash() -> str:
    """Git's own bash on Windows, where another of that name starts Linux."""
    git = Path(shutil.which("git") or "git").resolve()
    return next((str(folder / "bin" / "bash.exe") for folder in git.parents if (folder / "bin" / "bash.exe").is_file()), shutil.which("bash") or "bash")


def run_group(group: list[Command], folder: Path, env: dict) -> list[tuple[Command, int, float, str]]:
    done = []
    for command in group:
        line = re.sub(r"(?m)^(\s*)python3 ", lambda found: f'{found.group(1)}"{Path(sys.executable).as_posix()}" ', command.line)
        began = time.monotonic()
        ran = subprocess.run([bash(), "-c", "set -euo pipefail\n" + line], cwd=folder, env={**BUILT_WITH, **os.environ, **env, **command.env}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL)
        done.append((command, ran.returncode, time.monotonic() - began, ran.stdout.decode("utf-8", "replace")))
        first = command.line.splitlines()[0]
        KEPT.mkdir(parents=True, exist_ok=True)
        (KEPT / f"{re.sub(r'[^A-Za-z0-9.]+', '-', command.line)[:120].strip('-')}.log").write_bytes(ran.stdout)
        print(f"{'ok    ' if ran.returncode == 0 else 'FAILED'} {done[-1][2]:6.1f} s  {first[:150]}", flush=True)
    return done


def check(repository: Repository, base: str) -> list[str]:
    """Run every check the branch calls for. What failed, one line each."""
    names, env = selected(repository, base)
    texts = jobs((repository.folder / repository.workflow).read_text(encoding="utf-8"))
    groups: dict[str, dict[str, Command]] = {}
    left: list[str] = []
    for name in names:
        told, here_not = commands(texts[name], name, env)
        left += here_not
        for command in told:
            groups.setdefault(command.group, {}).setdefault(command.line, command)  # two jobs can run the same check
    print(f"{sum(len(group) for group in groups.values())} checks of {', '.join(names)}" + (f"; crates: {env['PACKAGES']}" if env.get("PACKAGES") else ""), flush=True)
    began = time.monotonic()
    with ThreadPoolExecutor(AT_ONCE) as pool:
        done = [one for many in pool.map(lambda group: run_group(list(group.values()), repository.folder, env), groups.values()) for one in many]
    failed = [one for one in done if one[1] != 0]
    for command, code, _, output in failed:
        print(f"\n---- {command.line.splitlines()[0]} (exit {code})\n" + "\n".join(output.rstrip().splitlines()[-SHOWN:]))
    for name in left:
        print(f"not run here: {name}")
    if failed:
        print(f"all that each check said: {KEPT}")
    print(f"\n{len(done) - len(failed)} of {len(done)} checks passed in {time.monotonic() - began:.0f} s" + (f"; {len(left)} steps cannot run on this machine" if left else ""))
    return [command.line.splitlines()[0] for command, *_ in failed]


# ---- The landing -----------------------------------------------------------------------

def land(repository: Repository, title: str, body: str, checks=check, call=alarm_gate.run, gate=alarm_gate.gate_output, pause=time.sleep) -> str:
    """Check, push, open, merge, and confirm. Returns what landed, or raises `Stopped`."""
    def git(*words: str) -> str:
        return call(["git", *words], cwd=repository.folder).strip()

    def once(number: str, ready) -> dict:
        for _ in range(ASKED_AGAIN):  # GitHub works its answer out after it was asked for a change
            said = json.loads(call(["gh", "pr", "view", number, "--repo", repository.name, "--json", "state,mergeable"]))
            if ready(said):
                break
            pause(2)
        return said

    branch, main = git("branch", "--show-current"), f"{repository.remote}/main"
    if branch in ("", "main"):
        raise Stopped("the work is not on a branch of its own")
    git("fetch", repository.remote, "main")
    if git("rev-list", "--count", f"HEAD..{main}") != "0":
        raise Stopped(f"{main} has moved on. Merge it first, so that what is checked is what lands: git merge {main}")
    if git("rev-list", "--count", f"{main}..HEAD") == "0":
        raise Stopped(f"{branch} adds nothing to {main}")
    push = ["git", "push", "--set-upstream", repository.remote, f"{branch}:{branch}"]
    held = gate({"tool_name": "Bash", "tool_input": {"command": " ".join(push)}})
    if held:
        raise Stopped(held["hookSpecificOutput"]["permissionDecisionReason"])
    revision = git("rev-parse", "HEAD")
    failed = checks(repository, main)
    if failed:
        raise Stopped(f"{len(failed)} checks failed, so nothing was pushed")
    if git("rev-parse", "HEAD") != revision or git("status", "--porcelain", "--untracked-files=no"):
        raise Stopped("the checkout changed while it was checked, so what was checked is not what would land")
    print(f"pushing {branch} at {revision} to {git('remote', 'get-url', '--push', repository.remote)}", flush=True)
    call(push, cwd=repository.folder)
    number = call(["gh", "pr", "create", "--repo", repository.name, "--base", "main", "--head", branch, "--title", title, "--body", body]).strip().rsplit("/", 1)[-1]
    said = once(number, lambda said: said["mergeable"] != "UNKNOWN")
    if said["mergeable"] != "MERGEABLE":
        raise Stopped(f"pull request {number} is {said['state']} and {said['mergeable']}")
    call(["gh", "pr", "merge", number, "--repo", repository.name, "--merge", "--match-head-commit", revision])
    said = once(number, lambda said: said["state"] == "MERGED")
    git("fetch", "--prune", repository.remote)
    if said["state"] != "MERGED" or git("rev-list", "--count", f"{main}..{revision}") != "0":
        raise Stopped(f"pull request {number} is {said['state']}, and {revision} is not shown to be in {main}")
    git("switch", "main")
    git("merge", "--ff-only", main)
    git("branch", "-d", branch)
    return f"landed: {repository.name} #{number}, {revision[:9]} is in main at {git('rev-parse', '--short=9', 'HEAD')}; {branch} is deleted here"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n", 1)[0])
    parser.add_argument("what", choices=("check", "land"))
    parser.add_argument("--connectome", action="store_true", help="the Connectome checkout instead of the engine's")
    parser.add_argument("--title")
    parser.add_argument("--body", type=Path, help="a file with the pull request's text")
    asked = parser.parse_args(argv)
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")  # what a check said can hold what the console's code page cannot
    repository = CONNECTOME if asked.connectome else ENGINE
    if asked.what == "check":
        return 1 if check(repository, f"{repository.remote}/main") else 0
    if not asked.title or not asked.body:
        parser.error("land needs --title and --body")
    try:
        print(land(repository, asked.title, asked.body.read_text(encoding="utf-8")))
    except (Stopped, RuntimeError) as why:
        print(f"NOT LANDED: {why}")
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
