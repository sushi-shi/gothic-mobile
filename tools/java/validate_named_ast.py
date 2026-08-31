#!/usr/bin/env python3
"""Compare canonical named-Java bodies with the obfuscated JADX ASTs.

This is the source-to-source trust boundary that the Java/Rust crosswalk cannot
provide by itself.  The port audit proves which original bytecode body a named
Java body claims and locks the latter's AST, but a hash is not evidence that the
named body was an inert relabeling of the obfuscated decompile.

The validator pairs bodies through the existing bytecode identity in
``transliteration/audits/method-audit.toml`` and compares javac's parsed tree,
independent of formatting and comments.  The comparison is alpha-equivalence,
not a name-blind shape check.  Local bindings may be renamed; game classes,
fields, and methods may take their reviewed names; package qualification may
shorten through imports.  Uses must still follow a consistent renaming, and
external or unmapped calls may not change.  Every operator, literal, cast,
branch, loop, call, allocation, array access, return, throw, synchronization,
and exception boundary remains.

``java/reconstruction/named-ast.toml`` is a two-sided burn-down ratchet.  Every
body recorded exact must stay exact, and a newly exact body also fails until
the improvement is reviewed and recorded.  ``--require-all`` is the terminal
gate: it stays red until the canonical tree is entirely a relabeling (or a
future correction model explicitly derives both views from one owner).

The raw JADX tree contains a few ``??`` type placeholders.  javac still returns
error nodes for those compilation units; such a body is never counted equal to
a valid canonical body.
"""

from __future__ import annotations

import argparse
import base64
import contextlib
from dataclasses import dataclass
import re
import shutil
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
CANONICAL = ROOT / "java/src/main/java/defpackage"
AUDIT = ROOT / "transliteration/audits/method-audit.toml"
SYMBOLS = ROOT / "java/reconstruction/symbols.toml"
RATCHET = ROOT / "java/reconstruction/named-ast.toml"
JAVA_DUMPER = ROOT / "tools/transliteration/JavaAstAuditDump.java"

RAW_CLASSES = {"a", "b", "c", "d", "HG"}
CLASS_NAMES = {
    "a": "World",
    "b": "LevelLoadTask",
    "c": "GameCanvas",
    "d": "BackgroundTicker",
    "HG": "GameShell",
}
NAME_ONLY_KINDS = {"IDENTIFIER", "MEMBER_SELECT"}
PACKAGE_PREFIXES = (
    "com.nokia.mid.ui.",
    "javax.microedition.lcdui.",
    "javax.microedition.media.",
    "javax.microedition.midlet.",
    "javax.microedition.rms.",
    "java.io.",
    "java.lang.",
    "java.util.",
    "defpackage.",
)

sys.path.insert(0, str(ROOT / "tools/corpus"))
import corpus  # noqa: E402


@dataclass(frozen=True)
class Ast:
    source: str
    nodes: tuple[str, ...]


def descriptor_parameter_types(descriptor: str) -> list[str]:
    """Render a JVM descriptor's parameters as JADX's fully-qualified syntax."""

    primitive = {
        "B": "byte",
        "C": "char",
        "D": "double",
        "F": "float",
        "I": "int",
        "J": "long",
        "S": "short",
        "Z": "boolean",
    }
    if not descriptor.startswith("(") or ")" not in descriptor:
        raise ValueError(f"invalid method descriptor {descriptor!r}")
    inner = descriptor[1 : descriptor.index(")")]
    result: list[str] = []
    index = 0
    while index < len(inner):
        dimensions = 0
        while inner[index] == "[":
            dimensions += 1
            index += 1
        tag = inner[index]
        if tag == "L":
            end = inner.index(";", index)
            internal = inner[index + 1 : end]
            base = internal.replace("/", ".")
            if internal in RAW_CLASSES:
                base = f"defpackage.{base}"
            index = end + 1
        else:
            try:
                base = primitive[tag]
            except KeyError as error:
                raise ValueError(
                    f"invalid parameter tag {tag!r} in {descriptor!r}"
                ) from error
            index += 1
        result.append(base + "[]" * dimensions)
    return result


def raw_java_item(method: str, descriptor: str) -> str:
    return f"{method}({','.join(descriptor_parameter_types(descriptor))})"


