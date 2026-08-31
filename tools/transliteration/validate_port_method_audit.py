#!/usr/bin/env python3
"""Compare reviewed Java-to-Rust bodies and declarations through both real ASTs.

Cross-language transformations such as a Java static becoming a Rust struct
field, or a direct Java call becoming an event plus a host adapter, cannot be
judged from syntax alone. For a fully crosswalked body a human pairs every
executable javac and syn node under a shared semantic operation, with an
explicit reason for every one-sided adaptation. This gate validates that the
crosswalk is exhaustive and makes it durable by hashing:

* the original baseline bytecode body (the authority — straight from the
  verified `_originals` payload through `tools/corpus/classfile.py`);
* javac's complete source AST for the canonical named-Java body (the reviewed
  behavioral specification in `java/src/main/java/defpackage/`); and
* syn's complete AST for every Rust function participating in the translation.

Consequently a changed global path, constant, operator, cast, argument, branch,
loop, call, allocation, exception boundary, return, or side effect invalidates
the review. Fields, globals, module/associated constants, their exact literals,
and initializer operations use the same exhaustive crosswalk; nested Rust
modules and enum discriminants are visible to the syn emitter. Hash-locked
manual reviews and exhaustive semantic crosswalks have separate counts so the
former cannot be reported as the latter. The bytecode inventory is the body
denominator, including constructors and class initializers, while every javac
field declaration in the canonical tree is the declaration denominator.

The canonical tree is recovered incrementally, so the honest denominator today
is: every bytecode body of the baseline's five game classes (a, b, c, d, HG)
versus the reviewed subset. `--list-pending` names what remains.

`--self-test` proves the gate can fail (rulebook R3): it perturbs each
hash-lock and ratchet in turn and requires the exact red that protects it, and
it injects a one-operator drift into a reviewed Rust file and the canonical
Java to prove a single changed AST node breaks the locked digest.
"""

from __future__ import annotations

import argparse
import base64
import contextlib
import copy
import io
from collections import Counter
from dataclasses import dataclass
import hashlib
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
CORPUS_TOOLS = ROOT / "tools" / "corpus"
sys.path.insert(0, str(CORPUS_TOOLS))

import classfile  # noqa: E402  (tools/corpus/classfile.py)
import corpus  # noqa: E402  (tools/corpus/corpus.py)

CANONICAL = ROOT / "java/src/main/java/defpackage"
MANIFEST = ROOT / "transliteration" / "audits" / "method-audit.toml"
JAVA_DUMPER = ROOT / "tools/transliteration/JavaAstAuditDump.java"
XLAT_SOURCES = ROOT / "transliteration" / "crates" / "gothic-game-xlat" / "src"
XLAT_PREFIX = "transliteration/crates/gothic-game-xlat/src/"

# The baseline's transliteration surface (mirrors validate_numeric_shape.py).
GAME_CLASSES = ["a", "b", "c", "d", "HG"]

RUST_ONLY_CATEGORIES = frozenset(
    {
        "host-adapter",
        "host-observation",
        "oracle-fixture",
        "oracle-infrastructure",
        "representation-adapter",
    }
)

JAVA_ONLY_FIELD_CATEGORIES = frozenset(
    {
        "call-local-scratch",
        "dead-storage",
        "derived-view",
        "host-erasure",
        "representation-collapse",
    }
)

RUST_VALUE_DECLARATION_PREFIXES = ("const:", "field:", "variant:")

# ===========================================================================
# Per-node crosswalk teeth (schema-2 reconciliation)
# ---------------------------------------------------------------------------
# The coarse whole-body `operation` false-passed real bugs: paint_radio_row's
# `sm(..)` flat index vs the bytecode's idiv ratio (G-39), build_dialogue_menu's
# `[13]` vs the faithful `[10]` column (G-41). A body opts in to the strict
# per-node contract with `crosswalk = "per-node"`; for such a body every
# `operation` must be a semantically ATOMIC step (bounded node span) whose Java
# arithmetic is realized on the Rust side and whose numeric constants match.
# These teeth are ADVISORY for every other crosswalked body (feeding the
# burn-down classification) and FATAL for a body marked per-node.
# ===========================================================================

DEFAULT_BLANKET_MAX_SPAN = 48
PER_NODE_MARKER = "per-node"

# Rust integer-literal type suffix (13i32, 255u8, …), stripped before parsing.
_RUST_INT_SUFFIX = re.compile(
    r"(?:i8|i16|i32|i64|i128|isize|u8|u16|u32|u64|u128|usize)$"
)
# Common Rust char escapes, mapped to their code point for value comparison.
_RUST_CHAR_ESCAPES = {
    "\\n": 10,
    "\\t": 9,
    "\\r": 13,
    "\\0": 0,
    "\\\\": 92,
    "\\'": 39,
    '\\"': 34,
}

# A javac arithmetic Kind whose Rust realization a paired op must exhibit, and
# the sanctioned Rust spellings that realize it: a bare operator token OR one of
# the audited j2me-jvm helper families (transliteration/crates/j2me-jvm/src).
# Gothic's live surface is java_div/java_rem (idiv/irem), the i32_/i64_ const
# family, the wrapping_* std helpers, and the i/l-shift helpers.
_DIV = (r"BINARY\t/", ("java_div", "java_ldiv", "i32_div", "i64_div", "wrapping_div"))
_REM = (r"BINARY\t%", ("java_rem", "java_lrem", "i32_rem", "i64_rem", "wrapping_rem"))
_SHL = (r"BINARY\t<<", ("i32_shl", "i64_shl", "ishl", "lshl", "wrapping_shl"))
_SHR = (r"BINARY\t>>", ("i32_shr", "i64_shr", "ishr", "lshr", "wrapping_shr"))
_USHR = (r"BINARY\t>>", ("i32_ushr", "i64_ushr", "iushr", "lushr"))
MUST_REALIZE = {
    # Plain binary operators and their compound-assignment forms (`a /= b`,
    # `a <<= b`) both realize the same op; javac gives them distinct Kinds.
    "DIVIDE": _DIV,
    "DIVIDE_ASSIGNMENT": _DIV,
    "REMAINDER": _REM,
    "REMAINDER_ASSIGNMENT": _REM,
    "LEFT_SHIFT": _SHL,
    "LEFT_SHIFT_ASSIGNMENT": _SHL,
    "RIGHT_SHIFT": _SHR,
    "RIGHT_SHIFT_ASSIGNMENT": _SHR,
    "UNSIGNED_RIGHT_SHIFT": _USHR,
    "UNSIGNED_RIGHT_SHIFT_ASSIGNMENT": _USHR,
}


def _java_literal_value(text: str) -> int | None:
    """The integer value of a javac numeric/char literal node, else None."""

    kind, _, detail = text.partition("\t")
    if kind in ("INT_LITERAL", "LONG_LITERAL"):
        try:
            return int(detail, 10)
        except ValueError:
            return None
    if kind == "CHAR_LITERAL":
        if len(detail) == 1:
            return ord(detail)
        return _RUST_CHAR_ESCAPES.get(detail)
    return None


def _rust_literal_value(text: str) -> int | None:
    """The integer value of a syn LITERAL node, normalizing base/suffix, else None.

    Hex/octal/binary/decimal and type-suffixed forms all collapse to their
    value, so a Rust ``0xff`` and a Java ``255`` compare equal without a note;
    strings, booleans, and floats are not compared here.
    """

    kind, _, detail = text.partition("\t")
    if kind != "LITERAL":
        return None
    token = detail.strip()
    if not token or token.startswith('"') or token in ("true", "false"):
        return None
    if token.startswith("b'") and token.endswith("'"):
        token = token[1:]
    if token.startswith("'") and token.endswith("'") and len(token) >= 3:
        inner = token[1:-1]
        if len(inner) == 1:
            return ord(inner)
        return _RUST_CHAR_ESCAPES.get(inner)
    token = _RUST_INT_SUFFIX.sub("", token.replace("_", ""))
    try:
        return int(token, 0)  # base 0: auto-detect 0x / 0o / 0b / decimal
    except ValueError:
        return None


def _norm32(value: int) -> int:
    """Collapse the signed/unsigned 32-bit image of one integer literal.

    A Java ``int`` literal is signed (``0xFF000000`` is ``-16777216``); the port
    writes the same ARGB word as an unsigned Rust literal (``4278190080``).
    Both name the identical 32-bit machine word the bytecode's ``ldc`` pushes,
    so the literal/index tooth must treat them as equal. This is a lossless
    bijection over the 32-bit range and cannot merge two genuinely different
    constants (13 and 10 stay distinct; 0xFF00FF00 and 0xFFFF0000 stay
    distinct) — it only unifies the two spellings of one word. Values outside
    the int32/uint32 range (large longs) are left untouched.
    """

    if -(2**31) <= value < 2**32:
        return value & 0xFFFFFFFF
    return value


def _java_literal_map(nodes: list[str]) -> dict[int, int]:
    """index -> integer value for each javac numeric/char literal node.

    A ``UNARY_MINUS`` immediately preceding the literal in pre-order folds its
    sign (``- 1`` written as a unary minus), matching how the Rust side spells
    every negative literal. ``a - 1`` is a BINARY minus (a separate kind), so
    its ``1`` is never folded, and ``+5`` vs ``-5`` stay distinct.
    """

    result: dict[int, int] = {}
    for index, text in enumerate(nodes):
        value = _java_literal_value(text)
        if value is None:
            continue
        if index > 0 and nodes[index - 1].split("\t", 1)[0] == "UNARY_MINUS":
            value = -value
        result[index] = value
    return result


def _rust_literal_map(nodes: list[str]) -> dict[int, int]:
    """index -> integer value for each syn LITERAL node (Rust folds no sign into
    a literal token, so a leading ``UNARY -`` supplies it)."""

    result: dict[int, int] = {}
    for index, text in enumerate(nodes):
        value = _rust_literal_value(text)
        if value is None:
            continue
        if index > 0 and nodes[index - 1] == "UNARY\t-":
            value = -value
        result[index] = value
    return result


