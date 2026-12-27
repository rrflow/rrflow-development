#!/usr/bin/env python3
"""Give a loaded project's source chunks their vectors, from outside the engine.

RRFlow makes no embedding. This process asks a served engine which source chunks have no
vector, gets a float array for each from an embedder that is not the engine, writes the
arrays beside the chunk records, builds the HNSW index over them, and then searches: once
exactly and once through the index, so the two can be compared.

    python scripts/dev/real_project/supply_vectors.py --url http://127.0.0.1:9477 \
        --project <installed project> --embedder openai --endpoint http://host:port/v1/embeddings \
        --model <name> --query "how does the engine follow edits" --out report.json

Embedders, none of them hardcoded to a host:

- `openai`: any endpoint that speaks `POST /v1/embeddings` (`{"model", "input": [...]}`).
- `ollama`: any endpoint that speaks `POST /api/embed` (`{"model", "input": [...]}`).
- `stand-in`: counts of hashed words, computed here. It is arithmetic, not a language model:
  it proves that arrays are stored, indexed and searched, and says nothing about meaning.

Everything goes through the engine's public operations as the project's operator. The script
writes one schema table, one collection, the vectors and one index; it changes no chunk.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import re
import struct
import sys
import time
import tomllib
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
CHUNK_KIND = "source-chunk"
VECTOR_KIND = "source-chunk-vector"
COLLECTION = "source-chunks"
VECTOR_NAME = "content"
VECTOR_FIELD = "content-embedding"
# The engine's HTTP body limit is 1 MiB; a commit stays well under it.
COMMIT_BYTES = 700_000
MAX_KEYS = 1_000_000
# The most rows the engine gives one query by its default configuration.
PAGE = 256
WORD = re.compile(r"[A-Za-z_][A-Za-z0-9_]+")


def stand_in_vector(text: str, dimensions: int) -> list[float]:
    """Counts of hashed words, scaled to length one. Arithmetic, not a model."""
    counts = [0.0] * dimensions
    for word in WORD.findall(text.lower()):
        counts[int.from_bytes(hashlib.sha256(word.encode()).digest()[:4], "big") % dimensions] += 1.0
    length = math.sqrt(sum(value * value for value in counts))
    if length == 0.0:
        counts[0] = 1.0
        return counts
    return [as_f32(value / length) for value in counts]


def embed(texts: list[str], embedder: str, endpoint: str | None, model: str | None,
          dimensions: int, post=None) -> list[list[float]]:
    """One float array for each text, from outside the engine."""
    if embedder == "stand-in":
        return [stand_in_vector(text, dimensions) for text in texts]
    post = post or post_json
    answer = post(endpoint, {"model": model, "input": texts})
    arrays = ([item["embedding"] for item in answer["data"]] if embedder == "openai"
              else answer["embeddings"])
    if len(arrays) != len(texts):
        raise RuntimeError(f"the embedder returned {len(arrays)} arrays for {len(texts)} texts")
    return arrays


def post_json(url: str, body: dict) -> dict:
    request = urllib.request.Request(url, data=json.dumps(body).encode(),
                                     headers={"Content-Type": "application/json"})
    with urllib.request.urlopen(request, timeout=120) as response:
        return json.loads(response.read())


def vector_mutation(chunk_id: str, path: str, values: list[float], valid_from: int) -> dict:
    return {
        "mutation": "put_vector",
        "reference": {"kind": VECTOR_KIND, "id": chunk_id},
        "subject": {"kind": CHUNK_KIND, "id": chunk_id},
        "collection_id": COLLECTION,
        "vector_name": VECTOR_NAME,
        "field": VECTOR_FIELD,
        "valid_from": valid_from,
        "value": {"kind": "dense", "values": values},
        "properties": {"path": {"type": "string", "value": path}},
    }


def commits(mutations: list[dict], limit: int = COMMIT_BYTES) -> list[list[dict]]:
    """The mutations in order, cut into commits that each stay under the byte limit."""
    groups, current, size = [], [], 0
    for mutation in mutations:
        weight = len(json.dumps(mutation))
        if current and size + weight > limit:
            groups.append(current)
            current, size = [], 0
        current.append(mutation)
        size += weight
    if current:
        groups.append(current)
    return groups


def as_f32(value: float) -> float:
    """The value the engine will hold: the nearest 32-bit float."""
    return struct.unpack("<f", struct.pack("<f", value))[0]


def f32_text(value: float) -> str:
    """A 32-bit float as the engine writes it in JSON: the shortest digits that read back the same."""
    value = as_f32(value)
    if value == 0.0:
        return "-0.0" if math.copysign(1.0, value) < 0 else "0.0"
    sign = "-" if value < 0 else ""
    for precision in range(0, 9):
        mantissa, exponent = f"{abs(value):.{precision}e}".split("e")
        try:
            if as_f32(float(f"{mantissa}e{exponent}")) == abs(value):
                break
        except OverflowError:  # rounded up past the largest 32-bit float: more digits are needed
            continue
    digits = mantissa.replace(".", "").rstrip("0") or "0"
    point = int(exponent) + 1  # where the decimal point sits, counted from the first digit
    trailing = point - len(digits)
    if 0 <= trailing and point <= 13:
        return f"{sign}{digits}{'0' * trailing}.0"
    if 0 < point <= 13:
        return f"{sign}{digits[:point]}.{digits[point:]}"
    if -6 < point <= 0:
        return f"{sign}0.{'0' * -point}{digits}"
    return f"{sign}{digits[0]}{'.' + digits[1:] if len(digits) > 1 else ''}e{point - 1}"


def operation_sha256(mutations: list[dict]) -> str:
    """The digest the engine computes over a commit's mutations: their compact JSON in the
    engine's own field order, with every vector value written as the engine writes a 32-bit float."""
    marked, arrays = [], []
    for mutation in mutations:
        value = mutation.get("value")
        if isinstance(value, dict) and "values" in value:
            arrays.append("[" + ",".join(f32_text(number) for number in value["values"]) + "]")
            mutation = {**mutation, "value": {**value, "values": f"\u0000array{len(arrays) - 1}"}}
        marked.append(mutation)
    text = json.dumps(marked, separators=(",", ":"), ensure_ascii=False)
    for index, array in enumerate(arrays):
        text = text.replace(json.dumps(f"\u0000array{index}"), array)
    return hashlib.sha256(text.encode()).hexdigest()