def java_asts(source_dir: Path) -> dict[tuple[str, str], Ast]:
    sources = sorted(source_dir.glob("*.java"))
    if not sources:
        raise ValueError(f"no Java sources under {source_dir}")
    scratch = ROOT / "_temp"
    scratch.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="gothic-named-ast-") as directory:
        subprocess.run(
            ["javac", "-d", directory, str(JAVA_DUMPER)],
            check=True,
            capture_output=True,
            text=True,
            cwd=scratch,
        )
        parsed = subprocess.run(
            ["java", "-cp", directory, "JavaAstAuditDump", *map(str, sources)],
            check=True,
            capture_output=True,
            text=True,
            cwd=scratch,
        )
    result: dict[tuple[str, str], Ast] = {}
    for line in parsed.stdout.splitlines():
        parts = line.split("\t", 4)
        if len(parts) != 5:
            raise ValueError(f"malformed Java AST row: {line!r}")
        _source, owner, item, encoded_ast, encoded_nodes = parts
        nodes_text = base64.b64decode(encoded_nodes).decode()
        key = (owner, item)
        if key in result:
            raise ValueError(f"duplicate Java AST item {owner}.{item}")
        result[key] = Ast(
            base64.b64decode(encoded_ast).decode(),
            tuple(nodes_text.splitlines()) if nodes_text else (),
        )
    return result


@contextlib.contextmanager
def fresh_raw_jadx(build_id: str):
    """Decompile the hash-verified baseline into disposable evidence.

    The gate must work in a clean bootstrap and must not trust a stale ignored
    ``_reference`` tree.  The Nix-pinned JADX binary is therefore run on the
    verified payload for every check; no copyrighted bytes enter the repo.
    """

    if shutil.which("jadx") is None:
        raise RuntimeError("jadx is not on PATH; run inside `nix develop`")
    build = next(
        (item for item in corpus.official_builds() if item.build_id == build_id),
        None,
    )
    if build is None:
        raise ValueError(f"audit build {build_id!r} is not an official payload")
    with tempfile.TemporaryDirectory(prefix="gothic-obfuscated-jadx-") as directory:
        root = Path(directory)
        jar = root / "baseline.jar"
        jar.write_bytes(build.payload)
        output = root / "out"
        subprocess.run(
            [
                "jadx",
                "--no-res",
                "--no-imports",
                "--threads-count",
                "1",
                "--log-level",
                "error",
                "-d",
                str(output),
                str(jar),
            ],
            check=True,
            capture_output=True,
            text=True,
        )
        source_dir = output / "sources/defpackage"
        if not source_dir.is_dir():
            raise ValueError(f"JADX produced no game source tree under {output}")
        yield source_dir


def structural_nodes(ast: Ast) -> tuple[str, ...]:
    """Erase names and package qualification, retaining executable structure.

    A fully-qualified name has extra MEMBER_SELECT/IDENTIFIER nodes compared
    with an imported short name.  All name nodes are therefore erased here.
    Detail carried by the remaining nodes is retained after removing names:
    literal values, declared/cast/allocation types, call arity, case kind, and
    break/continue labels.  Labels and local-variable names are alpha-renamed.
    """

    labels: dict[str, int] = {}
    result: list[str] = []
    for node in ast.nodes:
        kind, separator, detail = node.partition("\t")
        if kind in NAME_ONLY_KINDS:
            continue
        if kind == "VARIABLE":
            # Variable spelling is not behavior.  Keep its declared type; the
            # binding-aware pass will prove use-to-declaration identity.
            _name, type_separator, declared_type = detail.partition("\t")
            normalized_type = normalize_type(declared_type) if type_separator else ""
            result.append(f"{kind}\t{normalized_type}")
            continue
        if kind == "METHOD_INVOCATION":
            # The select spelling is a name; arity is structural.
            _select, arity_separator, arity = detail.rpartition("\t")
            result.append(f"{kind}\t{arity if arity_separator else ''}")
            continue
        if kind == "NEW_CLASS":
            _type, arity_separator, arity = detail.rpartition("\t")
            result.append(f"{kind}\t{arity if arity_separator else ''}")
            continue
        if kind == "NEW_ARRAY":
            parts = detail.split("\t")
            if len(parts) == 3:
                result.append(
                    f"{kind}\t{normalize_type(parts[0])}\t{parts[1]}\t{parts[2]}"
                )
            else:
                result.append(kind)
            continue
        if kind == "TYPE_CAST":
            result.append(f"{kind}\t{normalize_type(detail)}")
            continue
        if kind in {"BREAK", "CONTINUE"}:
            if detail in {"", "null"}:
                result.append(kind)
            else:
                ordinal = labels.setdefault(detail, len(labels))
                result.append(f"{kind}\tlabel:{ordinal}")
            continue
        result.append(kind + (f"\t{detail}" if separator and detail else ""))
    return tuple(result)


