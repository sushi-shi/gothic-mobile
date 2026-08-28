#!/usr/bin/env python3
"""Integrity gate for the reviewed naming ledger `java/reconstruction/symbols.toml`.

R10 forbids inventing identity from an obfuscated letter, and R14 forbids stale
docs / dangling references. This checks that every named member in the ledger is
a REAL `(obf, descriptor)` pair in the baseline bytecode (so a typo'd descriptor
or a member that drifted between builds cannot masquerade as reviewed naming),
that all five game classes are named with a role, that semantic names are
non-empty and unique within a class, and that confidences are well-formed.

The bytecode is the authority (rulebook R2): membership is checked against the
class files parsed by `tools/corpus/classfile.py`, never a decompiler.

Modes:
  * (default / ``--check``) validate; non-zero exit on any problem.
  * ``--self-test``          inject a bogus entry and confirm it is caught (R3).
"""

from __future__ import annotations

import sys
import tomllib
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO / "tools" / "corpus"))

import classfile  # noqa: E402
import corpus  # noqa: E402

SYMBOLS = REPO / "java" / "reconstruction" / "symbols.toml"
BASELINE = "handygames_en_v10"
GAME_CLASSES = ["a", "b", "c", "d", "HG"]
CONFIDENCES = {"high", "medium", "low"}


def baseline_members() -> dict[str, dict[str, set[tuple[str, str]]]]:
    payload = next(
        b.payload for b in corpus.official_builds() if b.build_id == BASELINE
    )
    members = {n: d for n, d in corpus.jar_members(payload)}
    out: dict[str, dict[str, set[tuple[str, str]]]] = {}
    for cls in GAME_CLASSES:
        info = classfile.parse_class(f"{cls}.class", members[f"{cls}.class"])
        out[cls] = {
            "field": {(f.name, f.descriptor) for f in info.fields},
            "method": {(m.name, m.descriptor) for m in info.methods},
        }
    return out


def load_ledger(text: str | None = None) -> dict:
    if text is None:
        return tomllib.loads(SYMBOLS.read_text(encoding="utf-8"))
    return tomllib.loads(text)


def validate(ledger: dict, real: dict) -> list[str]:
    problems: list[str] = []
    classes = ledger.get("classes", {})
    for cls in GAME_CLASSES:
        if cls not in classes:
            problems.append(f"class {cls} is not named in the ledger")
    for cls, cinfo in classes.items():
        if cls not in real:
            problems.append(f"ledger names unknown class {cls!r}")
            continue
        if not cinfo.get("semantic"):
            problems.append(f"class {cls} has no semantic name")
        if not cinfo.get("role"):
            problems.append(f"class {cls} has no role")
        if cinfo.get("confidence") not in CONFIDENCES:
            problems.append(f"class {cls} confidence not in {CONFIDENCES}")
        seen: dict[str, int] = {}
        seen_members: dict[tuple[str, str, str], int] = {}
        for kind in ("field", "method"):
            for entry in cinfo.get(kind, []):
                obf = entry.get("obf")
                desc = entry.get("descriptor")
                sem = entry.get("semantic")
                conf = entry.get("confidence")
                where = f"{cls}.{kind} {obf}:{desc} ({sem})"
                if not sem:
                    problems.append(f"{where}: empty semantic name")
                if conf not in CONFIDENCES:
                    problems.append(f"{where}: confidence {conf!r} not in {CONFIDENCES}")
                if not entry.get("evidence"):
                    problems.append(f"{where}: missing evidence")
                if (obf, desc) not in real[cls][kind]:
                    problems.append(
                        f"{where}: no such {kind} in baseline {cls}.class bytecode"
                    )
                if sem:
                    seen[sem] = seen.get(sem, 0) + 1
                key = (kind, obf, desc)
                seen_members[key] = seen_members.get(key, 0) + 1
        dups = sorted(n for n, c in seen.items() if c > 1)
        if dups:
            problems.append(f"class {cls}: duplicate semantic names {dups}")
        # One member, one name: two entries claiming the same (obf, descriptor)
        # mean the ledger is not a function — the exact defect behind G-15
        # (schedule_animation vs insert_menu_row both naming HG.a:(IIIIII)V).
        member_dups = sorted(
            f"{k}:{o}:{d}" for (k, o, d), c in seen_members.items() if c > 1
        )
        if member_dups:
            problems.append(
                f"class {cls}: multiple entries claim one member: {member_dups}"
            )
    return problems


def check() -> int:
    real = baseline_members()
    ledger = load_ledger()
    problems = validate(ledger, real)
    if problems:
        print("symbols-check FAIL:", file=sys.stderr)
        for p in problems:
            print(f"  - {p}", file=sys.stderr)
        return 1
    named = sum(
        len(c.get("field", [])) + len(c.get("method", []))
        for c in ledger["classes"].values()
    )
    print(
        f"symbols-check OK: all {named} named members resolve to real "
        f"(obf, descriptor) pairs; {len(ledger['classes'])} classes named."
    )
    return 0


def self_test() -> int:
    """R3: a ledger with one member whose descriptor does not exist must fail."""
    real = baseline_members()
    good = load_ledger()
    if validate(good, real):
        print("self-test FAIL: the committed ledger already has problems", file=sys.stderr)
        return 1
    # Inject a member that cannot exist (bogus descriptor) and confirm it is caught.
    bogus = load_ledger()
    bogus["classes"]["HG"].setdefault("method", []).append(
        {
            "obf": "zzz",
            "descriptor": "(Lnope;)V",
            "semantic": "does_not_exist",
            "evidence": "injected",
            "confidence": "low",
        }
    )
    problems = validate(bogus, real)
    if not any("no such method" in p for p in problems):
        print("self-test FAIL: a bogus member was not flagged", file=sys.stderr)
        return 1
    print(
        "symbols --self-test OK: an injected non-existent member is caught "
        "(gate can go red)."
    )
    return 0


def main(argv: list[str]) -> int:
    if not argv or argv[0] == "--check":
        return check()
    if argv[0] == "--self-test":
        return self_test()
    print(__doc__)
    return 2


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