def chunk_page_query(now: int, limit: int, offset: int) -> str:
    """One page of the source chunks, in a fixed order."""
    return (f"FROM record:{CHUNK_KIND} AT VALID {now} KNOWN HEAD "
            f"PROJECT id, path, text ORDER BY id LIMIT {limit} OFFSET {offset}")


def vector_page_query(now: int, limit: int, offset: int) -> str:
    """One page of the chunks that already have a vector."""
    return (f"FROM vector:{VECTOR_KIND} AT VALID {now} KNOWN HEAD "
            f"PROJECT subject_id ORDER BY subject_id LIMIT {limit} OFFSET {offset}")


def lacking(chunks: list[dict], have: set[str]) -> list[dict]:
    """The chunks of a page that no vector names yet."""
    return [row for row in chunks if value_of(row, "id") not in have]


def collection_request(scope: str, dimensions: int) -> dict:
    return {"scope": scope, "collection_id": COLLECTION, "vectors": [{
        "name": VECTOR_NAME, "field": VECTOR_FIELD, "kind": "dense", "dimensions": dimensions,
        "metric": "cosine", "memory_tier": "pinned"}]}


def index_request(scope: str) -> dict:
    return {"scope": scope, "collection_id": COLLECTION, "vector_name": VECTOR_NAME,
            "configuration": {"kind": "hnsw", "m": 16, "ef_construction": 100, "max_level": 6,
                              "seed": 7, "filter_properties": []},
            "build_policy": {"kind": "cpu"}, "max_storage_keys": MAX_KEYS}


def search_request(scope: str, values: list[float], top_k: int, approximate: bool, now: int) -> dict:
    mode = ({"mode": "require_approximate", "exact_rerank": top_k * 4, "ef_search": top_k * 8}
            if approximate else {"mode": "exact"})
    return {"scope": scope, "valid_at": now, "collection_id": COLLECTION, "vector_name": VECTOR_NAME,
            "query": {"kind": "dense", "values": values}, "top_k": top_k, "mode": mode,
            "max_storage_keys": MAX_KEYS}


def value_of(row: dict, column: str):
    """A column of a query row, whichever of the two shapes the engine's answer has."""
    cell = (row.get("values") or row).get(column)
    return cell.get("value") if isinstance(cell, dict) else cell