def normalize_type(value: str) -> str:
    """Remove import/package spelling without erasing the actual Java type."""

    value = value.strip()
    for prefix in PACKAGE_PREFIXES:
        value = value.replace(prefix, "")
    for raw, named in CLASS_NAMES.items():
        value = re.sub(rf"\b{re.escape(raw)}\b", named, value)
    return value


def parameter_names(ast: Ast) -> set[str]:
    """Read source parameter binders from javac's normalized declaration text."""

    header = ast.source.split("{", 1)[0]
    groups = re.findall(r"\(([^()]*)\)", header)
    if not groups:
        return set()
    result: set[str] = set()
    for parameter in groups[-1].split(","):
        words = re.findall(r"[A-Za-z_$][A-Za-z0-9_$]*", parameter)
        if words:
            result.add(words[-1])
    return result


def local_names(ast: Ast) -> set[str]:
    result = parameter_names(ast)
    for node in ast.nodes:
        kind, _separator, detail = node.partition("\t")
        if kind == "VARIABLE":
            result.add(detail.split("\t", 1)[0])
    return result


def is_package_part(name: str) -> bool:
    return name in {
        "com",
        "defpackage",
        "io",
        "java",
        "javax",
        "lang",
        "lcdui",
        "media",
        "microedition",
        "mid",
        "midlet",
        "nokia",
        "rms",
        "ui",
        "util",
    }


def identifier_events(ast: Ast) -> tuple[list[tuple[str, str]], set[str]]:
    """Return binding/name events after erasing package qualification.

    Method selects are one event carrying their final spelling and arity; their
    immediately-following Identifier/MemberSelect root is skipped to avoid
    counting the same symbol twice.  Receiver/type qualifiers remain visible.
    """

    locals_in_body = local_names(ast)
    events: list[tuple[str, str]] = []
    skip_select_root = False
    for node in ast.nodes:
        kind, _separator, detail = node.partition("\t")
        if kind == "METHOD_INVOCATION":
            select, arity_separator, arity = detail.rpartition("\t")
            final_names = re.findall(r"[A-Za-z_$][A-Za-z0-9_$]*", select)
            final = final_names[-1] if final_names else select
            events.append((f"method:{arity if arity_separator else '?'}", final))
            skip_select_root = True
            continue
        if kind in NAME_ONLY_KINDS:
            if skip_select_root:
                skip_select_root = False
                continue
            if is_package_part(detail):
                continue
            tag = (
                "local"
                if kind == "IDENTIFIER" and detail in locals_in_body
                else "member"
                if kind == "MEMBER_SELECT"
                else "name"
            )
            events.append((tag, detail))
            continue
        skip_select_root = False
        if kind == "VARIABLE":
            name = detail.split("\t", 1)[0]
            events.append(("local-declaration", name))
    return events, locals_in_body


def dealias_jadx_method(name: str) -> str:
    match = re.fullmatch(r"m\d+(.+)", name)
    return match.group(1) if match else name


def method_origins(data: dict) -> dict[tuple[str, int], set[str]]:
    """(canonical method spelling, arity) -> possible true raw JVM names."""

    result: dict[tuple[str, int], set[str]] = {}
    for class_info in data.get("_symbols", {}).get("classes", {}).values():
        for method in class_info.get("method", []):
            arity = len(descriptor_parameter_types(method["descriptor"]))
            result.setdefault((method["semantic"], arity), set()).add(method["obf"])
    for body in data.get("body", []):
        item = body["java_item"]
        semantic = item.split("(", 1)[0]
        arity = len(descriptor_parameter_types(body["java_descriptor"]))
        result.setdefault((semantic, arity), set()).add(body["java_method"])
    return result


