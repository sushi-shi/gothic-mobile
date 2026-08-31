#!/usr/bin/env python3
"""Validate and report the finite behavioral-oracle coverage inventory.

This does not pretend that screenshots can enumerate every runtime path.  It
defines two useful denominators instead: exact differential frame checkpoints,
and executable regression obligations for the high-risk bug surfaces. Covered
frame rows must exist in the route files; pending rows must carry executable
substitute evidence and a reason. The complete route shot set is two-sided, so
new untracked shots and silently removed shots both fail.
"""

from __future__ import annotations

import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
MANIFEST = ROOT / "transliteration/audits/oracle-coverage.toml"
ROUTES = ROOT / "tools/transliteration/java-me/routes"
SHOT = re.compile(r"^shot\s+(\S+)", re.MULTILINE)


def validate(data: dict) -> list[str]:
    problems: list[str] = []
    checkpoints = data.get("frame_checkpoint", [])
    regressions = data.get("regression", [])

    ids = [row.get("id") for row in checkpoints]
    if any(not isinstance(item, str) or not item for item in ids):
        problems.append("every frame checkpoint needs a non-empty id")
    if len(set(ids)) != len(ids):
        problems.append("frame checkpoint ids are not unique")

    covered_pairs: set[tuple[str, str]] = set()
    covered = 0
    for row in checkpoints:
        label = f"frame checkpoint {row.get('id')!r}"
        status = row.get("status")
        if status == "covered":
            covered += 1
            route = row.get("route")
            shot = row.get("label")
            if not isinstance(route, str) or not isinstance(shot, str):
                problems.append(f"{label}: covered rows need route and label")
                continue
            path = ROUTES / route
            if not path.is_file():
                problems.append(f"{label}: missing route {route}")
                continue
            actual = set(SHOT.findall(path.read_text(encoding="utf-8")))
            if shot not in actual:
                problems.append(f"{label}: route {route} has no shot {shot!r}")
            covered_pairs.add((route, shot))
        elif status == "pending":
            reason = row.get("reason")
            evidence_file = row.get("substitute_file")
            pattern = row.get("substitute_pattern")
            if not reason:
                problems.append(f"{label}: pending row needs a reason")
            if not isinstance(evidence_file, str) or not isinstance(pattern, str):
                problems.append(f"{label}: pending row needs substitute evidence")
                continue
            path = ROOT / evidence_file
            if not path.is_file() or pattern not in path.read_text(encoding="utf-8"):
                problems.append(
                    f"{label}: substitute evidence {evidence_file}:{pattern!r} is absent"
                )
        else:
            problems.append(f"{label}: status must be covered or pending")

    actual_pairs: set[tuple[str, str]] = set()
    for path in sorted(ROUTES.glob("*.txt")):
        for shot in SHOT.findall(path.read_text(encoding="utf-8")):
            actual_pairs.add((path.name, shot))
    if covered_pairs != actual_pairs:
        problems.append(
            "covered frame inventory differs from route shots: "
            f"untracked={sorted(actual_pairs - covered_pairs)}, "
            f"stale={sorted(covered_pairs - actual_pairs)}"
        )

    regression_ids = [row.get("id") for row in regressions]
    if len(set(regression_ids)) != len(regression_ids):
        problems.append("regression obligation ids are not unique")
    for row in regressions:
        label = f"regression {row.get('id')!r}"
        filename = row.get("file")
        pattern = row.get("pattern")
        if not isinstance(filename, str) or not isinstance(pattern, str):
            problems.append(f"{label}: needs file and pattern")
            continue
        path = ROOT / filename
        if not path.is_file() or pattern not in path.read_text(encoding="utf-8"):
            problems.append(f"{label}: evidence {filename}:{pattern!r} is absent")

    ratchets = {
        "frame_checkpoint_count": len(checkpoints),
        "frame_covered_count": covered,
        "regression_obligation_count": len(regressions),
    }
    for key, actual in ratchets.items():
        if data.get(key) != actual:
            problems.append(f"{key} says {data.get(key)!r}, observed {actual}")
    return problems


def load() -> dict:
    return tomllib.loads(MANIFEST.read_text(encoding="utf-8"))


def check(require_all: bool = False) -> int:
    data = load()
    problems = validate(data)
    pending = [row["id"] for row in data["frame_checkpoint"] if row["status"] == "pending"]
    if require_all and pending:
        problems.append(f"pending exact-frame checkpoints: {pending}")
    if problems:
        print("oracle-coverage FAIL:", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    covered = data["frame_covered_count"]
    total = data["frame_checkpoint_count"]
    print(
        f"oracle-coverage OK: exact differential frames {covered}/{total} "
        f"({100.0 * covered / total:.1f}%); executable high-risk regressions "
        f"{data['regression_obligation_count']}/{data['regression_obligation_count']} "
        "(100.0%)."
    )
    if pending:
        print("pending exact-frame checkpoints: " + ", ".join(pending))
    return 0


def self_test() -> int:
    data = load()
    if validate(data):
        print("oracle-coverage self-test FAIL: committed manifest is red", file=sys.stderr)
        return 1
    failures: list[str] = []
    broken_route = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
    first = next(row for row in broken_route["frame_checkpoint"] if row["status"] == "covered")
    first["label"] = "injected-nonexistent-shot"
    if not validate(broken_route):
        failures.append("a missing covered route shot was not caught")
    broken_substitute = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
    first_pending = next(
        row for row in broken_substitute["frame_checkpoint"] if row["status"] == "pending"
    )
    first_pending["substitute_pattern"] = "injected_nonexistent_regression"
    if not validate(broken_substitute):
        failures.append("missing pending-checkpoint substitute evidence was not caught")
    if failures:
        print("oracle-coverage self-test FAIL:", file=sys.stderr)
        for failure in failures:
            print(f"  - {failure}", file=sys.stderr)
        return 1
    print(
        "oracle-coverage self-test OK: missing exact shots and missing substitute "
        "regressions both go red."
    )
    return 0


def main(argv: list[str]) -> int:
    if not argv or argv == ["--check"]:
        return check()
    if argv == ["--require-all"]:
        return check(require_all=True)
    if argv == ["--self-test"]:
        return self_test()
    print(__doc__)
    return 2


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
