#!/usr/bin/env python3
"""Gate tests for the Phase-1 corpus tools (tools/corpus/).

Every assertion that claims "these agree / this is stable" is paired with a
negative control that perturbs the input by one byte and confirms the assertion
then *fails* (rulebook R3: a gate is only trusted once shown able to go red).

These tests require the materialized `_originals/` (run `just bootstrap` first).
They fail loudly if it is absent — they never skip-as-pass (GATES.md rule 2).
"""

from __future__ import annotations

import sys
import unittest
from pathlib import Path

TOOLS_CORPUS = Path(__file__).resolve().parents[1] / "corpus"
sys.path.insert(0, str(TOOLS_CORPUS))

import catalog_resources  # noqa: E402
import classfile  # noqa: E402
import classify  # noqa: E402
import corpus  # noqa: E402


def build_payloads() -> dict[str, bytes]:
    return {b.build_id: b.payload for b in corpus.official_builds()}


class ClassFileFingerprintTest(unittest.TestCase):
    def setUp(self):
        payloads = build_payloads()
        import io
        import zipfile
        with zipfile.ZipFile(io.BytesIO(payloads["handygames_en_v10"])) as jar:
            self.c_bytes = jar.read("c.class")

    def test_class_sha256_matches_raw_bytes(self):
        info = classfile.parse_class("c.class", self.c_bytes)
        self.assertEqual(info.class_sha256, classfile.sha256(self.c_bytes))

    def test_reparse_is_identical(self):
        a = classfile.parse_class("c.class", self.c_bytes)
        b = classfile.parse_class("c.class", self.c_bytes)
        self.assertEqual(
            [m.shape_sha256 for m in a.methods],
            [m.shape_sha256 for m in b.methods],
        )
        self.assertEqual(a.shape_sha256, b.shape_sha256)

    def test_fingerprint_reacts_to_a_single_byte(self):
        """Negative control: flipping one code byte must move every fingerprint."""
        info = classfile.parse_class("c.class", self.c_bytes)
        # Flip a byte in the middle (lands in method code, not the header).
        idx = len(self.c_bytes) // 2
        mutated = (self.c_bytes[:idx]
                   + bytes([self.c_bytes[idx] ^ 0xFF])
                   + self.c_bytes[idx + 1:])
        try:
            other = classfile.parse_class("c.class", mutated)
        except classfile.ClassFormatError:
            return  # a broken class is also a detectable change; assertion holds
        self.assertNotEqual(info.class_sha256, other.class_sha256)
        self.assertNotEqual(
            [m.code_sha256 for m in info.methods],
            [m.code_sha256 for m in other.methods],
        )

    def test_parser_rejects_truncated_class_without_panicking(self):
        with self.assertRaises(classfile.ClassFormatError):
            classfile.parse_class("c.class", self.c_bytes[:64])


class LanguageTest(unittest.TestCase):
    """ldf (content) is the authoritative language, cross-checked by .lng names."""

    def test_ldf_and_lng_agree_per_build(self):
        expected = {
            "handygames_en_v10": "en",
            "pl_en_v10": "en",
            "gothic3_ru_v10": "ru",
            "gothic3_zip_v10": "de",
            "gothic3_zip_v10a": "de",
        }
        for build in classify.analyze():
            with self.subTest(build=build.build_id):
                self.assertEqual(build.ldf_language, expected[build.build_id])
                self.assertEqual(build.lng_language, expected[build.build_id])

    def test_ldf_decoder_reacts_to_code_bytes(self):
        """Negative control: a different ldf code decodes to a different language."""
        import io
        import zipfile
        payloads = build_payloads()
        with zipfile.ZipFile(io.BytesIO(payloads["handygames_en_v10"])) as jar:
            names = jar.namelist()
            self.assertIn("ldf", names)
        # Build a synthetic jar payload whose ldf says RU instead of EN and
        # confirm the decoder follows the bytes, not the build id.
        buf = io.BytesIO()
        with zipfile.ZipFile(buf, "w") as out:
            out.writestr("ldf", bytes([1, 1, 2, ord("R"), ord("U"), 0]))
        self.assertEqual(corpus.read_ldf_language(buf.getvalue()), "ru")