def identifiers_equivalent(
    raw_ast: Ast,
    named_ast: Ast,
    data: dict,
    raw_owner: str,
    raw_fields: dict[str, set[tuple[str, str]]],
    named_fields: dict[str, set[tuple[str, str]]],
    field_pairs: list[tuple[tuple[str, str, str], tuple[str, str, str]]],
) -> tuple[bool, str | None]:
    raw_events, _raw_locals = identifier_events(raw_ast)
    named_events, _named_locals = identifier_events(named_ast)
    if len(raw_events) != len(named_events):
        return False, f"identifier-event count {len(raw_events)} != {len(named_events)}"

    origins = method_origins(data)
    local_forward: dict[str, str] = {}
    local_reverse: dict[str, str] = {}
    field_forward: dict[tuple[str, str], str] = {}
    field_reverse: dict[tuple[str, str], str] = {}

    for index, ((raw_tag, raw_name), (named_tag, named_name)) in enumerate(
        zip(raw_events, named_events)
    ):
        if raw_tag.startswith("method:") or named_tag.startswith("method:"):
            if raw_tag != named_tag:
                return False, f"identifier event {index}: {raw_tag} != {named_tag}"
            arity = int(raw_tag.split(":", 1)[1])
            true_raw = dealias_jadx_method(raw_name)
            expected = origins.get((named_name, arity))
            if expected is not None:
                if true_raw not in expected:
                    return (
                        False,
                        f"call event {index}: raw {raw_name!r} ({true_raw!r}) cannot "
                        f"name canonical {named_name!r}; expected raw {sorted(expected)}",
                    )
            elif raw_name != named_name:
                return (
                    False,
                    f"external/unmapped call event {index}: {raw_name!r} != {named_name!r}",
                )
            continue

        raw_is_local = raw_tag.startswith("local")
        named_is_local = named_tag.startswith("local")
        if raw_is_local or named_is_local:
            if raw_is_local != named_is_local:
                return False, f"identifier event {index}: local/non-local mismatch"
            if raw_tag == "local-declaration":
                old_named = local_forward.get(raw_name)
                if old_named is not None and local_reverse.get(old_named) == raw_name:
                    del local_reverse[old_named]
                old_raw = local_reverse.get(named_name)
                if old_raw is not None and local_forward.get(old_raw) == named_name:
                    del local_forward[old_raw]
                local_forward[raw_name] = named_name
                local_reverse[named_name] = raw_name
                continue
            previous = local_forward.setdefault(raw_name, named_name)
            reverse = local_reverse.setdefault(named_name, raw_name)
            if previous != named_name or reverse != raw_name:
                return False, f"identifier event {index}: inconsistent local alpha-renaming"
            continue

        if raw_name in raw_fields and named_name in named_fields:
            raw_field_owner = raw_owner
            named_field_owner = CLASS_NAMES[raw_owner]
            # A static access is visited as MEMBER_SELECT(field), then its class
            # qualifier.  Preserve that declaring owner: using the body owner
            # here confuses, for example, a.w:[I with a reference to c.w:[I
            # inside class a -- precisely the cross-class aliasing this gate is
            # intended to reject.
            if raw_tag == "member" and index + 1 < len(raw_events):
                raw_qualifier = raw_events[index + 1][1]
                if raw_qualifier in RAW_CLASSES:
                    raw_field_owner = raw_qualifier
            if named_tag == "member" and index + 1 < len(named_events):
                named_qualifier = named_events[index + 1][1]
                if named_qualifier in CLASS_NAMES.values():
                    named_field_owner = named_qualifier
            named_identity = resolve_field_identity(
                named_fields, named_name, named_field_owner
            )
            raw_identity = resolve_field_identity(
                raw_fields,
                raw_name,
                raw_field_owner,
                named_identity[1] if named_identity is not None else None,
            )
            if raw_identity is not None and named_identity is not None:
                field_pairs.append(
                    (
                        (raw_identity[0], raw_name, raw_identity[1]),
                        (named_identity[0], named_name, named_identity[1]),
                    )
                )
            if CLASS_NAMES.get(raw_name, raw_name) == named_name:
                continue
            raw_key = (raw_field_owner, raw_name)
            named_key = (named_field_owner, named_name)
            previous = field_forward.setdefault(raw_key, named_name)
            reverse = field_reverse.setdefault(named_key, raw_name)
            if previous != named_name or reverse != raw_name:
                return False, f"identifier event {index}: inconsistent field alpha-renaming"
            continue
        normalized_raw = CLASS_NAMES.get(raw_name, raw_name)
        if normalized_raw == named_name:
            continue
        return (
            False,
            f"identifier event {index}: non-game symbol {raw_name!r} != {named_name!r}",
        )
    return True, None