def _realizes(kind: str, rust_texts: list[str]) -> bool:
    operator_pattern, helpers = MUST_REALIZE[kind]
    for text in rust_texts:
        if re.search(operator_pattern, text):
            return True
        if any(helper in text for helper in helpers):
            return True
    return False


def expand_op_refs(op: dict) -> tuple[list[int], list[tuple[int, int]]]:
    """Every Java index and (target, node) Rust ref one operation names.

    Mirrors the range expansion in validate_semantic_crosswalk but returns the
    explicit lists so the per-node teeth can read each covered node's text.
    Invalid entries are dropped here; their validity is reported separately by
    the coverage pass.
    """

    java: list[int] = [n for n in op.get("java_nodes", []) if isinstance(n, int)]
    for value in op.get("java_node_ranges", []):
        if (
            isinstance(value, list)
            and len(value) == 2
            and all(isinstance(p, int) for p in value)
            and value[0] <= value[1]
        ):
            java.extend(range(value[0], value[1] + 1))
    rust: list[tuple[int, int]] = []
    for node in op.get("rust_nodes", []):
        try:
            target, index = (int(part) for part in str(node).split(":", 1))
            rust.append((target, index))
        except (ValueError, TypeError):
            continue
    for value in op.get("rust_node_ranges", []):
        if (
            isinstance(value, dict)
            and isinstance(value.get("target"), int)
            and isinstance(value.get("start"), int)
            and isinstance(value.get("end"), int)
            and value["start"] <= value["end"]
        ):
            rust.extend(
                (value["target"], index)
                for index in range(value["start"], value["end"] + 1)
            )
    return java, rust


def per_node_findings(
    body: dict,
    label: str,
    java_evidence: AstEvidence,
    rust_evidence: list[AstEvidence],
    blanket_max_span: int,
) -> list[str]:
    """The three schema-2 teeth beyond exhaustive coverage, evaluated per op.

    * coarse-blanket rejection — an op may not span more than
      ``blanket_max_span`` nodes on either side (a whole-body blanket is the
      false-pass the migration retires); ``blanket_ok`` + ``blanket_reason``
      justify a rare genuinely-large atomic step;
    * operator-realization parity — a Java DIVIDE/REMAINDER/shift inside an op
      must be realized on the paired Rust nodes (``shape_note`` is the escape
      hatch for a representation the tool cannot derive);
    * literal / index parity — the numeric constants each side carries inside an
      op must match by value (``literal_note`` / ``shape_note`` document a
      sanctioned transform).

    Coverage (every node owned exactly once) is checked by
    validate_semantic_crosswalk; this is purely the per-op quality contract.
    """

    findings: list[str] = []
    java_texts = list(java_evidence.nodes)
    rust_texts = [list(evidence.nodes) for evidence in rust_evidence]
    java_litmap = _java_literal_map(java_texts)
    rust_litmaps = [_rust_literal_map(texts) for texts in rust_texts]
    for index, op in enumerate(body.get("operation", [])):
        context = f"operation {index} ({op.get('semantic', 'unnamed')})"
        java_refs, rust_refs = expand_op_refs(op)
        # --- coarse-blanket rejection ---
        if len(java_refs) > blanket_max_span or len(rust_refs) > blanket_max_span:
            if op.get("blanket_ok") and op.get("blanket_reason"):
                pass
            else:
                findings.append(
                    f"{label}: {context} is a coarse blanket — spans "
                    f"{len(java_refs)} Java / {len(rust_refs)} Rust nodes "
                    f"(> {blanket_max_span}); decompose into atomic steps"
                )
        op_java_texts = [java_texts[n] for n in java_refs if 0 <= n < len(java_texts)]
        op_rust_texts = [
            rust_texts[t][n]
            for (t, n) in rust_refs
            if 0 <= t < len(rust_texts) and 0 <= n < len(rust_texts[t])
        ]
        # --- operator-realization parity ---
        if not op.get("shape_note"):
            op_java_kinds = [text.split("\t", 1)[0] for text in op_java_texts]
            for kind in MUST_REALIZE:
                if op_java_kinds.count(kind) and not _realizes(kind, op_rust_texts):
                    findings.append(
                        f"{label}: {context} pairs a Java {kind} with no Rust "
                        f"realization (expected {MUST_REALIZE[kind][0]!r} or one of "
                        f"{MUST_REALIZE[kind][1]}); Rust nodes are {op_rust_texts!r}"
                    )
        # --- literal / index parity ---
        if not (op.get("shape_note") or op.get("literal_note")):
            java_literals = Counter(
                _norm32(java_litmap[i]) for i in java_refs if i in java_litmap
            )
            rust_literals = Counter(
                _norm32(rust_litmaps[t][n])
                for (t, n) in rust_refs
                if 0 <= t < len(rust_litmaps) and n in rust_litmaps[t]
            )
            java_only = sorted((java_literals - rust_literals).elements())
            rust_only = sorted((rust_literals - java_literals).elements())
            if java_only or rust_only:
                crisp = ""
                if len(java_only) == 1 and len(rust_only) == 1:
                    crisp = f" (literal {rust_only[0]} != {java_only[0]})"
                findings.append(
                    f"{label}: {context} pairs mismatched literal constants{crisp} — "
                    f"Rust-only {rust_only}, Java-only {java_only}; wrong "
                    "index/constant, or document a sanctioned transform in literal_note"
                )
    return findings


def _adapt_node_count(adaptation: dict) -> int:
    java = len(adaptation.get("java_nodes", []))
    for value in adaptation.get("java_node_ranges", []):
        if isinstance(value, list) and len(value) == 2:
            java += max(0, value[1] - value[0] + 1)
    rust = len(adaptation.get("rust_nodes", []))
    for value in adaptation.get("rust_node_ranges", []):
        if isinstance(value, dict) and "start" in value and "end" in value:
            rust += max(0, value["end"] - value["start"] + 1)
    return java + rust


def _atomic_node_tally(
    body: dict,
    selected_semantic_nodes: set[tuple[int, int]],
    blanket_max_span: int,
) -> tuple[int, int]:
    """(atomic-decided nodes, total nodes) for the burn-down.

    A node is "atomic-decided" when its owner is an operation within the
    blanket cap (or an explicitly justified large step) or a one-sided
    adaptation — i.e. a genuine per-node decision rather than a whole-body
    blanket. Nodes still buried under an over-cap blanket are the burn-down's
    remaining work.
    """

    # A body can deliberately claim only a semantic slice of a shared Rust
    # target (for example Java write_node_parent is folded into the tail of
    # Rust write_node).  rust_node_counts hash-locks the complete target AST,
    # but the burn-down denominator must count only the selected semantic
    # nodes; otherwise all unselected nodes are reported as undecided here
    # even though their owning Java body crosswalks them separately.
    total = (body.get("java_node_count") or 0) + len(selected_semantic_nodes)
    atomic = 0
    for op in body.get("operation", []):
        java_refs, rust_refs = expand_op_refs(op)
        oversize = len(java_refs) > blanket_max_span or len(rust_refs) > blanket_max_span
        if oversize and not (op.get("blanket_ok") and op.get("blanket_reason")):
            continue
        atomic += len(java_refs) + len(rust_refs)
    for adaptation in body.get("adaptation", []):
        atomic += _adapt_node_count(adaptation)
    return min(atomic, total), total


@dataclass(frozen=True)
class AstEvidence:
    ast: str
    nodes: tuple[str, ...]


def digest(text: str) -> str:
    return hashlib.sha256(text.encode()).hexdigest()


def camel_to_snake(name: str) -> str:
    """The reviewed Java-field to Rust-field spelling rule."""

    first = re.sub(r"(.)([A-Z][a-z]+)", r"\1_\2", name)
    return re.sub(r"([a-z0-9])([A-Z])", r"\1_\2", first).lower()


def ast_inventory_digest(items: dict[tuple[str, str], AstEvidence]) -> str:
    """Hash both membership and every complete declaration AST."""

    return digest(
        "\n".join(
            f"{owner}\t{item}\t{digest(evidence.ast)}"
            for (owner, item), evidence in sorted(items.items())
        )
    )


