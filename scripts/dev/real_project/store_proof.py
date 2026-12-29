#!/usr/bin/env python3
"""Show a served engine storing and giving back, on a real project, and write what it cost.

    python scripts/dev/real_project/store_proof.py --url http://127.0.0.1:PORT \
        --project <installed project> --out <folder>

Against the engine a project is being served by, as the project's operator, it:

1. saves a memory, reads it back, replaces it, and finds it by its words;
2. adds a table, writes a row, and reads the row back;
3. turns the `project-branches` developer feature on if it is off, and reads the project's branches;
4. counts what the engine has read of the project (files, symbols, chunks);
5. reads the engine's storage counters;
6. reads the engine's own measurements before and after, and compares what the engine counted
   for each operation with what this script sent.

Each step is timed by this script; the last step also gives the engine's own times. `evidence.json` holds every step with what was sent and what came back;
`evidence.md` says the same in plain words, for a person to keep. A step that fails is written
down as failed with the engine's own words, and the steps after it still run: the file is a
record of what happened, not a pass mark.

Nothing here is a benchmark: one call each, on whatever build is serving.
"""

from __future__ import annotations

import argparse
import json
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from supply_vectors import Engine  # noqa: E402

TABLE = "store_proof_row"


def run_steps(engine: Engine) -> list[dict]:
    steps: list[dict] = []
    scope = engine.scope
    stamp = time.strftime("%Y-%m-%d %H:%M:%S")
    token = f"lantern{time.time_ns() % 1_000_000}"

    sent: dict[str, int] = {}
    call = engine.call

    def counted_call(operation, payload, mutation=False, paths=None):
        sent[operation] = sent.get(operation, 0) + 1
        return call(operation, payload, mutation, paths)

    engine.call = counted_call

    def answered(snapshot: dict) -> dict[str, int]:
        return {entry["operation"]: entry["succeeded"] + entry["refused"] for entry in snapshot["operations"]}

    def step(name: str, said: str, action):
        started = time.perf_counter()
        entry = {"step": name, "what": said}
        try:
            entry["result"] = action()
            entry["ok"] = True
        except Exception as error:  # the record of a failure is the point of the file
            entry["ok"] = False
            entry["error"] = f"{type(error).__name__}: {error}"[:600]
        entry["milliseconds"] = round((time.perf_counter() - started) * 1000, 1)
        steps.append(entry)
        return entry.get("result")

    def count(kind: str):
        rows = engine.query(f"FROM record:{kind} AT VALID {int(time.time() * 1000)} KNOWN HEAD PROJECT COUNT(*) AS n", 1)
        cell = rows[0]["values"]["n"] if rows and "values" in rows[0] else (rows[0].get("n") if rows else None)
        return cell.get("value") if isinstance(cell, dict) else cell

    before = step("metrics-before", "Read the engine's own measurements before the other steps",
                  lambda: (lambda snapshot: {"operations_measured": len(snapshot["operations"]),
                                             "answered": answered(snapshot)})(engine.call("metrics-read", {"scope": scope})))

    body = f"Store proof of {stamp}: the {token} is kept in the east cupboard."
    saved = step("memory-save", "Save one memory",
                 lambda: engine.call("memory-save", {"scope": scope, "kind": "note", "body": body,
                                                     "source": "scripts/dev/real_project/store_proof.py"}, mutation=True))
    memory_id = (saved or {}).get("memory", {}).get("memory_id")
    step("memory-read", "Read that memory back and compare its text",
         lambda: {"same_text": engine.call("memory-read", {"scope": scope, "memory_id": memory_id,
                                                           "max_storage_keys": 4096})["memory"]["body"] == body})
    newer = f"Store proof of {stamp}: the {token} moved to the west cupboard."
    replaced = step("memory-replace", "Save a newer memory that replaces the first",
                    lambda: engine.call("memory-save", {"scope": scope, "kind": "note", "body": newer,
                                                        "replaces": memory_id}, mutation=True))

    def open_memories():
        page = engine.call("memory-list", {"scope": scope, "after_cursor": 0, "limit": 256,
                                           "max_storage_keys": 100_000, "include_closed": False})
        bodies = [memory["body"] for memory in page["memories"]]
        return {"open_memories": len(bodies), "newer_is_open": newer in bodies, "older_is_open": body in bodies}

    step("memory-list", "List open memories: the newer one is there and the older one is not", open_memories)
    step("memory-found-by-words", "Ask for context with the memory's own word and see whether it is found",
         lambda: {"found": any((replaced or {}).get("memory", {}).get("memory_id", "?") in item["identity"]
                               for item in engine.call("context-assemble", {
                                   "scope": scope, "query": token, "valid_at": int(time.time() * 1000), "seeds": [],
                                   "max_graph_depth": 0, "max_items": 8, "max_output_bytes": 65_536,
                                   "max_storage_keys": 100_000})["items"])})

    row_id = f"row-{time.time_ns()}"

    def write_row():
        schema = engine.call("data-schema-read", {"scope": scope, "max_storage_keys": 4096})["schema"]
        bindings = {}
        if f"TABLE {TABLE} " not in schema["statements"]:
            schema["revision"] += 1
            schema["migration"] = "add the store proof table"
            schema["statements"] += f"TABLE {TABLE} relational OPEN;\n"
            bindings["schema"] = {"mutation": "put_schema", "schema": schema}
        bindings["row"] = {"mutation": "put_record", "reference": {"kind": TABLE, "id": row_id},
                           "valid_from": int(time.time() * 1000),
                           "properties": {"note": {"type": "string", "value": f"written {stamp}"},
                                          "step": {"type": "string", "value": "store proof"}}}
        engine.call("query-transaction-execute", {
            "scope": scope, "program": "BEGIN; " + " ".join(f"MUTATE ${name};" for name in bindings) + " COMMIT;",
            "mutation_bindings": bindings, "timeout_ms": 60_000}, mutation=True)
        return {"table_added": "schema" in bindings, "row": row_id}

    step("row-write", f"Add the table {TABLE} if it is not there, and write one row", write_row)
    step("row-read", "Read that row back",
         lambda: {"rows_found": len(engine.query(
             f'FROM record:{TABLE} AT VALID {int(time.time() * 1000) + 1000} KNOWN HEAD WHERE id = "{row_id}" PROJECT *', 4))})

    def branches():
        feature = engine.call("developer-feature-list", {"scope": scope})["features"][0]
        turned_on = False
        if not feature["enabled"]:
            engine.call("developer-feature-set", {"scope": scope, "feature": feature["feature"], "enabled": True,
                                                  "expected_revision": feature["revision"]}, mutation=True)
            turned_on = True
        read = engine.call("project-branches-read", {"scope": scope})
        return {"feature_turned_on_now": turned_on, "repository": read["repository"], "head": read.get("head"),
                "local_branches": len(read["branches"]), "remote_branches": len(read["remote_branches"])}

    step("project-branches", "Read the project's Git branches through the engine", branches)
    for kind, said in (("source-parse", "files"), ("source-symbol", "symbols"), ("source-chunk", "chunks of text")):
        step(f"count-{kind}", f"Count the {said} the engine has read of the project", lambda kind=kind: {"count": count(kind)})

    def storage():
        snapshot = engine.call("diagnostics-storage-read", {"scope": scope})
        return {name: snapshot[name] for name in list(snapshot)[:6]}

    step("storage", "Read the engine's storage counters", storage)

    def measured():
        snapshot = engine.call("metrics-read", {"scope": scope})
        earlier, now = (before or {}).get("answered", {}), answered(snapshot)
        # The two reads of the measurements are left out: the first was in flight when it was counted.
        compared = {operation: {"sent": count, "engine_counted": now.get(operation, 0) - earlier.get(operation, 0)}
                    for operation, count in sorted(sent.items()) if operation != "metrics-read"}
        by_name = {entry["operation"]: entry for entry in snapshot["operations"]}
        slowest = sorted(((entry["duration"]["max_micros"] / 1000, name) for name, entry in by_name.items()), reverse=True)[:3]
        slot = snapshot["writer_slot"]
        return {"engine_counted_what_was_sent": all(row["sent"] == row["engine_counted"] for row in compared.values()),
                "by_operation": compared,
                "slowest_operations_ms": [{"operation": name, "longest_ms": round(longest, 1)} for longest, name in slowest],
                "writers": {"admitted": slot["admitted"], "refused": slot["refused"], "waiting_now": slot["waiting"],
                            "longest_wait_ms": round(slot["wait"]["max_micros"] / 1000, 1),
                            "longest_refused_wait_ms": round(slot["refused_wait"]["max_micros"] / 1000, 1)},
                "process": snapshot["process"]}

    step("metrics", "Read the engine's own measurements again: what it counted against what was sent", measured)
    return steps