def field_declarations(asts: dict[tuple[str, str], Ast]) -> dict[str, set[tuple[str, str]]]:
    """Field spelling -> declared ``(owner, descriptor)`` identities.

    JADX disambiguates colliding original names (for example ``c.b:I``) with a
    stable source alias such as ``f148b``.  The declaration type completes that
    source identity, allowing mappings observed in separate method bodies to be
    checked globally rather than alpha-renamed afresh in each body.
    """

    result: dict[str, set[tuple[str, str]]] = {}
    for (owner, item), ast in asts.items():
        if not item.startswith("<field:"):
            continue
        name = item.removeprefix("<field:").removesuffix(">")
        declaration = next(
            (node for node in ast.nodes if node.startswith(f"VARIABLE\t{name}\t")),
            None,
        )
        if declaration is None:
            raise ValueError(f"field AST has no declaration node: {owner}.{name}")
        source_type = declaration.split("\t", 2)[2]
        descriptor = source_type_descriptor(normalize_type(source_type))
        result.setdefault(name, set()).add((owner, descriptor))
    return result


def resolve_field_identity(
    fields: dict[str, set[tuple[str, str]]],
    name: str,
    preferred_owner: str,
    descriptor: str | None = None,
) -> tuple[str, str] | None:
    """Resolve a field event without guessing across a genuine source collision."""

    candidates = set(fields.get(name, set()))
    if descriptor is not None:
        candidates = {item for item in candidates if item[1] == descriptor}
    preferred = {item for item in candidates if item[0] == preferred_owner}
    if len(preferred) == 1:
        return next(iter(preferred))
    if len(candidates) == 1:
        return next(iter(candidates))
    return None


def raw_ast_for(
    raw: dict[tuple[str, str], Ast], owner: str, method: str, descriptor: str
) -> Ast | None:
    """Resolve JADX's collision alias for one real bytecode method.

    JADX keeps the original JVM name where Java source permits it.  When two
    bytecode methods differ only by return type, or otherwise collide in its
    source model, it emits ``m101g`` and records ``renamed from: g``.  The AST
    dumper intentionally keys source declarations, so resolve the alias by the
    authoritative descriptor's parameter list and JADX's deterministic
    ``m<ordinal><raw>`` spelling.  A non-unique result is refused, never guessed.
    """

    expected_params = raw_java_item("", descriptor)
    expected_return = descriptor[descriptor.index(")") + 1 :]
    candidates: list[Ast] = []
    for (candidate_owner, item), ast in raw.items():
        if candidate_owner != owner or "(" not in item:
            continue
        source_name, params = item.split("(", 1)
        if f"({params}" != expected_params:
            continue
        if source_name != method and not re.fullmatch(
            rf"m\d+{re.escape(method)}", source_name
        ):
            continue
        if method in {"<init>", "<clinit>"}:
            actual_return = "V"
        else:
            before_params = ast.source.split("(", 1)[0].strip()
            return_type = before_params.split()[-2]
            actual_return = source_type_descriptor(return_type)
        if actual_return == expected_return:
            candidates.append(ast)
    if len(candidates) > 1:
        raise ValueError(
            f"ambiguous JADX alias for {owner}.{method}{descriptor}: "
            f"{len(candidates)} candidates"
        )
    return candidates[0] if candidates else None


def source_type_descriptor(source_type: str) -> str:
    primitive = {
        "void": "V",
        "byte": "B",
        "char": "C",
        "double": "D",
        "float": "F",
        "int": "I",
        "long": "J",
        "short": "S",
        "boolean": "Z",
    }
    dimensions = 0
    while source_type.endswith("[]"):
        dimensions += 1
        source_type = source_type[:-2]
    base = primitive.get(source_type)
    if base is None:
        internal = source_type.removeprefix("defpackage.").replace(".", "/")
        base = f"L{internal};"
    return "[" * dimensions + base


def paired_bodies(data: dict) -> list[tuple[str, str, str, str]]:
    pairs: list[tuple[str, str, str, str]] = []
    for body in data.get("body", []):
        pairs.append(
            (
                body["java_raw_class"],
                raw_java_item(body["java_method"], body["java_descriptor"]),
                body["java_class"],
                body["java_item"],
            )
        )
    return pairs