def declaration_group_pairs(
    group: dict,
    java: dict[tuple[str, str], AstEvidence],
    rust: dict[tuple[str, str], AstEvidence],
) -> tuple[
    list[tuple[tuple[str, str], tuple[str, str]]],
    set[tuple[str, str]],
    list[str],
]:
    """Expand one inventory-locked class-static/Rust-owner review.

    This is deliberately narrower than a name-only bulk exemption.  Both
    complete inventories are hashed, every Java field must resolve to exactly
    one Rust struct field or module constant, and every observed Java/Rust type
    pair must be explicitly listed in the reviewed manifest.  Fields with
    source-level initializers can be excluded from the group and crosswalked
    individually to their Rust initializer operations.
    """

    label = f"declaration group {group.get('id')!r}"
    errors: list[str] = []
    java_class = group.get("java_class")
    rust_file = group.get("rust_file")
    rust_owner = group.get("rust_owner", "")
    if not all(isinstance(value, str) and value for value in (java_class, rust_file)):
        return [], set(), [f"{label}: java_class and rust_file are required"]
    if not isinstance(rust_owner, str):
        return [], set(), [f"{label}: rust_owner must be a string"]
    rust_kind = group.get("rust_kind", "field")
    if rust_kind == "field":
        if not rust_owner:
            errors.append(f"{label}: field groups require rust_owner")
        rust_prefix = f"field:{rust_owner}::"
    elif rust_kind == "const":
        rust_prefix = f"const:{rust_owner}::" if rust_owner else "const:"
    else:
        errors.append(f"{label}: rust_kind must be 'field' or 'const'")
        rust_prefix = ""
    naming = group.get("naming")
    if naming not in ("camel-to-snake", "exact"):
        errors.append(f"{label}: naming must be 'camel-to-snake' or 'exact'")
    if not group.get("reason"):
        errors.append(f"{label}: manual structural review requires a reason")

    java_items = {
        key: evidence
        for key, evidence in java.items()
        if key[0] == java_class and key[1].startswith("<field:")
    }
    rust_items = {
        key: evidence
        for key, evidence in rust.items()
        if key[0] == rust_file
        and key[1].startswith(rust_prefix)
        and not (
            rust_kind == "const"
            and not rust_owner
            and "::" in key[1][len(rust_prefix) :]
        )
    }
    if len(java_items) != group.get("java_count"):
        errors.append(
            f"{label}: Java count ratchet says {group.get('java_count')}, "
            f"inventory has {len(java_items)}"
        )
    if len(rust_items) != group.get("rust_count"):
        errors.append(
            f"{label}: Rust count ratchet says {group.get('rust_count')}, "
            f"inventory has {len(rust_items)}"
        )
    if ast_inventory_digest(java_items) != group.get("java_inventory_sha256"):
        errors.append(f"{label}: Java declaration inventory changed")
    if ast_inventory_digest(rust_items) != group.get("rust_inventory_sha256"):
        errors.append(f"{label}: Rust declaration inventory changed")

    type_map: dict[str, str] = {}
    for mapping in group.get("type_map", []):
        java_type = mapping.get("java")
        rust_type = mapping.get("rust")
        if not isinstance(java_type, str) or not isinstance(rust_type, str):
            errors.append(f"{label}: every type_map row needs Java and Rust strings")
        elif java_type in type_map:
            errors.append(f"{label}: duplicate Java type mapping {java_type!r}")
        else:
            type_map[java_type] = rust_type.replace(" ", "")

    renames = group.get("rename", {})
    if not isinstance(renames, dict):
        errors.append(f"{label}: rename must be a table")
        renames = {}
    used_renames: set[str] = set()
    type_overrides = group.get("type_override", {})
    if not isinstance(type_overrides, dict):
        errors.append(f"{label}: type_override must be a table")
        type_overrides = {}
    type_overrides = {
        name: value.replace(" ", "")
        for name, value in type_overrides.items()
        if isinstance(name, str) and isinstance(value, str)
    }
    used_type_overrides: set[str] = set()
    expected_unpaired_java = set(group.get("java_unpaired", []))
    used_unpaired_java: set[str] = set()
    used_types: set[str] = set()
    pairs: list[tuple[tuple[str, str], tuple[str, str]]] = []
    mapped_rust: set[tuple[str, str]] = set()
    for java_key, java_evidence in sorted(java_items.items()):
        java_name = java_key[1][len("<field:") : -1]
        if java_name in expected_unpaired_java:
            used_unpaired_java.add(java_name)
            continue
        default_rust_name = (
            camel_to_snake(java_name) if naming == "camel-to-snake" else java_name
        )
        rust_name = renames.get(java_name, default_rust_name)
        if java_name in renames:
            used_renames.add(java_name)
        rust_key = (rust_file, f"{rust_prefix}{rust_name}")
        rust_evidence = rust_items.get(rust_key)
        if rust_evidence is None:
            errors.append(
                f"{label}: {java_class}.{java_name} has no Rust declaration {rust_name}"
            )
            continue
        if rust_key in mapped_rust:
            errors.append(f"{label}: multiple Java fields map to {rust_key[1]}")
            continue
        mapped_rust.add(rust_key)
        pairs.append((java_key, rust_key))

        java_parts = java_evidence.nodes[0].split("\t") if java_evidence.nodes else []
        if rust_kind == "field":
            rust_parts = (
                rust_evidence.nodes[1].split("\t", 1)
                if len(rust_evidence.nodes) > 1
                else []
            )
            rust_type = rust_parts[1].replace(" ", "") if len(rust_parts) >= 2 else None
        else:
            match = re.match(r"(?:pub )?const [^:]+ : (.+?) = ", rust_evidence.ast)
            rust_type = match.group(1).replace(" ", "") if match else None
        if len(java_parts) < 3 or rust_type is None:
            errors.append(f"{label}: cannot read declaration types for {java_name}")
            continue
        java_type = java_parts[2]
        used_types.add(java_type)
        expected_rust_type = type_overrides.get(java_name, type_map.get(java_type))
        if java_name in type_overrides:
            used_type_overrides.add(java_name)
        if expected_rust_type is None:
            errors.append(f"{label}: unreviewed Java type {java_type!r} on {java_name}")
        elif rust_type != expected_rust_type:
            errors.append(
                f"{label}: {java_name} type {java_type} must map to "
                f"{expected_rust_type}, found {rust_type}"
            )

    unused_renames = set(renames) - used_renames
    if unused_renames:
        errors.append(
            f"{label}: unused rename entries: {', '.join(sorted(unused_renames))}"
        )
    unused_types = set(type_map) - used_types
    if unused_types:
        errors.append(f"{label}: unused type mappings: {', '.join(sorted(unused_types))}")
    unused_type_overrides = set(type_overrides) - used_type_overrides
    if unused_type_overrides:
        errors.append(
            f"{label}: unused type overrides: "
            f"{', '.join(sorted(unused_type_overrides))}"
        )
    unused_unpaired_java = expected_unpaired_java - used_unpaired_java
    if unused_unpaired_java:
        errors.append(
            f"{label}: unknown/unneeded java_unpaired entries: "
            f"{', '.join(sorted(unused_unpaired_java))}"
        )

    expected_rust_only = {
        (rust_file, f"{rust_prefix}{name}") for name in group.get("rust_only", [])
    }
    actual_rust_only = set(rust_items) - mapped_rust
    if actual_rust_only != expected_rust_only:
        errors.append(
            f"{label}: Rust-only declarations changed; expected "
            f"{sorted(key[1] for key in expected_rust_only)}, found "
            f"{sorted(key[1] for key in actual_rust_only)}"
        )

    excluded = {(java_class, f"<field:{name}>") for name in group.get("exclude", [])}
    unknown_excluded = excluded - set(java_items)
    if unknown_excluded:
        errors.append(
            f"{label}: unknown excluded Java fields: "
            f"{', '.join(sorted(key[1] for key in unknown_excluded))}"
        )
    return pairs, excluded, errors


_JAVA_AST_CACHE: dict[Path, dict[tuple[str, str], AstEvidence]] = {}


def java_asts(source_dir: Path = CANONICAL) -> dict[tuple[str, str], AstEvidence]:
    cached = _JAVA_AST_CACHE.get(source_dir)
    if cached is not None:
        return cached
    sources = sorted(source_dir.glob("*.java"))
    # Run the JDK tools with cwd under git-ignored _temp/ so any argfile the
    # launcher drops (javac.<timestamp>.args) never lands in the repo root.
    scratch = ROOT / "_temp"
    scratch.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="gothic-java-ast-") as directory:
        subprocess.run(
            ["javac", "-d", directory, str(JAVA_DUMPER)],
            check=True,
            capture_output=True,
            text=True,
            cwd=scratch,
        )
        output = subprocess.run(
            ["java", "-cp", directory, "JavaAstAuditDump", *map(str, sources)],
            check=True,
            capture_output=True,
            text=True,
            cwd=scratch,
        ).stdout
    result: dict[tuple[str, str], AstEvidence] = {}
    for line in output.splitlines():
        _source, owner, item, encoded_ast, encoded_nodes = line.split("\t", 4)
        key = (owner, item)
        if key in result:
            raise ValueError(f"duplicate Java AST item {owner}.{item}")
        nodes = base64.b64decode(encoded_nodes).decode()
        result[key] = AstEvidence(
            base64.b64decode(encoded_ast).decode(),
            tuple(nodes.splitlines()) if nodes else (),
        )
    _JAVA_AST_CACHE[source_dir] = result
    return result


_RUST_AST_CACHE: dict[tuple, dict[tuple[str, str], AstEvidence]] = {}


