#!/usr/bin/env python3
"""Reconcile the materialized `_originals/` against `builds.toml`.

`builds.toml` (rulebook R2) is the single tracked owner of provenance; the
binary payloads are never committed. This gate proves that whatever is sitting
in `_originals/` is byte-for-byte the corpus we recorded — no corruption, no
unknown file, nothing missing. It verifies:

  * every top-level file in `_originals/` hashes to a known payload/container;
  * every nested payload and the JAD extract byte-exactly from their container;
  * every top-level payload and every container is present.

Any mismatch exits non-zero (so it works as a CI gate). Run with `--self-test`
to prove the gate can fail (rulebook R3): it corrupts a byte in memory and
confirms detection.
"""
from __future__ import annotations

import hashlib
import io
import sys
import zipfile
from pathlib import Path

try:
    import tomllib
except ModuleNotFoundError:  # pragma: no cover - Python < 3.11
    import tomli as tomllib  # type: ignore

REPO = Path(__file__).resolve().parents[2]
BUILDS = REPO / "java" / "reconstruction" / "builds.toml"
ORIGINALS = REPO / "_originals"


def sha256_bytes(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def load_manifest() -> dict:
    with BUILDS.open("rb") as fh:
        return tomllib.load(fh)


def top_level_name(container_ref: str) -> str | None:
    """`_originals/<file>` -> `<file>`; `inside _originals/<zip>` -> None."""
    ref = container_ref.strip()
    prefix = "_originals/"
    if ref.startswith(prefix):
        return ref[len(prefix):]
    return None


def container_file(container_ref: str) -> str | None:
    """`inside _originals/<zip>` -> `<zip>`; else None."""
    ref = container_ref.strip()
    marker = "inside _originals/"
    if ref.startswith(marker):
        return ref[len(marker):]
    return None


def verify(manifest: dict, *, corrupt: str | None = None) -> list[str]:
    """Return a list of problems (empty == corpus verified).

    `corrupt` is a sha256 whose first payload byte is flipped before hashing,
    used by --self-test to prove the gate detects tampering.
    """
    problems: list[str] = []
    # Official recovery corpus + archived (unofficial) builds are both preserved
    # and verified — every file in _originals must be accounted for (R2). Only
    # `payload` are recovery targets; `archived` are kept for provenance.
    payloads = manifest.get("payload", []) + manifest.get("archived", [])
    containers = manifest.get("container", [])

    # sha256 -> (expected_bytes, id) for everything we know about.
    known: dict[str, tuple[int, str]] = {}
    for entry in payloads + containers:
        known[entry["sha256"]] = (entry.get("bytes", -1), entry["id"])

    def digest(data: bytes, sha_expected: str) -> tuple[str, int]:
        if corrupt is not None and sha_expected == corrupt and data:
            data = bytes([data[0] ^ 0xFF]) + data[1:]
        return sha256_bytes(data), len(data)

    if not ORIGINALS.is_dir():
        return [f"_originals/ is not a directory: {ORIGINALS} "
                f"(materialize it with `nix run .#fetch-resources -- <source>`)"]
    if ORIGINALS.is_symlink():
        problems.append("_originals/ is a symlink; it must be a real directory "
                        "(rulebook R2 — symlink hazard).")

    # 1) every file physically present must be a known payload/container.
    present: dict[str, Path] = {}
    for path in sorted(ORIGINALS.iterdir()):
        if not path.is_file():
            continue
        data = path.read_bytes()
        # We don't yet know which sha this should be; hash straight (no corrupt
        # injection here — corruption is exercised via the extract path below).
        sha = sha256_bytes(data)
        if sha not in known:
            problems.append(f"unknown file in _originals (not in builds.toml): "
                            f"{path.name} sha256={sha[:12]}")
            continue
        exp_bytes, ident = known[sha]
        if exp_bytes != -1 and exp_bytes != len(data):
            problems.append(f"{path.name}: bytes {len(data)} != builds.toml {exp_bytes} ({ident})")
        present[sha] = path

    # 2) coverage: every top-level payload/container must be present.
    for entry in payloads:
        tops = [top_level_name(c) for c in entry.get("containers", [])]
        tops = [t for t in tops if t]
        if not tops:
            continue  # nested-only payload, checked in step 3
        if entry["sha256"] not in present:
            problems.append(f"missing top-level payload {entry['id']} "
                            f"(sha {entry['sha256'][:12]})")
    for entry in containers:
        if entry["sha256"] not in present:
            problems.append(f"missing container {entry['id']} (sha {entry['sha256'][:12]})")

    # 3) nested payloads + JAD: extract from their container and verify.
    container_by_name: dict[str, bytes] = {}
    for entry in containers:
        p = present.get(entry["sha256"])
        if p is not None:
            container_by_name[Path(entry["collected_as"][0]).name] = p.read_bytes()

    for entry in payloads:
        nested_containers = [container_file(c) for c in entry.get("containers", [])]
        nested_containers = [c for c in nested_containers if c]
        if not nested_containers:
            continue
        if entry["sha256"] in present:
            continue  # also present top-level (e.g. the base jar); already checked
        found = False
        for zip_name in nested_containers:
            blob = container_by_name.get(zip_name)
            if blob is None:
                continue
            try:
                with zipfile.ZipFile(io.BytesIO(blob)) as zf:
                    for name in zf.namelist():
                        member = zf.read(name)
                        sha, nbytes = digest(member, entry["sha256"])
                        if sha == entry["sha256"]:
                            found = True
                            exp = entry.get("bytes", -1)
                            if exp != -1 and exp != nbytes:
                                problems.append(f"{entry['id']}: nested bytes "
                                                f"{nbytes} != builds.toml {exp}")
                            break
            except zipfile.BadZipFile:
                problems.append(f"{zip_name}: not a valid zip")
            if found:
                break
        if not found:
            problems.append(f"nested payload {entry['id']} not found in its "
                            f"container(s) {nested_containers} "
                            f"(or hash mismatch)")

    return problems


def main(argv: list[str]) -> int:
    manifest = load_manifest()

    if "--self-test" in argv:
        # Rulebook R3: prove the gate can fail. Pick the baseline sha and corrupt it.
        baseline_id = manifest.get("baseline")
        target = next(p["sha256"] for p in manifest["payload"]
                      if p["id"] == baseline_id)
        clean = verify(manifest)
        # Corrupt a payload only reachable via extraction so digest() bites.
        all_entries = manifest.get("payload", []) + manifest.get("archived", [])
        nested = next(
            e["sha256"] for e in all_entries
            if all(c.strip().startswith("inside ") for c in e.get("containers", []))
            and e.get("containers")
        )
        dirty = verify(manifest, corrupt=nested)
        if clean:
            print("SELF-TEST FAILED: clean corpus already reports problems:")
            for pr in clean:
                print("  -", pr)
            return 3
        if not dirty:
            print("SELF-TEST FAILED: corrupting a payload did NOT trip the gate "
                  "(vacuous gate).")
            return 3
        print(f"self-test OK: clean corpus verifies; a one-byte corruption of "
              f"{nested[:12]} is detected ({len(dirty)} problem(s)).")
        return 0

    problems = verify(manifest)
    if problems:
        print(f"originals-verify: {len(problems)} problem(s):", file=sys.stderr)
        for pr in problems:
            print("  -", pr, file=sys.stderr)
        return 1
    n_payloads = len(manifest.get("payload", []))
    n_archived = len(manifest.get("archived", []))
    n_containers = len(manifest.get("container", []))
    print(f"originals-verify OK: {n_payloads} official payloads + {n_archived} "
          f"archived + {n_containers} containers reconciled against builds.toml.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