def compare(
    raw: dict[tuple[str, str], Ast],
    named: dict[tuple[str, str], Ast],
    data: dict,
) -> tuple[list[str], list[str], list[str]]:
    equal: list[str] = []
    different: list[str] = []
    missing: list[str] = []
    raw_fields = field_declarations(raw)
    named_fields = field_declarations(named)
    global_forward: dict[tuple[str, str, str], tuple[str, str, str]] = {}
    global_reverse: dict[tuple[str, str, str], tuple[str, str, str]] = {}
    seen: set[tuple[str, str, str]] = set()
    for raw_owner, raw_item, named_owner, named_item in paired_bodies(data):
        identity = (raw_owner, raw_item, named_item)
        if identity in seen:
            raise ValueError(f"duplicate AST pairing {identity}")
        seen.add(identity)
        label = f"{raw_owner}.{raw_item} -> {named_owner}.{named_item}"
        raw_method = raw_item.split("(", 1)[0]
        descriptor = next(
            body["java_descriptor"]
            for body in data.get("body", [])
            if body["java_raw_class"] == raw_owner
            and raw_java_item(body["java_method"], body["java_descriptor"]) == raw_item
            and body["java_item"] == named_item
        )
        raw_ast = raw_ast_for(raw, raw_owner, raw_method, descriptor)
        named_ast = named.get((named_owner, named_item))
        if raw_ast is None or named_ast is None:
            absent = []
            if raw_ast is None:
                absent.append("obfuscated")
            if named_ast is None:
                absent.append("named")
            missing.append(f"{label} ({'/'.join(absent)} AST absent)")
            continue
        raw_nodes = structural_nodes(raw_ast)
        named_nodes = structural_nodes(named_ast)
        if raw_nodes == named_nodes:
            field_pairs: list[
                tuple[tuple[str, str, str], tuple[str, str, str]]
            ] = []
            identifiers_match, reason = identifiers_equivalent(
                raw_ast,
                named_ast,
                data,
                raw_owner,
                raw_fields,
                named_fields,
                field_pairs,
            )
            if identifiers_match:
                conflict = None
                for raw_field, named_field in field_pairs:
                    previous = global_forward.setdefault(raw_field, named_field)
                    reverse = global_reverse.setdefault(named_field, raw_field)
                    if previous != named_field:
                        conflict = (
                            f"global field identity {raw_field} maps to both "
                            f"{previous} and {named_field}"
                        )
                        break
                    if reverse != raw_field:
                        conflict = (
                            f"global semantic field {named_field} maps from both "
                            f"{reverse} and {raw_field}"
                        )
                        break
                if conflict is None:
                    equal.append(label)
                else:
                    different.append(f"{label}: {conflict}")
            else:
                different.append(f"{label}: {reason}")
            continue
        first = next(
            (
                index
                for index, (left, right) in enumerate(zip(raw_nodes, named_nodes))
                if left != right
            ),
            min(len(raw_nodes), len(named_nodes)),
        )
        raw_at = raw_nodes[first] if first < len(raw_nodes) else "<end>"
        named_at = named_nodes[first] if first < len(named_nodes) else "<end>"
        different.append(
            f"{label}: node {first}: obfuscated {raw_at!r}, named {named_at!r} "
            f"({len(raw_nodes)} vs {len(named_nodes)} nodes)"
        )
    return equal, different, missing


def ratchet_text(equal: list[str], audited_count: int) -> str:
    lines = [
        "# Exact obfuscated-JADX -> canonical named-Java AST relabelings.",
        "#",
        "# This is a two-sided set ratchet, not a count-only budget: an exact body",
        "# regressing and a different body improving cannot cancel each other out.",
        "# Update only after reading every newly exact body reported by",
        "# `just named-java-ast-report`.",
        "",
        "version = 1",
        f"audited_body_count = {audited_count}",
        f"equivalent_body_count = {len(equal)}",
        "equivalent = [",
    ]
    for label in sorted(equal):
        escaped = label.replace("\\", "\\\\").replace('"', '\\"')
        lines.append(f'  "{escaped}",')
    lines.extend(["]", ""])
    return "\n".join(lines)


