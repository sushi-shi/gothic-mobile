#!/usr/bin/env python3
"""Gate tests for the R8 numeric-shape authority (tools/java/validate_numeric_shape.py).

Every "these agree / this is stable" assertion is paired with a negative control
that perturbs the input and confirms the assertion then *fails* (rulebook R3: a
gate is trusted only once shown able to go red).

These require the materialized `_originals/` (run `just bootstrap` first) and
fail loudly if it is absent — they never skip-as-pass (GATES.md rule 2).
"""

from __future__ import annotations

import io
import json
import sys
import unittest
import zipfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(TOOLS / "corpus"))
sys.path.insert(0, str(TOOLS / "java"))

import classfile  # noqa: E402
import corpus  # noqa: E402
import validate_numeric_shape as vns  # noqa: E402


def baseline_bytes() -> bytes:
    return vns.baseline_payload()


class BuildShapeTest(unittest.TestCase):
    def setUp(self):
        self.data = vns.build_shapes()

    def test_covers_the_whole_transliteration_surface(self):
        # The baseline's 515 methods across a/b/c/d/HG (Phase 1 CLASS_MAP.md).
        self.assertEqual(self.data["method_count"], 515)
        per_class = {c: 0 for c in vns.GAME_CLASSES}
        for m in self.data["methods"]:
            per_class[m["class"]] += 1
        self.assertEqual(per_class, {"c": 305, "HG": 101, "a": 99, "b": 5, "d": 5})

    def test_shape_is_not_vacuous(self):
        # The extractor must find real numeric opcodes, not compare empties.
        total = sum(len(m["numeric_shape"]) for m in self.data["methods"])
        with_ops = sum(1 for m in self.data["methods"] if m["numeric_shape"])
        self.assertGreater(total, 1000)
        self.assertGreater(with_ops, 100)
        # And every recorded opcode is one of the tracked numeric opcodes.
        tracked = set(vns.TRACKED)
        for m in self.data["methods"]:
            for op in m["numeric_shape"]:
                self.assertIn(op, tracked)

    def test_known_shapes_match_the_bytecode(self):
        """Two hand-verified methods (cross-checked against javap) pin the order,
        including the sign of a shift and the int-vs-float divide R8 cares about."""
        index = vns._shape_index(self.data)
        # HG.b(int,int) = random-in-range: i2 + ((rand & MAX) % ((i3-i2)+1)).
        # Bytecode order (javap): isub, iadd, iand, irem, iadd — note isub/iadd
        # precede the mask, which a naive read of the Java would get backwards.
        self.assertEqual(
            index["HG.b:(II)I"], ["isub", "iadd", "iand", "irem", "iadd"]
        )
        # b.run(): two packed-short unpacks; the high half uses a SIGNED >> (ishr,
        # not iushr) — an R8-relevant distinction a decompiler can blur.
        self.assertEqual(
            index["b.run:()V"], ["iand", "i2s", "iand", "ishr", "i2s"]
        )

    def test_shape_matches_an_independent_walk(self):
        """Recompute one method's shape straight from classfile.instructions and
        confirm the tool agrees (no hidden transform)."""
        members = {n: d for n, d in corpus.jar_members(baseline_bytes())}
        info = classfile.parse_class("HG.class", members["HG.class"])
        code_by_key = vns._raw_code_by_key(members["HG.class"])
        target = next(m for m in info.methods
                      if m.name == "b" and m.descriptor == "(II)I")
        code = code_by_key[(target.name, target.descriptor)]
        independent = [
            vns.NUMERIC_OPCODES[op]
            for _, op, _ in classfile.instructions(code)
            if op in vns.NUMERIC_OPCODES
        ]
        index = vns._shape_index(self.data)
        self.assertEqual(index["HG.b:(II)I"], independent)


class DeterminismTest(unittest.TestCase):
    def test_render_regenerates_byte_identical(self):
        self.assertEqual(
            vns.render(vns.build_shapes()),
            vns.render(vns.build_shapes()),
        )


class CanFailTest(unittest.TestCase):
    """The gate's red-on-defect proofs (R3)."""

    def test_self_test_mode_passes(self):
        # The shipped --self-test must succeed (it proves the check can go red).
        self.assertEqual(vns.self_test(), 0)

    def test_perturbing_a_shape_is_detected(self):
        """Negative control: change one opcode in one method's shape and confirm
        the byte-identical render used by --check diverges and names it."""
        data = vns.build_shapes()
        clean = vns.render(data)
        mutated = json.loads(clean.decode("utf-8"))
        victim = next(m for m in mutated["methods"] if m["numeric_shape"])
        key = f"{victim['class']}.{victim['name']}:{victim['descriptor']}"
        victim["numeric_shape"] = victim["numeric_shape"] + ["fdiv"]
        dirty = vns.render(mutated)
        self.assertNotEqual(clean, dirty)
        want = vns._shape_index(json.loads(clean))
        have = vns._shape_index(json.loads(dirty))
        drifted = [k for k in want if want.get(k) != have.get(k)]
        self.assertEqual(drifted, [key])

    def test_flipping_a_code_byte_moves_the_shape_or_breaks_the_class(self):
        """Negative control at the bytecode level: mutating an arithmetic opcode
        in the class bytes must change that method's extracted shape (or the
        class fails to parse — also a detectable change)."""
        members = {n: d for n, d in corpus.jar_members(baseline_bytes())}
        hg = members["HG.class"]
        code_by_key = vns._raw_code_by_key(hg)
        code = code_by_key[("b", "(II)I")]
        # Locate the first tracked numeric opcode's absolute position in the class
        # by finding the unique code byte-run; simplest robust check: rebuild the
        # shape after turning an idiv/irem into a different op inside the code and
        # confirm the mnemonic list changes.
        shape_before = [
            vns.NUMERIC_OPCODES[op]
            for _, op, _ in classfile.instructions(code)
            if op in vns.NUMERIC_OPCODES
        ]
        # irem (0x70) -> idiv (0x6c): a one-byte change to an arithmetic opcode.
        idx = code.index(0x70)
        mutated_code = code[:idx] + bytes([0x6C]) + code[idx + 1:]
        shape_after = [
            vns.NUMERIC_OPCODES[op]
            for _, op, _ in classfile.instructions(mutated_code)
            if op in vns.NUMERIC_OPCODES
        ]
        self.assertNotEqual(shape_before, shape_after)
        self.assertIn("irem", shape_before)
        self.assertIn("idiv", shape_after)


class ParserSafetyTest(unittest.TestCase):
    def test_raw_code_walk_rejects_truncated_class(self):
        members = {n: d for n, d in corpus.jar_members(baseline_bytes())}
        with self.assertRaises(classfile.ClassFormatError):
            vns._raw_code_by_key(members["c.class"][:128])


if __name__ == "__main__":
    unittest.main()