def rust_asts(
    files: set[str], source_root: Path = ROOT, *, production_only: bool = False
) -> dict[tuple[str, str], AstEvidence]:
    if not files:
        return {}
    cache_key = (tuple(sorted(files)), str(source_root), production_only)
    cached = _RUST_AST_CACHE.get(cache_key)
    if cached is not None:
        return cached
    paths = [str(source_root / file) for file in sorted(files)]
    command = [
        "cargo",
        "run",
        "-q",
        "--manifest-path",
        str(ROOT / "Cargo.toml"),
        "-p",
        "j2me-ast-audit",
        "--",
    ]
    if production_only:
        command.append("--production-only")
    output = subprocess.run(
        [*command, *paths],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    absolute_to_relative = {str(source_root / file): file for file in files}
    result: dict[tuple[str, str], AstEvidence] = {}
    for line in output.splitlines():
        path, item, encoded_ast, encoded_nodes = line.split("\t", 3)
        file = absolute_to_relative.get(path)
        if file is None:
            raise ValueError(f"unexpected Rust AST path {path}")
        key = (file, item)
        if key in result:
            raise ValueError(f"duplicate Rust AST item {file}::{item}")
        nodes = bytes.fromhex(encoded_nodes).decode()
        result[key] = AstEvidence(
            bytes.fromhex(encoded_ast).decode(),
            tuple(nodes.splitlines()) if nodes else (),
        )
    _RUST_AST_CACHE[cache_key] = result
    return result


def xlat_files() -> set[str]:
    return {str(path.relative_to(ROOT)) for path in sorted(XLAT_SOURCES.glob("*.rs"))}


def list_unmapped_rust(data: dict) -> int:
    """Inventory production Rust functions from the candidate side.

    The Java bytecode denominator proves that every source body has a reviewed
    translation, but cannot notice a candidate-only helper or adapter.  Count
    semantic target nodes in the reverse direction so extracted helper bodies
    cannot hide behind a reviewed caller hash.  Reachability-only targets are
    deliberately not semantic coverage.
    """

    rust = rust_asts(xlat_files(), production_only=True)
    functions = {
        key: evidence
        for key, evidence in rust.items()
        if key[1].startswith(("fn:", "impl:"))
    }

    covered: dict[tuple[str, str], set[int]] = {}
    rust_only_covered: dict[tuple[str, str], set[int]] = {}
    reachability_only: set[tuple[str, str]] = set()
    for entry in [
        *data.get("body", []),
        *data.get("helper", []),
        *data.get("field", []),
    ]:
        for target in entry.get("rust", []):
            key = (target["file"], target["item"])
            evidence = functions.get(key)
            if evidence is None:
                continue
            if target.get("role", "semantic") == "reachability":
                reachability_only.add(key)
                continue
            nodes = target.get("semantic_nodes", range(len(evidence.nodes)))
            covered.setdefault(key, set()).update(nodes)

    for entry in data.get("rust_only", []):
        for target in entry.get("rust", []):
            key = (target["file"], target["item"])
            evidence = functions.get(key)
            if evidence is None:
                continue
            nodes = target.get("nodes", range(len(evidence.nodes)))
            rust_only_covered.setdefault(key, set()).update(nodes)

    unmapped: list[tuple[str, str, int, bool]] = []
    partial: list[tuple[str, str, int, int, int]] = []
    semantic_complete = 0
    mixed_complete = 0
    rust_only_complete = 0
    for key, evidence in sorted(functions.items()):
        semantic_nodes = covered.get(key, set())
        rust_only_nodes = rust_only_covered.get(key, set())
        accounted_nodes = semantic_nodes | rust_only_nodes
        if len(semantic_nodes) == len(evidence.nodes) and key in covered:
            semantic_complete += 1
        elif len(accounted_nodes) == len(evidence.nodes) and semantic_nodes:
            mixed_complete += 1
        elif len(rust_only_nodes) == len(evidence.nodes) and key in rust_only_covered:
            rust_only_complete += 1
        elif accounted_nodes:
            partial.append(
                (
                    *key,
                    len(semantic_nodes),
                    len(rust_only_nodes),
                    len(evidence.nodes),
                )
            )
        else:
            unmapped.append((*key, len(evidence.nodes), key in reachability_only))

    print(
        "reverse production Rust function inventory: "
        f"{semantic_complete}/{len(functions)} fully semantic; "
        f"{mixed_complete} mixed semantic/port-only; "
        f"{rust_only_complete} wholly reviewed port-only; "
        f"{len(partial)} partial; {len(unmapped)} unmapped"
    )
    for file, item, semantic, rust_only, total in partial:
        print(
            f"PARTIAL\t{file}\t{item}\t{semantic}/{total} semantic nodes; "
            f"{rust_only}/{total} reviewed port-only nodes"
        )
    for file, item, total, reachable in unmapped:
        status = "REACHABILITY_ONLY" if reachable else "UNMAPPED"
        print(f"{status}\t{file}\t{item}\t{total} nodes")
    return 0


def list_unmapped_java_fields(data: dict) -> int:
    """List canonical Java value declarations absent from the crosswalk."""

    java = java_asts()
    declarations = {
        key: evidence for key, evidence in java.items() if key[1].startswith("<field:")
    }
    reviewed = {
        (entry["java_class"], entry["java_item"]) for entry in data.get("field", [])
    }
    for entry in data.get("java_only_field", []):
        targets = entry.get("java", [entry])
        reviewed.update(
            (target["java_class"], target["java_item"]) for target in targets
        )
    for group in data.get("declaration_group", []):
        java_class = group.get("java_class")
        excluded = set(group.get("exclude", []))
        unpaired = set(group.get("java_unpaired", []))
        reviewed.update(
            key
            for key in declarations
            if key[0] == java_class
            and key[1][len("<field:") : -1] not in excluded
            and key[1][len("<field:") : -1] not in unpaired
        )
    pending = sorted(set(declarations) - reviewed)
    print(
        "unmapped canonical Java declarations: "
        f"{len(pending)}/{len(declarations)} fields, globals, constants, and enum values"
    )
    for owner, count in sorted(Counter(owner for owner, _item in pending).items()):
        print(f"UNMAPPED_JAVA_CLASS\t{owner}\t{count}")
    for owner, item in pending:
        print(
            f"UNMAPPED_JAVA_DECLARATION\t{owner}\t{item}\t"
            f"{len(declarations[(owner, item)].nodes)} nodes"
        )
    return 0


def unbound_local_constant_findings(
    data: dict,
    java: dict[tuple[str, str], AstEvidence],
    rust: dict[tuple[str, str], AstEvidence],
) -> list[tuple[str, str, str, str]]:
    """Find same-module constants used without a per-body semantic target.

    A constant declaration being reviewed somewhere is not enough.  One Java
    body can contain ``1`` while another contains ``10``; if Rust shares a
    candidate-only constant between them, a global declaration inventory only
    proves the constant once and cannot prove that either use corresponds to
    the right Java expression.  Requiring the referenced declaration in the
    same body crosswalk makes that dependency visible to the manual operation
    review and its AST hash.
    """

    constants_by_file: dict[str, dict[str, tuple[str, str]]] = {}
    for key in rust:
        file, item = key
        if not item.startswith("const:"):
            continue
        path = item.removeprefix("const:").replace(" ", "")
        constants_by_file.setdefault(file, {})[path] = key

    declaration_bound: set[tuple[str, str]] = set()
    for field in data.get("field", []):
        declaration_bound.update(
            (target["file"], target["item"])
            for target in field.get("rust", [])
            if target.get("role", "semantic") == "semantic"
        )
    for group in data.get("declaration_group", []):
        pairs, excluded, _errors = declaration_group_pairs(group, java, rust)
        declaration_bound.update(
            rust_key for java_key, rust_key in pairs if java_key not in excluded
        )

    findings: list[tuple[str, str, str, str]] = []
    for entry in [*data.get("body", []), *data.get("helper", [])]:
        label = (
            f"{entry.get('java_class', '<helper>')}."
            f"{entry.get('java_method', entry.get('id', '<unknown>'))}"
            f":{entry.get('java_descriptor', '')}"
        )
        targets = entry.get("rust", [])
        targeted = {(target["file"], target["item"]) for target in targets}
        for target in targets:
            file = target["file"]
            item = target["item"]
            if target.get("role", "semantic") != "semantic" or not item.startswith(
                ("fn:", "impl:")
            ):
                continue
            evidence = rust.get((file, item))
            if evidence is None:
                continue
            local_constants = constants_by_file.get(file, {})
            semantic_nodes = target.get("semantic_nodes", range(len(evidence.nodes)))
            for node_index in semantic_nodes:
                if not isinstance(node_index, int) or not 0 <= node_index < len(
                    evidence.nodes
                ):
                    continue
                node = evidence.nodes[node_index]
                kind, separator, raw_path = node.partition("\t")
                if not separator or kind not in {"PATH", "PATH_EXPR"}:
                    continue
                path = raw_path.replace(" ", "")
                constant = local_constants.get(path)
                if (
                    constant is not None
                    and constant not in declaration_bound
                    and constant not in targeted
                ):
                    findings.append((label, file, item, constant[1]))

    return sorted(set(findings))


def rust_node_ref(value: str, target_count: int, label: str) -> tuple[int, int]:
    try:
        target, node = (int(part) for part in value.split(":", 1))
    except (ValueError, TypeError) as error:
        raise ValueError(f"{label}: invalid Rust node reference {value!r}") from error
    if target < 0 or target >= target_count or node < 0:
        raise ValueError(f"{label}: invalid Rust node reference {value!r}")
    return target, node


def validate_semantic_crosswalk(
    body: dict,
    label: str,
    java_evidence: AstEvidence,
    rust_evidence: list[AstEvidence],
    expected_rust: set[tuple[int, int]] | None = None,
) -> list[str]:
    """Require every executable AST node to participate in one comparison.

    `operation` entries pair one or more Java and Rust nodes under a shared
    semantic operation. `adaptation` entries are the only legal one-sided
    nodes and require a written reason. This makes language/host rewrites
    explicit without claiming syntactic identity.
    """

    errors: list[str] = []
    expected_java = set(range(len(java_evidence.nodes)))
    if expected_rust is None:
        expected_rust = {
            (target, node)
            for target, evidence in enumerate(rust_evidence)
            for node in range(len(evidence.nodes))
        }
    if body.get("java_node_count") != len(expected_java):
        errors.append(
            f"{label}: Java semantic-node ratchet says {body.get('java_node_count')}, "
            f"AST has {len(expected_java)}"
        )
    rust_counts = body.get("rust_node_counts")
    actual_rust_counts = [len(evidence.nodes) for evidence in rust_evidence]
    if rust_counts != actual_rust_counts:
        errors.append(
            f"{label}: Rust semantic-node ratchet says {rust_counts}, "
            f"ASTs have {actual_rust_counts}"
        )

    covered_java: set[int] = set()
    covered_rust: set[tuple[int, int]] = set()

    def add_java(node: int, context: str) -> None:
        if not isinstance(node, int) or node not in expected_java:
            errors.append(f"{label}: {context} has invalid Java node {node!r}")
        elif node in covered_java:
            errors.append(f"{label}: Java node {node} is covered more than once")
        else:
            covered_java.add(node)

    def add_rust(value: str, context: str) -> None:
        try:
            node = rust_node_ref(value, len(rust_evidence), label)
        except ValueError as error:
            errors.append(str(error))
            return
        if node not in expected_rust:
            errors.append(f"{label}: {context} has invalid Rust node {value!r}")
        elif node in covered_rust:
            errors.append(f"{label}: Rust node {value} is covered more than once")
        else:
            covered_rust.add(node)

    def add_java_range(value: object, context: str) -> None:
        if (
            not isinstance(value, list)
            or len(value) != 2
            or not all(isinstance(part, int) for part in value)
            or value[0] > value[1]
        ):
            errors.append(f"{label}: {context} has invalid Java range {value!r}")
            return
        for node in range(value[0], value[1] + 1):
            add_java(node, context)

    def add_rust_range(value: object, context: str) -> None:
        if not isinstance(value, dict):
            errors.append(f"{label}: {context} has invalid Rust range {value!r}")
            return
        target = value.get("target")
        start = value.get("start")
        end = value.get("end")
        if (
            not isinstance(target, int)
            or not isinstance(start, int)
            or not isinstance(end, int)
            or start > end
        ):
            errors.append(f"{label}: {context} has invalid Rust range {value!r}")
            return
        for node in range(start, end + 1):
            add_rust(f"{target}:{node}", context)

    for index, operation in enumerate(body.get("operation", [])):
        context = f"operation {index} ({operation.get('semantic', 'unnamed')})"
        java_nodes = operation.get("java_nodes", [])
        rust_nodes = operation.get("rust_nodes", [])
        java_ranges = operation.get("java_node_ranges", [])
        rust_ranges = operation.get("rust_node_ranges", [])
        if not operation.get("semantic"):
            errors.append(f"{label}: {context} needs a semantic label")
        if (not java_nodes and not java_ranges) or (not rust_nodes and not rust_ranges):
            errors.append(f"{label}: {context} must cover both Java and Rust")
        for node in java_nodes:
            add_java(node, context)
        for value in java_ranges:
            add_java_range(value, context)
        for node in rust_nodes:
            add_rust(node, context)
        for value in rust_ranges:
            add_rust_range(value, context)

    for index, adaptation in enumerate(body.get("adaptation", [])):
        context = f"adaptation {index}"
        side = adaptation.get("side")
        if not adaptation.get("reason"):
            errors.append(f"{label}: {context} needs a reason")
        if side == "java":
            if adaptation.get("rust_nodes") or adaptation.get("rust_node_ranges"):
                errors.append(f"{label}: {context} is Java-only but has Rust nodes")
            for node in adaptation.get("java_nodes", []):
                add_java(node, context)
            for value in adaptation.get("java_node_ranges", []):
                add_java_range(value, context)
        elif side == "rust":
            if adaptation.get("java_nodes") or adaptation.get("java_node_ranges"):
                errors.append(f"{label}: {context} is Rust-only but has Java nodes")
            for node in adaptation.get("rust_nodes", []):
                add_rust(node, context)
            for value in adaptation.get("rust_node_ranges", []):
                add_rust_range(value, context)
        else:
            errors.append(f"{label}: {context} side must be 'java' or 'rust'")

    missing_java = sorted(expected_java - covered_java)
    missing_rust = sorted(expected_rust - covered_rust)
    if missing_java:
        errors.append(f"{label}: uncovered Java semantic nodes {missing_java}")
    if missing_rust:
        errors.append(
            f"{label}: uncovered Rust semantic nodes "
            f"{[f'{target}:{node}' for target, node in missing_rust]}"
        )
    return errors


_INVENTORY_CACHE: dict[str, dict[tuple[str, str, str], str | None]] = {}


def inventory(build_id: str) -> dict[tuple[str, str, str], str | None]:
    """Every bytecode body of the baseline's game classes, straight from the
    hash-verified original payload (never a decompiler)."""

    cached = _INVENTORY_CACHE.get(build_id)
    if cached is not None:
        return cached
    payload = None
    for build in corpus.official_builds():
        if build.build_id == build_id:
            payload = build.payload
            break
    if payload is None:
        raise ValueError(f"build {build_id!r} not found among official payloads")
    raw = dict(corpus.jar_members(payload))
    result: dict[tuple[str, str, str], str | None] = {}
    for name in GAME_CLASSES:
        member = f"{name}.class"
        if member not in raw:
            raise ValueError(f"{member} absent from {build_id}")
        info = classfile.parse_class(member, raw[member])
        for method in info.methods:
            key = (info.internal_name, method.name, method.descriptor)
            if key in result:
                raise ValueError(f"duplicate bytecode body {key}")
            result[key] = method.code_sha256
    _INVENTORY_CACHE[build_id] = result
    return result


def validate(
    list_pending: bool, data: dict | None = None, coverage: bool = False
) -> int:
    if data is None:
        data = tomllib.loads(MANIFEST.read_text())
    bodies = data.get("body", [])
    helpers = data.get("helper", [])
    rust_only = data.get("rust_only", [])
    java_only_fields = data.get("java_only_field", [])
    original = inventory(data["build"])
    errors: list[str] = []

    policy = data.get("policy", {})
    blanket_max_span = policy.get("blanket_max_span", DEFAULT_BLANKET_MAX_SPAN)
    if not isinstance(blanket_max_span, int) or blanket_max_span < 1:
        errors.append("policy.blanket_max_span must be a positive integer")
        blanket_max_span = DEFAULT_BLANKET_MAX_SPAN
    # Per-body burn-down: (java_item, is_per_node_marked, is_fine, atomic_nodes,
    # total_nodes, undecided_advisories). "fine" = passes all three schema-2
    # teeth; "atomic_nodes" = nodes owned by an op within the blanket cap.
    coverage_rows: list[tuple[str, bool, bool, int, int, int]] = []
    if data.get("total_body_count") != len(original):
        errors.append(
            f"total-body ratchet says {data.get('total_body_count')}, "
            f"bytecode has {len(original)}"
        )
    if data.get("reviewed_body_count") != len(bodies):
        errors.append(
            f"review ratchet says {data.get('reviewed_body_count')}, "
            f"manifest has {len(bodies)}"
        )
    semantic_bodies = [
        body for body in bodies if body.get("semantic_status") == "crosswalked"
    ]
    if data.get("semantic_reviewed_body_count", 0) != len(semantic_bodies):
        errors.append(
            "semantic-review ratchet says "
            f"{data.get('semantic_reviewed_body_count', 0)}, manifest has "
            f"{len(semantic_bodies)} crosswalked bodies"
        )
    # The per-node migration ratchet is a FLOOR: the count of bodies that opt
    # into the strict schema-2 contract may only rise. A regressed or unmarked
    # migrated body drops the count below the floor and goes red (and, for a
    # still-marked body, its per-node teeth fire individually above).
    migrated_bodies = [b for b in bodies if b.get("crosswalk") == PER_NODE_MARKER]
    migrated_floor = data.get("crosswalk_migrated_body_count", 0)
    if not isinstance(migrated_floor, int) or migrated_floor < 0:
        errors.append("crosswalk_migrated_body_count must be a non-negative integer")
    elif len(migrated_bodies) < migrated_floor:
        errors.append(
            "per-node migration ratchet regressed: floor is "
            f"{migrated_floor} but only {len(migrated_bodies)} bodies are marked "
            f"crosswalk={PER_NODE_MARKER!r}"
        )
    if data.get("semantic_reviewed_helper_count", 0) != len(helpers):
        errors.append(
            "semantic-helper-review ratchet says "
            f"{data.get('semantic_reviewed_helper_count', 0)}, manifest has "
            f"{len(helpers)} crosswalked canonical helpers"
        )
    if data.get("reviewed_rust_only_count", 0) != len(rust_only):
        errors.append(
            "reviewed-Rust-only ratchet says "
            f"{data.get('reviewed_rust_only_count', 0)}, manifest has "
            f"{len(rust_only)} entries"
        )
    if data.get("reviewed_java_only_field_count", 0) != len(java_only_fields):
        errors.append(
            "reviewed-Java-only-field ratchet says "
            f"{data.get('reviewed_java_only_field_count', 0)}, manifest has "
            f"{len(java_only_fields)} entries"
        )

    java = java_asts()
    fields = data.get("field", [])
    declaration_groups = data.get("declaration_group", [])
    java_field_keys = {key for key in java if key[1].startswith("<field:")}
    if data.get("total_field_count") != len(java_field_keys):
        errors.append(
            f"total-field ratchet says {data.get('total_field_count')}, "
            f"canonical javac AST has {len(java_field_keys)} declarations"
        )
    rust_files = {
        target["file"]
        for entry in [*bodies, *helpers, *fields, *rust_only]
        for target in entry.get("rust", [])
    }
    rust_files.update(
        group["rust_file"]
        for group in declaration_groups
        if isinstance(group.get("rust_file"), str)
    )
    rust = rust_asts(rust_files)
    for label, file, item, constant in unbound_local_constant_findings(
        data, java, rust
    ):
        errors.append(
            f"{label}: same-module candidate constant {file}::{constant} is used by "
            f"{item} but absent from this body crosswalk"
        )
    reviewed: set[tuple[str, str, str]] = set()
    for body in bodies:
        key = (body["java_raw_class"], body["java_method"], body["java_descriptor"])
        label = f"{body['java_class']}.{body['java_method']}:{body['java_descriptor']}"
        if key in reviewed:
            errors.append(f"duplicate reviewed bytecode body {label}")
            continue
        reviewed.add(key)
        code_hash = original.get(key)
        if key not in original:
            errors.append(f"unknown original bytecode body {label}")
        elif code_hash != body.get("original_code_sha256"):
            errors.append(f"original bytecode changed for {label}")

        java_key = (body["java_class"], body["java_item"])
        java_evidence = java.get(java_key)
        if java_evidence is None:
            errors.append(f"missing Java AST {java_key[0]}.{java_key[1]}")
        elif digest(java_evidence.ast) != body.get("java_ast_sha256"):
            errors.append(f"canonical Java AST changed for {label}")

        targets = body.get("rust", [])
        if not targets and body.get("classification") != "erased":
            errors.append(f"{label}: no Rust AST target without classification=erased")
        if not body.get("reason"):
            errors.append(f"{label}: manual review requires a reason")
        target_evidence: list[AstEvidence] = []
        semantic_target_evidence: list[AstEvidence] = []
        selected_semantic_nodes: set[tuple[int, int]] = set()
        for target in targets:
            rust_key = (target["file"], target["item"])
            rust_ast = rust.get(rust_key)
            if rust_ast is None:
                errors.append(
                    f"missing Rust AST {rust_key[0]}::{rust_key[1]} for {label}"
                )
            elif digest(rust_ast.ast) != target.get("ast_sha256"):
                errors.append(
                    f"reviewed Rust AST changed for {label}: {rust_key[0]}::{rust_key[1]}"
                )
            else:
                target_evidence.append(rust_ast)
                if target.get("role", "semantic") == "semantic":
                    semantic_index = len(semantic_target_evidence)
                    semantic_target_evidence.append(rust_ast)
                    nodes = target.get("semantic_nodes", range(len(rust_ast.nodes)))
                    if "semantic_nodes" in target and not target.get(
                        "selection_reason"
                    ):
                        errors.append(
                            f"{label}: selected Rust semantic nodes need a "
                            "selection_reason"
                        )
                    for node in nodes:
                        if (
                            not isinstance(node, int)
                            or node < 0
                            or node >= len(rust_ast.nodes)
                        ):
                            errors.append(
                                f"{label}: invalid semantic node {node!r} for "
                                f"{rust_key[0]}::{rust_key[1]}"
                            )
                        else:
                            selected_semantic_nodes.add((semantic_index, node))
                elif target.get("role") != "reachability":
                    errors.append(
                        f"{label}: Rust target role must be 'semantic' or 'reachability'"
                    )
        marker = body.get("crosswalk")
        per_node = marker == PER_NODE_MARKER
        if marker is not None and not per_node:
            errors.append(
                f"{label}: crosswalk marker must be {PER_NODE_MARKER!r} when present"
            )
        if body.get("semantic_status") == "crosswalked" and java_evidence is not None:
            if len(target_evidence) == len(targets):
                errors.extend(
                    validate_semantic_crosswalk(
                        body,
                        label,
                        java_evidence,
                        semantic_target_evidence,
                        selected_semantic_nodes,
                    )
                )
                # The three schema-2 teeth (blanket cap, operator parity,
                # literal parity). FATAL for a body that opts in with
                # `crosswalk = "per-node"`; ADVISORY (burn-down classification)
                # for every other crosswalked body.
                findings = per_node_findings(
                    body,
                    label,
                    java_evidence,
                    semantic_target_evidence,
                    blanket_max_span,
                )
                if per_node:
                    errors.extend(findings)
                atomic, total = _atomic_node_tally(
                    body, selected_semantic_nodes, blanket_max_span
                )
                coverage_rows.append(
                    (
                        body["java_item"],
                        per_node,
                        not findings,
                        atomic,
                        total,
                        len(findings),
                    )
                )
            elif per_node:
                errors.append(
                    f"{label}: crosswalk=per-node but a Rust AST target is missing "
                    "or drifted (cannot evaluate the per-node teeth)"
                )
        elif per_node:
            errors.append(
                f"{label}: crosswalk=per-node requires semantic_status=crosswalked"
            )
        elif "semantic_status" in body:
            errors.append(f"{label}: semantic_status must be 'crosswalked' when present")

    reviewed_helpers: set[tuple[str, str]] = set()
    for helper in helpers:
        java_key = (helper["java_class"], helper["java_item"])
        label = f"canonical helper {java_key[0]}.{java_key[1]}"
        if java_key in reviewed_helpers:
            errors.append(f"duplicate reviewed {label}")
            continue
        reviewed_helpers.add(java_key)
        java_evidence = java.get(java_key)
        if java_evidence is None:
            errors.append(f"missing Java AST for {label}")
            continue
        if digest(java_evidence.ast) != helper.get("java_ast_sha256"):
            errors.append(f"canonical Java AST changed for {label}")
        if not helper.get("reason"):
            errors.append(f"{label}: semantic helper review requires a reason")

        targets = helper.get("rust", [])
        if not targets:
            errors.append(f"{label}: no Rust AST target")
            continue
        semantic_evidence: list[AstEvidence] = []
        selected_nodes: set[tuple[int, int]] = set()
        all_targets_valid = True
        for target in targets:
            rust_key = (target["file"], target["item"])
            rust_ast = rust.get(rust_key)
            if rust_ast is None:
                errors.append(
                    f"missing Rust AST {rust_key[0]}::{rust_key[1]} for {label}"
                )
                all_targets_valid = False
                continue
            if digest(rust_ast.ast) != target.get("ast_sha256"):
                errors.append(
                    f"reviewed Rust AST changed for {label}: "
                    f"{rust_key[0]}::{rust_key[1]}"
                )
                all_targets_valid = False
                continue
            role = target.get("role", "semantic")
            if role == "reachability":
                continue
            if role != "semantic":
                errors.append(
                    f"{label}: Rust target role must be 'semantic' or 'reachability'"
                )
                all_targets_valid = False
                continue
            semantic_index = len(semantic_evidence)
            semantic_evidence.append(rust_ast)
            nodes = target.get("semantic_nodes", range(len(rust_ast.nodes)))
            if "semantic_nodes" in target and not target.get("selection_reason"):
                errors.append(
                    f"{label}: selected Rust semantic nodes need a selection_reason"
                )
            for node in nodes:
                if not isinstance(node, int) or node < 0 or node >= len(rust_ast.nodes):
                    errors.append(
                        f"{label}: invalid semantic node {node!r} for "
                        f"{rust_key[0]}::{rust_key[1]}"
                    )
                else:
                    selected_nodes.add((semantic_index, node))
        if all_targets_valid:
            errors.extend(
                validate_semantic_crosswalk(
                    helper,
                    label,
                    java_evidence,
                    semantic_evidence,
                    selected_nodes,
                )
            )

    reviewed_fields: set[tuple[str, str]] = set()
    reviewed_java_only_field_ids: set[str] = set()
    for field in java_only_fields:
        entry_id = field.get("id")
        label = f"Java-only declaration entry {entry_id!r}"
        if not isinstance(entry_id, str) or not entry_id:
            errors.append("Java-only declaration entry needs a non-empty id")
        elif entry_id in reviewed_java_only_field_ids:
            errors.append(f"duplicate {label}")
        else:
            reviewed_java_only_field_ids.add(entry_id)
        if field.get("category") not in JAVA_ONLY_FIELD_CATEGORIES:
            errors.append(
                f"{label}: category must be one of "
                f"{', '.join(sorted(JAVA_ONLY_FIELD_CATEGORIES))}"
            )
        if not field.get("reason"):
            errors.append(f"{label}: manual classification requires a reason")
        targets = field.get("java", [field])
        if not isinstance(targets, list) or not targets:
            errors.append(f"{label}: no canonical Java declaration targets")
            continue
        for target in targets:
            java_class = target.get("java_class")
            java_item = target.get("java_item")
            java_key = (java_class, java_item)
            declaration_label = f"{java_class}.{java_item}"
            if java_key in reviewed_fields:
                errors.append(f"duplicate reviewed Java declaration {declaration_label}")
                continue
            reviewed_fields.add(java_key)
            if java_key not in java_field_keys:
                errors.append(f"unknown canonical Java declaration {declaration_label}")
                continue
            java_evidence = java.get(java_key)
            if java_evidence is None:
                errors.append(f"missing Java AST {declaration_label}")
                continue
            if digest(java_evidence.ast) != target.get("java_ast_sha256"):
                errors.append(
                    f"canonical Java field AST changed for {declaration_label}"
                )
            if target.get("java_node_count") != len(java_evidence.nodes):
                errors.append(
                    f"{label} target {declaration_label}: java_node_count says "
                    f"{target.get('java_node_count')}, AST has "
                    f"{len(java_evidence.nodes)}"
                )

    for field in fields:
        java_key = (field["java_class"], field["java_item"])
        label = f"{java_key[0]}.{java_key[1]}"
        if java_key in reviewed_fields:
            errors.append(f"duplicate reviewed Java declaration {label}")
            continue
        reviewed_fields.add(java_key)
        if java_key not in java_field_keys:
            errors.append(f"unknown canonical Java declaration {label}")
        java_evidence = java.get(java_key)
        if java_evidence is None:
            errors.append(f"missing Java AST {label}")
            continue
        if digest(java_evidence.ast) != field.get("java_ast_sha256"):
            errors.append(f"canonical Java field AST changed for {label}")
        if not field.get("reason"):
            errors.append(f"{label}: semantic declaration review requires a reason")

        semantic_evidence: list[AstEvidence] = []
        selected_nodes: set[tuple[int, int]] = set()
        all_targets_valid = True
        for target in field.get("rust", []):
            rust_key = (target["file"], target["item"])
            rust_ast = rust.get(rust_key)
            if rust_ast is None:
                errors.append(
                    f"missing Rust AST {rust_key[0]}::{rust_key[1]} for {label}"
                )
                all_targets_valid = False
                continue
            if digest(rust_ast.ast) != target.get("ast_sha256"):
                errors.append(
                    f"reviewed Rust AST changed for {label}: "
                    f"{rust_key[0]}::{rust_key[1]}"
                )
                all_targets_valid = False
                continue
            if target.get("role", "semantic") == "reachability":
                continue
            if target.get("role", "semantic") != "semantic":
                errors.append(
                    f"{label}: Rust target role must be 'semantic' or 'reachability'"
                )
                all_targets_valid = False
                continue
            semantic_index = len(semantic_evidence)
            semantic_evidence.append(rust_ast)
            nodes = target.get("semantic_nodes", range(len(rust_ast.nodes)))
            for node in nodes:
                if not isinstance(node, int) or node < 0 or node >= len(rust_ast.nodes):
                    errors.append(
                        f"{label}: invalid semantic node {node!r} for "
                        f"{rust_key[0]}::{rust_key[1]}"
                    )
                else:
                    selected_nodes.add((semantic_index, node))
        if not field.get("rust"):
            errors.append(f"{label}: no Rust AST target")
        elif all_targets_valid:
            errors.extend(
                validate_semantic_crosswalk(
                    field,
                    label,
                    java_evidence,
                    semantic_evidence,
                    selected_nodes,
                )
            )

    declaration_group_semantic_coverage: set[tuple[str, str, int]] = set()
    reviewed_declaration_group_ids: set[str] = set()
    for group in declaration_groups:
        group_id = group.get("id")
        label = f"declaration group {group_id!r}"
        if not isinstance(group_id, str) or not group_id:
            errors.append("declaration group needs a non-empty id")
        elif group_id in reviewed_declaration_group_ids:
            errors.append(f"duplicate {label}")
        else:
            reviewed_declaration_group_ids.add(group_id)
        pairs, excluded, group_errors = declaration_group_pairs(group, java, rust)
        errors.extend(group_errors)
        for java_key, rust_key in pairs:
            if java_key in excluded:
                if java_key not in reviewed_fields:
                    errors.append(
                        f"{label}: excluded {java_key[0]}.{java_key[1]} is not "
                        "individually crosswalked"
                    )
                continue
            if java_key in reviewed_fields:
                errors.append(
                    f"{label}: Java declaration is already crosswalked: "
                    f"{java_key[0]}.{java_key[1]}"
                )
                continue
            reviewed_fields.add(java_key)
            rust_evidence = rust.get(rust_key)
            if rust_evidence is not None:
                declaration_group_semantic_coverage.update(
                    (rust_key[0], rust_key[1], node)
                    for node in range(len(rust_evidence.nodes))
                )

    if data.get("semantic_reviewed_field_count", 0) != len(reviewed_fields):
        errors.append(
            "semantic-field-review ratchet says "
            f"{data.get('semantic_reviewed_field_count', 0)}, manifest/group review "
            f"has {len(reviewed_fields)} crosswalked declarations"
        )

    semantic_coverage = set(declaration_group_semantic_coverage)
    for entry in [*bodies, *helpers, *fields]:
        for target in entry.get("rust", []):
            if target.get("role", "semantic") != "semantic":
                continue
            rust_key = (target["file"], target["item"])
            rust_ast = rust.get(rust_key)
            if rust_ast is None:
                continue
            nodes = target.get("semantic_nodes", range(len(rust_ast.nodes)))
            semantic_coverage.update((rust_key[0], rust_key[1], node) for node in nodes)

    reviewed_rust_only_ids: set[str] = set()
    rust_only_coverage: set[tuple[str, str, int]] = set()
    for entry in rust_only:
        entry_id = entry.get("id")
        label = f"Rust-only entry {entry_id!r}"
        if not isinstance(entry_id, str) or not entry_id:
            errors.append("Rust-only entry needs a non-empty id")
        elif entry_id in reviewed_rust_only_ids:
            errors.append(f"duplicate {label}")
        else:
            reviewed_rust_only_ids.add(entry_id)
        if entry.get("category") not in RUST_ONLY_CATEGORIES:
            errors.append(
                f"{label}: category must be one of "
                f"{', '.join(sorted(RUST_ONLY_CATEGORIES))}"
            )
        if not entry.get("reason"):
            errors.append(f"{label}: manual classification requires a reason")
        targets = entry.get("rust", [])
        if not targets:
            errors.append(f"{label}: no Rust AST target")
        for target in targets:
            rust_key = (target["file"], target["item"])
            if not target["file"].startswith(XLAT_PREFIX):
                errors.append(
                    f"{label}: Rust-only ledger is limited to the candidate crate: "
                    f"{rust_key[0]}"
                )
            if not target["item"].startswith(
                ("fn:", "impl:", *RUST_VALUE_DECLARATION_PREFIXES)
            ):
                errors.append(
                    f"{label}: target must be a function, method, or value "
                    f"declaration: {rust_key[1]}"
                )
            rust_ast = rust.get(rust_key)
            if rust_ast is None:
                errors.append(
                    f"missing Rust AST {rust_key[0]}::{rust_key[1]} for {label}"
                )
                continue
            if digest(rust_ast.ast) != target.get("ast_sha256"):
                errors.append(
                    f"reviewed Rust AST changed for {label}: "
                    f"{rust_key[0]}::{rust_key[1]}"
                )
                continue
            nodes = target.get("nodes", range(len(rust_ast.nodes)))
            if "nodes" in target and not target.get("selection_reason"):
                errors.append(
                    f"{label}: selected Rust-only nodes need a selection_reason"
                )
            for node in nodes:
                if not isinstance(node, int) or node < 0 or node >= len(rust_ast.nodes):
                    errors.append(
                        f"{label}: invalid Rust-only node {node!r} for "
                        f"{rust_key[0]}::{rust_key[1]}"
                    )
                    continue
                key = (rust_key[0], rust_key[1], node)
                if key in semantic_coverage:
                    errors.append(
                        f"{label}: Rust-only node is already semantic: "
                        f"{rust_key[0]}::{rust_key[1]} node {node}"
                    )
                if key in rust_only_coverage:
                    errors.append(
                        f"{label}: Rust-only node is classified more than once: "
                        f"{rust_key[0]}::{rust_key[1]} node {node}"
                    )
                rust_only_coverage.add(key)

    if errors:
        print("\n".join(errors), file=sys.stderr)
        return 1
    pending = set(original) - reviewed
    print(
        f"manual Java/Rust body audit: {len(reviewed)}/{len(original)} reviewed "
        f"({len(pending)} pending; constructors and class initializers included)"
    )
    print(
        "exhaustive semantic AST crosswalk: "
        f"{len(semantic_bodies)}/{len(original)} bodies"
    )
    print(f"canonical source-only helper AST crosswalks: {len(reviewed_helpers)}")
    print(
        "exhaustive Java/Rust declaration AST crosswalk: "
        f"{len(reviewed_fields)}/{len(java_field_keys)} fields, globals, and constants"
    )
    print(
        "reviewed canonical-only declaration classifications: "
        f"{len(reviewed_java_only_field_ids)} entries"
    )
    print(
        "reviewed candidate-only Rust classifications: "
        f"{len(reviewed_rust_only_ids)} entries, {len(rust_only_coverage)} AST nodes"
    )

    # --- Per-node burn-down -------------------------------------------------
    fine = sum(1 for row in coverage_rows if row[2])
    coarse = len(coverage_rows) - fine
    marked = sum(1 for row in coverage_rows if row[1])
    atomic_nodes = sum(row[3] for row in coverage_rows)
    total_nodes = sum(row[4] for row in coverage_rows)
    pct = (100.0 * atomic_nodes / total_nodes) if total_nodes else 100.0
    print(
        f"per-node crosswalk burn-down: {marked} migrated (floor "
        f"{migrated_floor}); {fine} fine / {coarse} coarse of "
        f"{len(coverage_rows)} crosswalked; {len(pending)} pending; "
        f"{atomic_nodes}/{total_nodes} nodes atomic-decided ({pct:.1f}%)"
    )
    if coverage:
        for item, is_marked, is_fine, atomic, total, adv in sorted(
            coverage_rows, key=lambda r: (r[2], r[1], -(r[4] - r[3]), r[0])
        ):
            flag = "FINE" if is_fine else "COARSE"
            mark = " [migrated]" if is_marked else ""
            note = "" if is_fine else f"  <= {total - atomic} blanket, {adv} findings"
            print(f"{flag}\t{atomic}/{total}\t{item}{mark}{note}")
    if list_pending:
        for owner, name, descriptor in sorted(pending):
            print(f"PENDING {owner}.{name}:{descriptor}")
    return 0


# Operator swaps that keep a Java or Rust source parseable wherever they occur.
_OPERATOR_SWAPS = (
    (" == ", " != "),
    (" != ", " == "),
    (" < ", " <= "),
    (" > ", " >= "),
)


def _swap_for(ast: str) -> tuple[str, str] | None:
    """The first operator swap present in one item's serialized AST."""

    for needle, replacement in _OPERATOR_SWAPS:
        if needle in ast:
            return needle, replacement
    return None


def _mutated_copy(
    path: Path, destination_root: Path, relative: str, needle: str, replacement: str
) -> None:
    """Copy `relative` under `destination_root` with every `needle` swapped.

    Swapping every occurrence guarantees the reviewed item that contains the
    operator drifts; the swaps are chosen so the mutated file still parses."""

    text = path.read_text()
    target = destination_root / relative
    target.parent.mkdir(parents=True, exist_ok=True)
    target.write_text(text.replace(needle, replacement))


def self_test() -> int:
    """Prove the gate can fail (rulebook R3).

    Part A perturbs each hash-lock/ratchet in the reviewed manifest and runs
    the LIVE validator, requiring the exact red that protects it. Part B
    injects a one-operator drift into a reviewed Rust body and the canonical
    Java source and proves the locked digest changes — with Part A, a single
    drifted AST node therefore turns the gate red.
    """

    base = tomllib.loads(MANIFEST.read_text())
    bodies = base.get("body", [])
    crosswalked = [
        body
        for body in bodies
        if body.get("semantic_status") == "crosswalked" and body.get("rust")
    ]
    if not crosswalked:
        print("self-test needs at least one crosswalked body", file=sys.stderr)
        return 1

    quiet = io.StringIO()
    with contextlib.redirect_stdout(quiet):
        if validate(False, copy.deepcopy(base)) != 0:
            print("self-test baseline is already red", file=sys.stderr)
            return 1

    def flip_bytecode(data: dict) -> None:
        data["body"][bodies.index(crosswalked[0])]["original_code_sha256"] = "0" * 64

    def flip_java_ast(data: dict) -> None:
        data["body"][bodies.index(crosswalked[0])]["java_ast_sha256"] = "0" * 64

    def flip_rust_ast(data: dict) -> None:
        data["body"][bodies.index(crosswalked[0])]["rust"][0]["ast_sha256"] = "0" * 64

    def drop_coverage(data: dict) -> None:
        body = data["body"][bodies.index(crosswalked[0])]
        body["operation"] = []
        body["adaptation"] = []

    def flip_total(data: dict) -> None:
        data["total_body_count"] = data.get("total_body_count", 0) + 1

    checks = [
        (flip_bytecode, "original bytecode changed"),
        (flip_java_ast, "canonical Java AST changed"),
        (flip_rust_ast, "reviewed Rust AST changed"),
        (drop_coverage, "uncovered Java semantic nodes"),
        (flip_total, "total-body ratchet"),
    ]
    for mutate, expected in checks:
        data = copy.deepcopy(base)
        mutate(data)
        captured = io.StringIO()
        with contextlib.redirect_stderr(captured), contextlib.redirect_stdout(quiet):
            status = validate(False, data)
        if status == 0:
            print(f"self-test: perturbation {expected!r} stayed green", file=sys.stderr)
            return 1
        if expected not in captured.getvalue():
            print(
                f"self-test: perturbation red lacks {expected!r}:\n"
                f"{captured.getvalue()}",
                file=sys.stderr,
            )
            return 1

    # Part B (Rust): find a reviewed target whose own serialized AST contains a
    # swappable operator, drift that operator, and require the locked digest to
    # change.
    rust_case = None
    for body in crosswalked:
        for target in body["rust"]:
            evidence = rust_asts({target["file"]}).get((target["file"], target["item"]))
            if evidence is None:
                continue
            swap = _swap_for(evidence.ast)
            if swap is not None:
                rust_case = (target, swap)
                break
        if rust_case is not None:
            break
    if rust_case is None:
        print("self-test: no reviewed Rust target with a swappable operator", file=sys.stderr)
        return 1
    target, (needle, replacement) = rust_case
    rust_relative = target["file"]
    with tempfile.TemporaryDirectory(prefix="gothic-audit-selftest-") as directory:
        mutated_root = Path(directory)
        _mutated_copy(ROOT / rust_relative, mutated_root, rust_relative, needle, replacement)
        mutated = rust_asts({rust_relative}, mutated_root)
        evidence = mutated.get((rust_relative, target["item"]))
        if evidence is None:
            print(
                f"self-test: mutated Rust dump lost {target['item']}", file=sys.stderr
            )
            return 1
        if digest(evidence.ast) == target["ast_sha256"]:
            print(
                "self-test: one-operator Rust drift did not change the locked digest",
                file=sys.stderr,
            )
            return 1

    # Part B (Java): the same one-operator drift against the canonical source.
    java_case = None
    for body in crosswalked:
        evidence = java_asts().get((body["java_class"], body["java_item"]))
        if evidence is None:
            continue
        swap = _swap_for(evidence.ast)
        if swap is not None:
            java_case = (body, swap)
            break
    if java_case is None:
        print("self-test: no crosswalked Java body with a swappable operator", file=sys.stderr)
        return 1
    body, (needle, replacement) = java_case
    java_source = CANONICAL / f"{body['java_class']}.java"
    with tempfile.TemporaryDirectory(prefix="gothic-audit-selftest-java-") as directory:
        mutated_root = Path(directory)
        _mutated_copy(java_source, mutated_root, java_source.name, needle, replacement)
        mutated_java = java_asts(mutated_root)
        evidence = mutated_java.get((body["java_class"], body["java_item"]))
        if evidence is None:
            print(
                f"self-test: mutated Java dump lost {body['java_item']}",
                file=sys.stderr,
            )
            return 1
        if digest(evidence.ast) == body["java_ast_sha256"]:
            print(
                "self-test: one-operator Java drift did not change the locked digest",
                file=sys.stderr,
            )
            return 1

    # Part C: prove the three schema-2 per-node teeth fail on the LIVE gate.
    # Each perturbation rebuilds one real body's crosswalk from scratch, forces
    # `crosswalk = "per-node"` so the teeth are fatal, and constructs COMPLETE
    # coverage (every other node parked in a one-sided adaptation) so the ONLY
    # red is the tooth under test: a whole-body blanket, a Java division paired
    # against a non-realizing Rust node, and a Java integer literal paired
    # against a Rust node that carries no such literal.
    blanket_cap = base.get("policy", {}).get("blanket_max_span", DEFAULT_BLANKET_MAX_SPAN)

    def single_target(candidate: dict):
        semantic = [
            target
            for target in candidate.get("rust", [])
            if target.get("role", "semantic") == "semantic"
        ]
        if len(semantic) != 1:
            return None
        java_ev = java_asts().get((candidate["java_class"], candidate["java_item"]))
        rust_ev = rust_asts({semantic[0]["file"]}).get(
            (semantic[0]["file"], semantic[0]["item"])
        )
        if java_ev is None or rust_ev is None:
            return None
        return java_ev, rust_ev

    per_node_case = None
    for candidate in bodies:
        if (candidate.get("java_node_count") or 0) <= blanket_cap:
            continue
        evidence = single_target(candidate)
        if evidence is None:
            continue
        java_ev, rust_ev = evidence
        div_idx = next(
            (i for i, n in enumerate(java_ev.nodes) if n.split("\t", 1)[0] == "DIVIDE"),
            None,
        )
        lit_idx = next(
            (i for i, n in enumerate(java_ev.nodes) if _java_literal_value(n) is not None),
            None,
        )
        plain_idx = next(
            (
                i
                for i, n in enumerate(rust_ev.nodes)
                if _rust_literal_value(n) is None and not _realizes("DIVIDE", [n])
            ),
            None,
        )
        if div_idx is not None and lit_idx is not None and plain_idx is not None:
            per_node_case = (candidate, java_ev, rust_ev, div_idx, lit_idx, plain_idx)
            break
    if per_node_case is None:
        print(
            "self-test: no body with a DIVIDE + literal + single target to perturb",
            file=sys.stderr,
        )
        return 1
    case_body, case_java, case_rust, div_idx, lit_idx, plain_idx = per_node_case
    case_index = bodies.index(case_body)
    jc = len(case_java.nodes)
    rc = len(case_rust.nodes)

    def rebuild(data: dict, op: dict, keep_java: int, keep_rust: int) -> None:
        """One op plus adaptations that park every other node (complete cover)."""

        target = data["body"][case_index]
        target["crosswalk"] = PER_NODE_MARKER
        target["operation"] = [op]
        adaptation = []
        other_java = [i for i in range(jc) if i != keep_java]
        if other_java:
            adaptation.append(
                {"side": "java", "reason": "selftest park", "java_nodes": other_java}
            )
        other_rust = [f"0:{i}" for i in range(rc) if i != keep_rust]
        if other_rust:
            adaptation.append(
                {"side": "rust", "reason": "selftest park", "rust_nodes": other_rust}
            )
        target["adaptation"] = adaptation

    def coarsen_blanket(data: dict) -> None:
        target = data["body"][case_index]
        target["crosswalk"] = PER_NODE_MARKER
        target["operation"] = [
            {
                "semantic": "one blanket over the whole body",
                "java_node_ranges": [[0, jc - 1]],
                "rust_node_ranges": [{"target": 0, "start": 0, "end": rc - 1}],
            }
        ]
        target["adaptation"] = []

    def break_operator(data: dict) -> None:
        rebuild(
            data,
            {
                "semantic": "selftest: division paired with no Rust idiv",
                "java_nodes": [div_idx],
                "rust_nodes": [f"0:{plain_idx}"],
            },
            div_idx,
            plain_idx,
        )

    def break_literal(data: dict) -> None:
        rebuild(
            data,
            {
                "semantic": "selftest: literal paired with a non-literal Rust node",
                "java_nodes": [lit_idx],
                "rust_nodes": [f"0:{plain_idx}"],
            },
            lit_idx,
            plain_idx,
        )

    per_node_checks = [
        (coarsen_blanket, "coarse blanket"),
        (break_operator, "no Rust realization"),
        (break_literal, "mismatched literal constants"),
    ]
    for mutate, expected in per_node_checks:
        data = copy.deepcopy(base)
        mutate(data)
        captured = io.StringIO()
        with contextlib.redirect_stderr(captured), contextlib.redirect_stdout(quiet):
            status = validate(False, data)
        if status == 0:
            print(f"self-test: per-node perturbation {expected!r} stayed green", file=sys.stderr)
            return 1
        if expected not in captured.getvalue():
            print(
                f"self-test: per-node perturbation red lacks {expected!r}:\n"
                f"{captured.getvalue()}",
                file=sys.stderr,
            )
            return 1

    print(
        "self-test ok: 5 manifest perturbations went red on the live validator; "
        "a one-operator Rust drift and a one-operator canonical-Java drift both "
        "break their locked digests; and the three per-node teeth (coarse "
        "blanket, unrealized division, mismatched literal) each go red on a "
        f"per-node body ({case_body['java_item']})"
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--list-pending", action="store_true")
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="prove the gate can fail on perturbed hashes, coverage, and sources (R3)",
    )
    parser.add_argument(
        "--list-unmapped-rust",
        action="store_true",
        help="list production candidate functions without full semantic AST coverage",
    )
    parser.add_argument(
        "--list-unmapped-fields",
        action="store_true",
        help="list canonical Java value declarations absent from the crosswalk",
    )
    parser.add_argument(
        "--show-java-nodes",
        metavar="CLASS.ITEM",
        help="print indexed javac body nodes for one canonical Java AST item",
    )
    parser.add_argument(
        "--show-rust-nodes",
        nargs=2,
        metavar=("FILE", "ITEM"),
        help="print indexed syn body nodes for one Rust AST item",
    )
    parser.add_argument(
        "--coverage",
        action="store_true",
        help="print the per-node crosswalk burn-down (fine/coarse per body)",
    )
    arguments = parser.parse_args()
    if arguments.self_test:
        return self_test()
    if arguments.show_java_nodes:
        owner, item = arguments.show_java_nodes.split(".", 1)
        evidence = java_asts().get((owner, item))
        if evidence is None:
            parser.error(f"unknown Java AST item {arguments.show_java_nodes}")
        for index, node in enumerate(evidence.nodes):
            print(f"{index}\t{node}")
        return 0
    if arguments.show_rust_nodes:
        file, item = arguments.show_rust_nodes
        evidence = rust_asts({file}).get((file, item))
        if evidence is None:
            parser.error(f"unknown Rust AST item {file}::{item}")
        for index, node in enumerate(evidence.nodes):
            print(f"{index}\t{node}")
        return 0
    status = validate(arguments.list_pending, coverage=arguments.coverage)
    if status == 0:
        data = tomllib.loads(MANIFEST.read_text())
        if arguments.list_unmapped_rust:
            list_unmapped_rust(data)
        if arguments.list_unmapped_fields:
            list_unmapped_java_fields(data)
    return status


if __name__ == "__main__":
    raise SystemExit(main())