def ratchet_errors(equal: list[str], audited_count: int) -> list[str]:
    if not RATCHET.is_file():
        return [f"missing AST-equivalence ratchet {RATCHET}"]
    recorded = tomllib.loads(RATCHET.read_text())
    errors: list[str] = []
    if recorded.get("version") != 1:
        errors.append(f"{RATCHET}: unsupported version {recorded.get('version')!r}")
    if recorded.get("audited_body_count") != audited_count:
        errors.append(
            f"audited-body ratchet says {recorded.get('audited_body_count')}, "
            f"manifest has {audited_count}"
        )
    expected = recorded.get("equivalent", [])
    if not isinstance(expected, list) or not all(isinstance(item, str) for item in expected):
        errors.append(f"{RATCHET}: equivalent must be an array of strings")
        expected = []
    if len(expected) != len(set(expected)):
        errors.append(f"{RATCHET}: duplicate equivalent body labels")
    if recorded.get("equivalent_body_count") != len(expected):
        errors.append(
            f"equivalent-body ratchet says {recorded.get('equivalent_body_count')}, "
            f"list has {len(expected)}"
        )
    for label in sorted(set(expected) - set(equal)):
        errors.append(f"formerly exact body changed: {label}")
    for label in sorted(set(equal) - set(expected)):
        errors.append(f"new exact body needs review and ratchet update: {label}")
    return errors