class Engine:
    """The served engine, through its Python client, as the project's operator."""

    def __init__(self, url: str, project: Path):
        sys.path.insert(0, str(ROOT / "sdks/python/src"))
        from rrd_client import RequestOptions, RrdClient

        located = tomllib.loads((project / ".rrflow/config.toml").read_text(encoding="utf-8"))
        operator = json.loads((project / located["operator_credential"]).read_text(encoding="utf-8"))
        self.options_type = RequestOptions
        self.instance = located["identity"]["instance_id"]
        # An index build and a search over many vectors take longer than the client's five seconds.
        self.client = RrdClient(url, self.instance, request_timeout=300.0, max_attempts=1,
                                max_response_bytes=16 * 1024 * 1024)
        self.scope = f"instance:{self.instance}"
        self.calls = 0
        self.session = self.client.create_session(
            operator["principal_id"], operator["credential"],
            {"limits": {"idle_timeout_ms": 600_000, "absolute_timeout_ms": 3_600_000, "max_open_transactions": 2}},
            self.options(mutation=True))

    def options(self, mutation: bool = False, paths: dict | None = None, seconds: int = 300):
        self.calls += 1
        name = f"supply-vectors-{self.calls}"
        return self.options_type(
            request_id=name, operation_id=name,
            idempotency_key=f"{name}-{time.time_ns()}" if mutation else None,
            deadline_unix_ms=int(time.time() * 1000) + seconds * 1000,
            session=getattr(self, "session", None), path_parameters=paths or {})

    def call(self, operation: str, payload: dict, mutation: bool = False, paths: dict | None = None):
        return self.client.call(operation, payload, self.options(mutation, paths))

    def query(self, text: str, rows: int) -> list[dict]:
        answer = self.call("query-execute", {
            "scope": self.scope, "query": text, "parameters": {},
            "budget": {"max_storage_keys": MAX_KEYS, "max_rows": rows, "max_output_bytes": 262_144,
                       "max_batch_rows": rows}})
        return answer.get("rows", [])

    def commit(self, mutations: list[dict], digest: str) -> None:
        """One commit, with the digest of its mutations. The digest is computed here and not
        taken from a preview: on a loaded project a preview answers with more than 16 MiB,
        which no client of the engine accepts."""
        lease = self.call("transaction-begin", {"scope": "data", "timeout_ms": 120_000}, mutation=True)
        paths = {"transaction": str(lease["transaction_id"])}
        self.call("transaction-commit", {"mutations": mutations, "operation_sha256": digest},
                  mutation=True, paths=paths)

    def ensure_vector_table(self) -> bool:
        """Adds the table the vectors live in, keeping every table that exists. True when added."""
        schema = self.call("data-schema-read", {"scope": self.scope, "max_storage_keys": 4096})["schema"]
        if f"TABLE {VECTOR_KIND} " in schema["statements"]:
            return False
        schema["revision"] += 1
        schema["migration"] = f"add the table of vectors for {CHUNK_KIND}"
        schema["statements"] += f"TABLE {VECTOR_KIND} vector SCHEMALESS;\n"
        mutations = [{"mutation": "put_schema", "schema": schema}]
        # The schema goes back with its fields in the order the engine sent them.
        self.commit(mutations, operation_sha256(mutations))
        return True


