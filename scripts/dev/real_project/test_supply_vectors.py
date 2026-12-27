"""Unit tests for the parts of the vector supplier that need no engine and no embedder."""
from __future__ import annotations

import json
import math
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import supply_vectors as supply  # noqa: E402


class StandInTests(unittest.TestCase):
    def test_the_stand_in_is_a_unit_vector_of_the_asked_size_and_the_same_every_time(self):
        first = supply.stand_in_vector("fn follow_attunement() { edit follow }", 64)
        self.assertEqual(len(first), 64)
        self.assertAlmostEqual(math.sqrt(sum(value * value for value in first)), 1.0, places=4)
        self.assertEqual(first, supply.stand_in_vector("fn follow_attunement() { edit follow }", 64))

    def test_texts_that_share_words_are_closer_than_texts_that_share_none(self):
        dot = lambda a, b: sum(x * y for x, y in zip(a, b))
        query = supply.stand_in_vector("attunement follow edit", 256)
        near = supply.stand_in_vector("the follower relearns an edit during attunement follow", 256)
        far = supply.stand_in_vector("compression codec parquet zstd level", 256)
        self.assertGreater(dot(query, near), dot(query, far))

    def test_a_text_with_no_word_still_gets_a_vector_that_is_not_all_zero(self):
        self.assertEqual(sum(supply.stand_in_vector("{{ }} ;; 12", 8)), 1.0)


class EmbedderTests(unittest.TestCase):
    def test_both_endpoint_shapes_are_read_and_the_request_names_the_model(self):
        sent = []

        def post(url, body):
            sent.append((url, body))
            if url.endswith("/v1/embeddings"):
                return {"data": [{"embedding": [0.1, 0.2]}, {"embedding": [0.3, 0.4]}]}
            return {"embeddings": [[0.5, 0.6], [0.7, 0.8]]}

        self.assertEqual(supply.embed(["a", "b"], "openai", "http://h/v1/embeddings", "m", 0, post), [[0.1, 0.2], [0.3, 0.4]])
        self.assertEqual(supply.embed(["a", "b"], "ollama", "http://h/api/embed", "m", 0, post), [[0.5, 0.6], [0.7, 0.8]])
        self.assertEqual(sent[0], ("http://h/v1/embeddings", {"model": "m", "input": ["a", "b"]}))

    def test_an_embedder_that_returns_the_wrong_number_of_arrays_is_refused(self):
        with self.assertRaisesRegex(RuntimeError, "returned 1 arrays for 2 texts"):
            supply.embed(["a", "b"], "ollama", "u", "m", 0, lambda url, body: {"embeddings": [[1.0]]})


class RequestTests(unittest.TestCase):
    def test_a_vector_names_its_chunk_as_subject_and_carries_raw_floats(self):
        mutation = supply.vector_mutation("chunk-1", "src/lib.rs", [0.25, -0.5], 1234)
        self.assertEqual(mutation["subject"], {"kind": "source-chunk", "id": "chunk-1"})
        self.assertEqual(mutation["reference"], {"kind": "source-chunk-vector", "id": "chunk-1"})
        self.assertEqual(mutation["value"], {"kind": "dense", "values": [0.25, -0.5]})
        self.assertEqual(mutation["valid_from"], 1234)

    def test_commits_keep_their_order_and_stay_under_the_byte_limit(self):
        mutations = [supply.vector_mutation(f"c{index}", "p", [0.5] * 100, 1) for index in range(10)]
        size = len(json.dumps(mutations[0]))
        groups = supply.commits(mutations, limit=size * 3 + 10)
        self.assertEqual([len(group) for group in groups], [3, 3, 3, 1])
        self.assertEqual([m for group in groups for m in group], mutations)
        self.assertEqual(supply.commits([]), [])
        self.assertEqual(len(supply.commits(mutations[:1], limit=1)), 1, "one mutation larger than the limit still goes")

    def test_the_search_asks_exactly_or_through_the_index(self):
        exact = supply.search_request("instance:x", [1.0], 5, False, 9)
        index = supply.search_request("instance:x", [1.0], 5, True, 9)
        self.assertEqual(exact["mode"], {"mode": "exact"})
        self.assertEqual(index["mode"]["mode"], "require_approximate")
        self.assertEqual(exact["query"], {"kind": "dense", "values": [1.0]})

    def test_chunks_and_vectors_are_read_in_pages_of_a_fixed_order(self):
        self.assertEqual(supply.chunk_page_query(42, 64, 128),
                         "FROM record:source-chunk AT VALID 42 KNOWN HEAD PROJECT id, path, text ORDER BY id LIMIT 64 OFFSET 128")
        self.assertIn("FROM vector:source-chunk-vector AT VALID 42 KNOWN HEAD PROJECT subject_id ORDER BY subject_id",
                      supply.vector_page_query(42, 1000, 0))

    def test_only_chunks_no_vector_names_are_given_one(self):
        page = [{"id": "a"}, {"values": {"id": {"type": "string", "value": "b"}}}, {"id": "c"}]
        self.assertEqual(supply.lacking(page, {"b"}), [{"id": "a"}, {"id": "c"}])
        self.assertEqual(supply.lacking(page, {"a", "b", "c"}), [])

    def test_a_32_bit_float_is_written_as_the_engine_writes_it(self):
        for value, text in ((0.1, "0.1"), (1.0, "1.0"), (0.0, "0.0"), (-0.0, "-0.0"), (-2.5, "-2.5"),
                            (1e-7, "1e-7"), (0.000012, "0.000012"), (0.00001, "0.00001"), (0.000001, "0.000001"),
                            (123456.79, "123456.79"), (16777216.0, "16777216.0"), (1.5e10, "15000000000.0"),
                            (1e16, "1e16"), (3.4028235e38, "3.4028235e38"), (0.33333334, "0.33333334"),
                            (1.17549435e-38, "1.1754944e-38")):
            self.assertEqual(supply.f32_text(value), text, value)

    def test_the_digest_covers_vectors_as_the_engine_writes_them(self):
        mutations = [supply.vector_mutation("c1", "a.rs", [0.1, 1.0, 0.0], 5)]
        expected = ('[{"mutation":"put_vector","reference":{"kind":"source-chunk-vector","id":"c1"},'
                    '"subject":{"kind":"source-chunk","id":"c1"},"collection_id":"source-chunks",'
                    '"vector_name":"content","field":"content-embedding","valid_from":5,'
                    '"value":{"kind":"dense","values":[0.1,1.0,0.0]},'
                    '"properties":{"path":{"type":"string","value":"a.rs"}}}]')
        self.assertEqual(supply.operation_sha256(mutations), __import__("hashlib").sha256(expected.encode()).hexdigest())

    def test_the_digest_of_mutations_without_floats_is_over_their_compact_form(self):
        self.assertEqual(supply.operation_sha256([{"mutation": "put_schema", "schema": {"revision": 2}}]),
                         __import__("hashlib").sha256(b'[{"mutation":"put_schema","schema":{"revision":2}}]').hexdigest())

    def test_a_row_is_read_in_either_shape_the_engine_answers_in(self):
        self.assertEqual(supply.value_of({"values": {"id": {"type": "string", "value": "c1"}}}, "id"), "c1")
        self.assertEqual(supply.value_of({"id": "c1"}, "id"), "c1")


if __name__ == "__main__":
    unittest.main()
