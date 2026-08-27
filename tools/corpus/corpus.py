#!/usr/bin/env python3
"""Load the OFFICIAL Gothic 3 recovery payloads, keyed by content hash.

`java/reconstruction/builds.toml` is the tracked provenance authority (R2) and
`_originals/` holds the immutable, git-ignored payload bytes. This module joins
the two: it materializes each official `[[payload]]` jar's bytes (extracting the
two builds that live *inside* `v10(2).zip`), verifies the bytes hash to the sha
recorded in `builds.toml`, and exposes the language descriptor (`ldf`) that the
build itself carries — never the collected filename (R10).

Only `[[payload]]` jars are returned. `[[archived]]` fan ports are out of scope
for Phase 1 classification; the `jad` companion carries no bytecode.
"""

from __future__ import annotations

import hashlib
import io
import zipfile
from dataclasses import dataclass
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover - Python < 3.11
    import tomli as tomllib  # type: ignore

REPO = Path(__file__).resolve().parents[2]
BUILDS_TOML = REPO / "java" / "reconstruction" / "builds.toml"
ORIGINALS = REPO / "_originals"

# `ldf` is a tiny language-descriptor blob: 01 01 <len> <ASCII code...> 00.
# It is the build's own authoritative language signal (R10: do not read the
# filename). We cross-check it against the .lng filename prefixes in the tools.
LDF_LANGUAGES = {"EN": "en", "RU": "ru", "DE": "de"}


class CorpusError(RuntimeError):
    pass


def sha256(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


@dataclass(frozen=True)
class OfficialBuild:
    build_id: str
    sha256: str
    payload: bytes
    declared_language: str          # builds.toml `language` field
    official: object                # True or the string "uncertain"
    role: str

    @property
    def size(self) -> int:
        return len(self.payload)


def load_manifest() -> dict:
    with BUILDS_TOML.open("rb") as handle:
        return tomllib.load(handle)


def _top_level(container_ref: str) -> str | None:
    ref = container_ref.strip()
    prefix = "_originals/"
    return ref[len(prefix):] if ref.startswith(prefix) else None


def _nested_zip(container_ref: str) -> str | None:
    ref = container_ref.strip()
    marker = "inside _originals/"
    return ref[len(marker):] if ref.startswith(marker) else None


def _resolve_payload_bytes(entry: dict) -> bytes:
    """Return the payload bytes for one `[[payload]]` entry, by content hash.

    Identity is the recorded sha256 (R2/R10) — we accept the bytes only if they
    hash to it, whether they sit top-level or inside a zip wrapper.
    """
    want = entry["sha256"]
    # 1) top-level file.
    for ref in entry.get("containers", []):
        name = _top_level(ref)
        if name is None:
            continue
        path = ORIGINALS / name
        if path.is_file():
            data = path.read_bytes()
            if sha256(data) == want:
                return data
    # 2) nested inside a zip wrapper.
    for ref in entry.get("containers", []):
        zip_name = _nested_zip(ref)
        if zip_name is None:
            continue
        zpath = ORIGINALS / zip_name
        if not zpath.is_file():
            continue
        with zipfile.ZipFile(zpath) as zf:
            for member in zf.namelist():
                data = zf.read(member)
                if sha256(data) == want:
                    return data
    raise CorpusError(
        f"payload {entry['id']} (sha {want[:12]}) not found in _originals; "
        f"materialize it with `just bootstrap <gothic-resources>`"
    )


def read_ldf_language(payload: bytes) -> str | None:
    """Decode the `ldf` language descriptor carried inside a build's jar."""
    with zipfile.ZipFile(io.BytesIO(payload)) as jar:
        if "ldf" not in jar.namelist():
            return None
        blob = jar.read("ldf")
    # 01 01 <len:u8> <code bytes> 00
    if len(blob) < 5 or blob[0] != 1:
        return None
    length = blob[2]
    code = blob[3:3 + length].decode("ascii", errors="replace").upper()
    return LDF_LANGUAGES.get(code, code.lower())


def official_builds() -> list[OfficialBuild]:
    """Every official jar payload, in builds.toml order (baseline first)."""
    manifest = load_manifest()
    builds: list[OfficialBuild] = []
    for entry in manifest.get("payload", []):
        if entry.get("kind") != "jar":
            continue  # the jad companion carries no bytecode
        payload = _resolve_payload_bytes(entry)
        if sha256(payload) != entry["sha256"]:
            raise CorpusError(f"{entry['id']}: resolved bytes do not match sha256")
        builds.append(
            OfficialBuild(
                build_id=entry["id"],
                sha256=entry["sha256"],
                payload=payload,
                declared_language=entry.get("language", "unknown"),
                official=entry.get("official", False),
                role=entry.get("role", ""),
            )
        )
    if not builds:
        raise CorpusError("no official jar payloads found in builds.toml")
    return builds


def jar_members(payload: bytes) -> list[tuple[str, bytes]]:
    """(member_name, bytes) for every non-directory entry, sorted by name."""
    with zipfile.ZipFile(io.BytesIO(payload)) as jar:
        names = sorted(n for n in jar.namelist() if not n.endswith("/"))
        return [(name, jar.read(name)) for name in names]