def plain(steps: list[dict], url: str, project: str) -> str:
    ok = sum(1 for entry in steps if entry["ok"])
    lines = [f"# The engine storing and giving back: {time.strftime('%Y-%m-%d %H:%M')}", "",
             f"Engine at `{url}`, serving the project in `{project}`.", "",
             f"**{ok} of {len(steps)} steps did what they say.** One call each; not a benchmark.", "",
             "| Step | Result | Time |", "|---|---|---|"]
    for entry in steps:
        outcome = json.dumps(entry["result"], default=str)[:160] if entry["ok"] else f"FAILED: {entry['error'][:160]}"
        lines.append(f"| {entry['what']} | {outcome.replace('|', '/')} | {entry['milliseconds']} ms |")
    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--url", required=True, help="the served engine")
    parser.add_argument("--project", required=True, help="the installed project, for its operator credential")
    parser.add_argument("--out", required=True, help="folder for evidence.json and evidence.md")
    arguments = parser.parse_args(argv)
    steps = run_steps(Engine(arguments.url, Path(arguments.project)))
    out = Path(arguments.out)
    out.mkdir(parents=True, exist_ok=True)
    (out / "evidence.json").write_bytes(json.dumps({"url": arguments.url, "project": arguments.project,
                                                    "steps": steps}, indent=2, default=str).encode())
    text = plain(steps, arguments.url, arguments.project)
    (out / "evidence.md").write_bytes(text.encode())
    print(text)
    return 0 if all(entry["ok"] for entry in steps) else 1


if __name__ == "__main__":
    sys.exit(main())