def run(arguments) -> dict:
    engine = Engine(arguments.url, Path(arguments.project))
    report = {"url": arguments.url, "instance": engine.instance, "embedder": arguments.embedder,
              "model": arguments.model, "dimensions": None, "steps": [], "written": 0}
    began = time.time()

    def step(name: str, **facts) -> None:
        entry = {"name": name, "seconds": round(time.time() - began, 1), **facts}
        report["steps"].append(entry)
        print(json.dumps(entry), flush=True)

    # The embedder says how long its arrays are; the collection is declared with that.
    dimensions = arguments.dimensions or len(
        embed(["dimension probe"], arguments.embedder, arguments.endpoint, arguments.model, 0)[0])
    report["dimensions"] = dimensions
    step("table", added=engine.ensure_vector_table())
    engine.call("vector-collection-ensure", collection_request(engine.scope, dimensions), mutation=True)
    step("collection", dimensions=dimensions)

    # The engine has no read that answers "which chunks have no vector": a join is bounded at
    # 64 rows. So the process reads which chunks have one, then walks the chunks in pages.
    have: set[str] = set()
    while True:
        page = engine.query(vector_page_query(int(time.time() * 1000), PAGE, len(have)), PAGE)
        have.update(value_of(row, "subject_id") for row in page)
        if len(page) < PAGE:
            break
    step("vectors already there", count=len(have))
    offset = 0
    while report["written"] < arguments.limit:
        now = int(time.time() * 1000)
        page = engine.query(chunk_page_query(now, arguments.batch, offset), arguments.batch)
        if not page:
            break
        offset += len(page)
        rows = lacking(page, have)
        if not rows:
            continue
        texts = [value_of(row, "text") or "" for row in rows]
        arrays = embed(texts, arguments.embedder, arguments.endpoint, arguments.model, dimensions)
        mutations = [vector_mutation(value_of(row, "id"), value_of(row, "path") or "", array, now)
                     for row, array in zip(rows, arrays)]
        for group in commits(mutations):
            engine.commit(group, operation_sha256(group))
        report["written"] += len(rows)
        step("vectors written", total=report["written"])
    step("every chunk read so far has a vector" if report["written"] < arguments.limit else "limit reached",
         written=report["written"], chunks_walked=offset)

    built = engine.call("vector-index-ensure", index_request(engine.scope), mutation=True)
    step("index built", indexed_vectors=built.get("index", {}).get("indexed_vectors"))

    if arguments.query:
        now = int(time.time() * 1000)
        values = embed([arguments.query], arguments.embedder, arguments.endpoint, arguments.model, dimensions)[0]
        answers = {}
        for name, approximate in (("exact", False), ("index", True)):
            asked = time.time()
            found = engine.call("vector-search", search_request(engine.scope, values, arguments.top_k, approximate, now))
            answers[name] = {
                "milliseconds": round((time.time() - asked) * 1000),
                "access_path": found.get("access_path"),
                "hits": [{"chunk": hit["subject"]["id"], "score": hit.get("score")} for hit in found["hits"]],
            }
        exact = [hit["chunk"] for hit in answers["exact"]["hits"]]
        index = [hit["chunk"] for hit in answers["index"]["hits"]]
        wanted = ", ".join(f'"{chunk}"' for chunk in exact)
        rows = engine.query(f"FROM record:{CHUNK_KIND} AT VALID {now} KNOWN HEAD WHERE id IN ({wanted}) "
                            f"PROJECT id, path, start_line LIMIT {len(exact)}", len(exact)) if exact else []
        where = {value_of(row, "id"): f'{value_of(row, "path")}:{value_of(row, "start_line")}' for row in rows}
        report["search"] = {
            "query": arguments.query, "top_k": arguments.top_k, "answers": answers,
            "index_agrees_with_exact": len(set(exact) & set(index)), "of": len(exact),
            "found": [where.get(chunk, chunk) for chunk in exact],
        }
        step("searched", index_agrees_with_exact=f'{report["search"]["index_agrees_with_exact"]} of {len(exact)}')
    report["seconds"] = round(time.time() - began, 1)
    return report


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--url", required=True, help="the served engine")
    parser.add_argument("--project", required=True, help="the installed project, for its operator credential")
    parser.add_argument("--embedder", required=True, choices=("openai", "ollama", "stand-in"))
    parser.add_argument("--endpoint", help="the embedding endpoint's full address")
    parser.add_argument("--model", help="the model the endpoint is asked for")
    parser.add_argument("--dimensions", type=int, default=0, help="for the stand-in; otherwise taken from the embedder")
    parser.add_argument("--batch", type=int, default=64)
    parser.add_argument("--limit", type=int, default=1_000_000, help="stop after this many chunks")
    parser.add_argument("--query", help="a question to search for once the vectors are in")
    parser.add_argument("--top-k", type=int, default=10)
    parser.add_argument("--out", help="where to write the report")
    arguments = parser.parse_args(argv)
    if arguments.embedder == "stand-in":
        arguments.dimensions = arguments.dimensions or 256
        arguments.model = "word-hash stand-in (not a language model)"
    elif not arguments.endpoint or not arguments.model:
        parser.error("--endpoint and --model are needed for an embedder that is not the stand-in")
    report = run(arguments)
    if arguments.out:
        Path(arguments.out).write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
