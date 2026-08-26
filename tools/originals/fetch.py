#!/usr/bin/env python3
"""Materialize `_originals/` from an external `gothic-resources` checkout.

The resource location is NEVER baked into this repository (rulebook R1): it is
passed as an explicit argument, with the `$GOTHIC_RESOURCES` environment
variable as a fallback. This copies the surviving distribution files into the
git-ignored `_originals/` and then runs `verify.py`.

Usage:
    fetch.py <path-to-gothic-resources-checkout-or-its-originals-dir>
    GOTHIC_RESOURCES=<path> fetch.py
"""
from __future__ import annotations

import os
import shutil
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
ORIGINALS = REPO / "_originals"


def resolve_source(argv: list[str]) -> Path:
    raw = argv[0] if argv else os.environ.get("GOTHIC_RESOURCES", "")
    if not raw:
        sys.exit("fetch: no source given. Pass a gothic-resources checkout path "
                 "as an argument or set $GOTHIC_RESOURCES.")
    src = Path(raw).expanduser().resolve()
    # Accept either the repo root (with an originals/ subdir) or the dir itself.
    if (src / "originals").is_dir():
        src = src / "originals"
    if not src.is_dir():
        sys.exit(f"fetch: source is not a directory: {src}")
    return src


def main(argv: list[str]) -> int:
    src = resolve_source(argv)
    if ORIGINALS.is_symlink():
        sys.exit("fetch: _originals is a symlink; refusing (rulebook R2). "
                 "Remove it and let fetch create a real directory.")
    ORIGINALS.mkdir(exist_ok=True)
    copied = 0
    for item in sorted(src.iterdir()):
        if not item.is_file():
            continue
        dest = ORIGINALS / item.name
        if dest.exists() and dest.read_bytes() == item.read_bytes():
            continue
        shutil.copy2(item, dest)
        copied += 1
    print(f"fetch: materialized {ORIGINALS} from {src} ({copied} file(s) copied).")

    # Verify immediately.
    sys.path.insert(0, str(Path(__file__).parent))
    import verify  # noqa: E402

    return verify.main([])


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