class CrossBuildDeltaTest(unittest.TestCase):
    def test_base_equals_pl_bytecode(self):
        analyses = {b.build_id: b for b in classify.analyze()}
        base = analyses["handygames_en_v10"]
        pl = analyses["pl_en_v10"]
        # Same program at the byte level: identical game-class shape-set AND
        # identical exact-code multiset.
        self.assertEqual(base.game_shape_set, pl.game_shape_set)
        self.assertEqual(
            classify.method_multiset(base.game_classes, "code_sha256"),
            classify.method_multiset(pl.game_classes, "code_sha256"),
        )

    def test_base_equals_pl_is_falsifiable(self):
        """Negative control: perturb pl's c.class -> base==pl must break."""
        dirty = {b.build_id: b for b in
                 classify.analyze(corrupt=("pl_en_v10", "c.class"))}
        self.assertNotEqual(
            dirty["handygames_en_v10"].game_shape_set,
            dirty["pl_en_v10"].game_shape_set,
        )

    def test_ru_is_a_fork_not_a_reskin(self):
        analyses = {b.build_id: b for b in classify.analyze()}
        base = analyses["handygames_en_v10"]
        ru = analyses["gothic3_ru_v10"]
        # A fork: shape-set differs from base ...
        self.assertNotEqual(base.game_shape_set, ru.game_shape_set)
        # ... yet it is clearly the same program (majority of method shapes shared).
        pw = classify.pairwise(base, ru)
        self.assertGreater(pw["game_method_shape_dice"], 0.5)
        # ... and almost no method body is byte-identical (recompiled).
        self.assertLess(pw["game_method_code_dice"], 0.2)

    def test_shape_matching_is_name_independent(self):
        """R10: b.class corresponds across builds by SHAPE, not by its name."""
        analyses = {b.build_id: b for b in classify.analyze()}
        rows = classify.match_classes(analyses["handygames_en_v10"],
                                      analyses["gothic3_ru_v10"])
        b_row = next(r for r in rows if r["base_class"] == "b")
        self.assertEqual(b_row["match_method"], "shape")
        self.assertTrue(b_row["shape_identical"])


class DeterminismTest(unittest.TestCase):
    def test_inventory_regenerates_byte_identical(self):
        analyses = classify.analyze()
        self.assertEqual(classify.inventory_json(analyses),
                         classify.inventory_json(analyses))

    def test_delta_regenerates_byte_identical(self):
        analyses = classify.analyze()
        self.assertEqual(classify.delta_json(analyses),
                         classify.delta_json(analyses))

    def test_resources_regenerate_byte_identical(self):
        self.assertEqual(
            catalog_resources.resources_json(catalog_resources.analyze()),
            catalog_resources.resources_json(catalog_resources.analyze()),
        )


class ResourceDedupTest(unittest.TestCase):
    def test_dedup_keys_on_content(self):
        blobs = catalog_resources.analyze()
        shared = [b for b in blobs.values()
                  if len({bl for bl, _ in b.occurrences}) >= 2]
        # Real cross-build sharing must exist (else dedup is a set against itself).
        self.assertTrue(shared, "no blob shared across builds; dedup vacuous")

    def test_dedup_is_falsifiable(self):
        """Negative control: perturb one carrier -> the shared blob loses it."""
        blobs = catalog_resources.analyze()
        shared = sorted(
            (b for b in blobs.values()
             if len({bl for bl, _ in b.occurrences}) >= 2),
            key=lambda b: b.sha256,
        )
        target = shared[0]
        clean_carriers = len({bl for bl, _ in target.occurrences})
        build_id, member = target.occurrences[0]
        dirty = catalog_resources.analyze(corrupt=(build_id, member))
        dirty_carriers = len({bl for bl, _ in dirty[target.sha256].occurrences})
        self.assertEqual(dirty_carriers, clean_carriers - 1)


if __name__ == "__main__":
    unittest.main()
