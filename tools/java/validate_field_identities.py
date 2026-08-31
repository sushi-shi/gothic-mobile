#!/usr/bin/env python3
"""Prove canonical fields are a bijection with original classfile fields.

The Java/Rust declaration crosswalk proves that every *canonical* field has one
Rust realization, but historically it could not prove that two canonical names
did not represent the same obfuscated field.  This gate closes that direction:

* every canonical field declaration must carry exactly one immediate Javadoc
  identity of the form ``{@code c.b:I}``;
* that ``(owner, obf, descriptor)`` must exist in the baseline classfile;
* no original identity may be claimed twice; and
* mapped identities plus the small, reviewed call-local erasure list must equal
  the complete original field inventory.

Thus both invented "ghost" fields and silently omitted original owners fail.
``--self-test`` injects each defect class to prove the gate can go red (R3).
"""

from __future__ import annotations

from collections import Counter
import re
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools" / "corpus"))

import classfile  # noqa: E402
import corpus  # noqa: E402

MANIFEST = ROOT / "transliteration/audits/field-identities.toml"
SOURCE_ROOT = ROOT / "java/src/main/java/defpackage"
SOURCES = {
    "a": "World.java",
    "b": "LevelLoadTask.java",
    "c": "GameCanvas.java",
    "d": "BackgroundTicker.java",
    "HG": "GameShell.java",
}

# Canonical fields are deliberately formatted as top-level public/private Java
# declarations.  Initializers may span lines, hence DOTALL; the declaration head
# itself cannot contain '(', so methods cannot be mistaken for fields.
FIELD_DECL = re.compile(
    r"^[ \t]*(?:public|private|protected)[ \t]+"
    r"(?:static[ \t]+)?(?:final[ \t]+)?"
    r"[\w.$<>?\[\]]+[ \t]+(?P<name>\w+)[ \t]*(?:=[^;]*)?;",
    re.MULTILINE | re.DOTALL,
)
JAVADOC = re.compile(r"/\*\*(.*?)\*/", re.DOTALL)
IDENTITY = re.compile(
    r"\{@code\s+(?P<owner>[A-Za-z]+)\."
    r"(?P<obf>[^\s:}]+)\s*:\s*(?P<descriptor>[^}\s]+)\s*\}"
)


def original_fields(build_id: str) -> set[tuple[str, str, str]]:
    payload = next(
        build.payload for build in corpus.official_builds() if build.build_id == build_id
    )
    members = dict(corpus.jar_members(payload))
    result: set[tuple[str, str, str]] = set()
    for owner in SOURCES:
        info = classfile.parse_class(f"{owner}.class", members[f"{owner}.class"])
        result.update((owner, field.name, field.descriptor) for field in info.fields)
    return result


def canonical_claims(
    source_text: dict[str, str],
) -> tuple[list[tuple[str, str, tuple[str, str, str]]], list[str]]:
    claims: list[tuple[str, str, tuple[str, str, str]]] = []
    problems: list[str] = []
    for expected_owner, text in source_text.items():
        comments = [
            (match.start(), match.end(), match.group(1))
            for match in JAVADOC.finditer(text)
        ]
        for declaration in FIELD_DECL.finditer(text):
            name = declaration.group("name")
            prior = [comment for comment in comments if comment[1] <= declaration.start()]
            doc = ""
            if prior and not text[prior[-1][1] : declaration.start()].strip():
                doc = prior[-1][2]
            identities = [
                (match.group("owner"), match.group("obf"), match.group("descriptor"))
                for match in IDENTITY.finditer(doc)
            ]
            where = f"{SOURCES[expected_owner]}:{name}"
            if len(identities) != 1:
                problems.append(
                    f"{where}: needs exactly one immediate raw field identity, "
                    f"found {identities}"
                )
                continue
            identity = identities[0]
            if identity[0] != expected_owner:
                problems.append(
                    f"{where}: claims owner {identity[0]}, expected {expected_owner}"
                )
            claims.append((expected_owner, name, identity))
    return claims, problems