def self_test(
    raw: dict[tuple[str, str], Ast],
    named: dict[tuple[str, str], Ast],
    data: dict,
    baseline_equal: list[str],
) -> int:
    if not baseline_equal:
        print("named-ast self-test FAIL: no exact body to perturb", file=sys.stderr)
        return 1

    def perturb_is_caught(category: str) -> bool:
        for raw_owner, raw_item, named_owner, named_item in paired_bodies(data):
            label = f"{raw_owner}.{raw_item} -> {named_owner}.{named_item}"
            if label not in baseline_equal:
                continue
            key = (named_owner, named_item)
            ast = named[key]
            nodes = list(ast.nodes)
            changed = False
            if category == "operator":
                replacements = {
                    "POSTFIX_INCREMENT": "POSTFIX_DECREMENT",
                    "PREFIX_INCREMENT": "PREFIX_DECREMENT",
                    "PLUS": "MINUS",
                    "LESS_THAN": "GREATER_THAN",
                    "EQUAL_TO": "NOT_EQUAL_TO",
                }
                for index, node in enumerate(nodes):
                    node_kind, separator, detail = node.partition("\t")
                    if node_kind in replacements:
                        nodes[index] = replacements[node_kind] + (
                            f"\t{detail}" if separator else ""
                        )
                        changed = True
                        break
            else:
                for index, node in enumerate(nodes):
                    if not node.startswith("METHOD_INVOCATION\t"):
                        continue
                    select, separator, arity = node.removeprefix(
                        "METHOD_INVOCATION\t"
                    ).rpartition("\t")
                    if not separator:
                        continue
                    names = list(re.finditer(r"[A-Za-z_$][A-Za-z0-9_$]*", select))
                    if not names:
                        continue
                    last = names[-1]
                    select = (
                        select[: last.start()]
                        + "injected_wrong_call"
                        + select[last.end() :]
                    )
                    nodes[index] = f"METHOD_INVOCATION\t{select}\t{arity}"
                    changed = True
                    break
            if not changed:
                continue
            mutated = dict(named)
            mutated[key] = Ast(ast.source, tuple(nodes))
            after, _different, _missing = compare(raw, mutated, data)
            return label not in after
        return False

    failures = []
    if not perturb_is_caught("operator"):
        failures.append("an injected operator defect was not caught")
    if not perturb_is_caught("call"):
        failures.append("an injected call-target defect was not caught")

    # R3: reproduce the exact ghost-field failure class.  Find one original field
    # used by at least two exact bodies, then rename it to a different declared
    # same-owner/same-descriptor semantic field in only one body.  Per-body
    # alpha-renaming accepts either spelling; only the global identity bijection
    # can reject their coexistence.
    ghost_mutation_caught = False
    raw_fields = field_declarations(raw)
    named_fields = field_declarations(named)
    field_uses: dict[
        tuple[str, str, str],
        list[
            tuple[
                str,
                tuple[str, str],
                tuple[str, str, str],
            ]
        ],
    ] = {}
    for raw_owner, raw_item, named_owner, named_item in paired_bodies(data):
        label = f"{raw_owner}.{raw_item} -> {named_owner}.{named_item}"
        if label not in baseline_equal:
            continue
        raw_method = raw_item.split("(", 1)[0]
        descriptor = next(
            body["java_descriptor"]
            for body in data.get("body", [])
            if body["java_raw_class"] == raw_owner
            and raw_java_item(body["java_method"], body["java_descriptor"]) == raw_item
            and body["java_item"] == named_item
        )
        raw_ast = raw_ast_for(raw, raw_owner, raw_method, descriptor)
        named_ast = named.get((named_owner, named_item))
        if raw_ast is None or named_ast is None:
            continue
        pairs: list[tuple[tuple[str, str, str], tuple[str, str, str]]] = []
        equivalent, _reason = identifiers_equivalent(
            raw_ast,
            named_ast,
            data,
            raw_owner,
            raw_fields,
            named_fields,
            pairs,
        )
        if not equivalent:
            continue
        for raw_field, named_field in set(pairs):
            field_uses.setdefault(raw_field, []).append(
                (label, (named_owner, named_item), named_field)
            )
    for uses in field_uses.values():
        if len({label for label, _key, _field in uses}) < 2:
            continue
        _label, key, original = uses[0]
        original_owner, original_name, descriptor = original
        alternate = next(
            (
                name
                for name, identities in named_fields.items()
                if name != original_name
                and (original_owner, descriptor) in identities
            ),
            None,
        )
        if alternate is None:
            continue
        named_ast = named[key]
        nodes = tuple(
            node.rsplit("\t", 1)[0] + "\t" + alternate
            if node.endswith("\t" + original_name)
            else node
            for node in named_ast.nodes
        )
        if nodes == named_ast.nodes:
            continue
        mutated = dict(named)
        mutated[key] = Ast(named_ast.source, nodes)
        after, _different, _missing = compare(raw, mutated, data)
        ghost_mutation_caught = len(after) < len(baseline_equal)
        if ghost_mutation_caught:
            break
    if not ghost_mutation_caught:
        failures.append("an injected cross-body duplicate field identity was not caught")
    if RATCHET.is_file():
        expected = tomllib.loads(RATCHET.read_text()).get("equivalent", [])
        if expected and not ratchet_errors(
            [item for item in baseline_equal if item != expected[0]],
            len(data.get("body", [])),
        ):
            failures.append("removing a recorded exact body did not break the ratchet")
    if failures:
        print("named-ast self-test FAIL:", file=sys.stderr)
        for failure in failures:
            print(f"  - {failure}", file=sys.stderr)
        return 1
    print(
        "named-ast self-test OK: injected operator, call-target, and cross-body "
        "duplicate-field defects go red; the exact-body set ratchet is two-sided"
    )
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--require-all",
        action="store_true",
        help="fail unless every audited body is exactly alpha-equivalent",
    )
    parser.add_argument(
        "--verbose", action="store_true", help="print each alpha-equivalent body"
    )
    parser.add_argument(
        "--report-different",
        action="store_true",
        help="print every non-equivalent body and its first AST difference",
    )
    parser.add_argument(
        "--update-ratchet",
        action="store_true",
        help="record the current exact-body set after reviewing every improvement",
    )
    parser.add_argument(
        "--self-test", action="store_true", help="prove the live gate can go red"
    )
    arguments = parser.parse_args(argv)

    data = tomllib.loads(AUDIT.read_text())
    data["_symbols"] = tomllib.loads(SYMBOLS.read_text())
    try:
        with fresh_raw_jadx(data["build"]) as raw_source_dir:
            raw = java_asts(raw_source_dir)
            named = java_asts(CANONICAL)
            equal, different, missing = compare(raw, named, data)
    except (OSError, RuntimeError, ValueError, subprocess.CalledProcessError) as error:
        print(f"named-ast: {error}", file=sys.stderr)
        return 2

    if arguments.self_test:
        return self_test(raw, named, data, equal)

    if arguments.update_ratchet:
        RATCHET.write_text(ratchet_text(equal, len(data.get("body", []))))
        print(f"recorded {len(equal)} exact bodies in {RATCHET}")
        return 0

    print(
        "named AST equivalence: "
        f"{len(equal)}/{len(data.get('body', []))} audited bodies are pure "
        f"AST relabelings; {len(different)} differ; {len(missing)} absent"
    )
    if arguments.verbose:
        for item in equal:
            print(f"EQUAL\t{item}")
    if arguments.report_different:
        for item in different:
            print(f"DIFFERENT\t{item}")
    for item in missing:
        print(f"MISSING\t{item}")

    errors = ratchet_errors(equal, len(data.get("body", [])))
    if errors:
        print("named AST ratchet FAIL:", file=sys.stderr)
        for error in errors:
            print(f"  - {error}", file=sys.stderr)
    if arguments.require_all and (different or missing):
        return 1
    return 1 if errors else 0


if __name__ == "__main__":
    raise SystemExit(main())