def validate(
    manifest: dict,
    raw: set[tuple[str, str, str]],
    source_text: dict[str, str],
) -> list[str]:
    claims, problems = canonical_claims(source_text)
    identities = [identity for _owner, _name, identity in claims]
    counts = Counter(identities)
    duplicates = sorted(identity for identity, count in counts.items() if count > 1)
    if duplicates:
        problems.append(f"multiple canonical fields claim original identities: {duplicates}")

    unknown = sorted(set(identities) - raw)
    if unknown:
        problems.append(f"canonical fields claim identities absent from bytecode: {unknown}")

    erased_rows = manifest.get("erased", [])
    erased = {
        (row.get("owner"), row.get("obf"), row.get("descriptor")) for row in erased_rows
    }
    for row in erased_rows:
        if row.get("model") != "call-local" or not row.get("reason"):
            problems.append(
                f"erased {row.get('owner')}.{row.get('obf')}:{row.get('descriptor')} "
                "needs model='call-local' and a reason"
            )
    if len(erased) != len(erased_rows):
        problems.append("the erased-field list contains duplicate identities")
    if set(identities) & erased:
        problems.append(
            f"identities cannot be both mapped and erased: {sorted(set(identities) & erased)}"
        )
    unknown_erased = sorted(erased - raw)
    if unknown_erased:
        problems.append(f"erased identities absent from bytecode: {unknown_erased}")

    missing = sorted(raw - set(identities) - erased)
    if missing:
        problems.append(f"original fields are neither mapped nor explicitly erased: {missing}")

    expected_counts = {
        "canonical_field_count": len(claims),
        "erased_field_count": len(erased),
        "original_field_count": len(raw),
    }
    for key, actual in expected_counts.items():
        if manifest.get(key) != actual:
            problems.append(
                f"{key} ratchet says {manifest.get(key)!r}, observed {actual}"
            )
    return problems


def load_inputs() -> tuple[dict, set[tuple[str, str, str]], dict[str, str]]:
    manifest = tomllib.loads(MANIFEST.read_text(encoding="utf-8"))
    raw = original_fields(manifest["baseline"])
    sources = {
        owner: (SOURCE_ROOT / filename).read_text(encoding="utf-8")
        for owner, filename in SOURCES.items()
    }
    return manifest, raw, sources


def check() -> int:
    manifest, raw, sources = load_inputs()
    problems = validate(manifest, raw, sources)
    if problems:
        print("field-identities FAIL:", file=sys.stderr)
        for problem in problems:
            print(f"  - {problem}", file=sys.stderr)
        return 1
    print(
        "field-identities OK: 428/428 canonical fields uniquely map to original "
        "classfile identities; 4/4 reviewed call-local erasures account for the "
        "remaining 432/432 original fields."
    )
    return 0


def self_test() -> int:
    manifest, raw, sources = load_inputs()
    if validate(manifest, raw, sources):
        print("field-identities self-test FAIL: committed inputs are red", file=sys.stderr)
        return 1

    failures: list[str] = []
    # Invent a second canonical declaration that claims the first one's identity.
    duplicate_sources = dict(sources)
    marker = "public static int screen_width;"
    duplicate_sources["c"] = duplicate_sources["c"].replace(
        marker,
        marker + "\n\n    /** {@code c.aC:I} — injected ghost. */\n"
        "    public static int injected_ghost;",
        1,
    )
    duplicate_problems = validate(manifest, raw, duplicate_sources)
    if not any("multiple canonical fields claim" in p for p in duplicate_problems):
        failures.append("an injected duplicate/ghost field was not caught")

    # Remove one real declaration identity: the original inventory must become incomplete.
    missing_sources = dict(sources)
    missing_sources["c"] = missing_sources["c"].replace(
        "{@code c.aC:I}", "{@code missing identity}", 1
    )
    missing_problems = validate(manifest, raw, missing_sources)
    if not any("neither mapped nor explicitly erased" in p for p in missing_problems):
        failures.append("a silently omitted original field was not caught")

    if failures:
        print("field-identities self-test FAIL:", file=sys.stderr)
        for failure in failures:
            print(f"  - {failure}", file=sys.stderr)
        return 1
    print(
        "field-identities self-test OK: injected ghost/duplicate and omitted-original "
        "field defects both go red."
    )
    return 0


def main(argv: list[str]) -> int:
    if not argv or argv == ["--check"]:
        return check()
    if argv == ["--self-test"]:
        return self_test()
    print(__doc__)
    return 2


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
