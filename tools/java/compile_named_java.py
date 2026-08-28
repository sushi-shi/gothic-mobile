#!/usr/bin/env python3
"""Compile the canonical named Java reconstruction and optionally package a JAR.

The Java ME API stubs (`java/api-stubs/`) are compiled into a separate
temporary class path. They are never copied into the application classes or a
resulting JAR: a phone or emulator must provide the MIDP/LCDUI/RMS/MMAPI/Nokia
APIs at runtime, exactly as it did for the original game.

The canonical tree under `java/src/main/java/` is recovered incrementally
(rulebook: the bytecode is the authority, the decompiles are drafting aids,
`java/reconstruction/symbols.toml` is the naming authority). This tool proves
the recovered source is well-formed, self-consistent Java at every step.
"""

from __future__ import annotations

import argparse
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE_ROOT = ROOT / "java/src/main/java"
STUB_ROOT = ROOT / "java/api-stubs"


def java_sources(root: Path) -> list[Path]:
    sources = sorted(root.rglob("*.java"))
    if not sources:
        raise SystemExit(f"no Java sources found under {root}")
    return sources


def run_javac(sources: list[Path], destination: Path, class_path: Path | None = None) -> None:
    command = [
        "javac",
        "-encoding",
        "UTF-8",
        "--release",
        "8",
        "-d",
        str(destination),
    ]
    if class_path is not None:
        command.extend(["-classpath", str(class_path)])
    command.extend(map(str, sources))
    # cwd under git-ignored _temp/ so a dropped javac argfile never lands in
    # the repo root.
    scratch = ROOT / "_temp"
    scratch.mkdir(exist_ok=True)
    subprocess.run(command, check=True, cwd=scratch)


def compile_source(emit_classes: Path | None = None) -> None:
    with tempfile.TemporaryDirectory(prefix="gothic-java-build-") as temporary:
        temporary_root = Path(temporary)
        stub_classes = temporary_root / "stub-classes"
        application_classes = temporary_root / "application-classes"
        stub_classes.mkdir()
        application_classes.mkdir()

        run_javac(java_sources(STUB_ROOT), stub_classes)
        run_javac(java_sources(SOURCE_ROOT), application_classes, stub_classes)

        if emit_classes is not None:
            if emit_classes.exists():
                shutil.rmtree(emit_classes)
            shutil.copytree(application_classes, emit_classes)


def write_jar(classes_root: Path, destination: Path) -> None:
    """Write a deterministic JAR containing application classes only."""

    destination.parent.mkdir(parents=True, exist_ok=True)
    temporary = destination.with_suffix(destination.suffix + ".tmp")
    if temporary.exists():
        temporary.unlink()
    with zipfile.ZipFile(temporary, "w", compression=zipfile.ZIP_DEFLATED) as archive:
        manifest = zipfile.ZipInfo("META-INF/MANIFEST.MF", date_time=(1980, 1, 1, 0, 0, 0))
        manifest.external_attr = 0o100644 << 16
        archive.writestr(manifest, b"Manifest-Version: 1.0\r\n\r\n")
        for source in sorted(classes_root.rglob("*.class")):
            entry = zipfile.ZipInfo(
                source.relative_to(classes_root).as_posix(),
                date_time=(1980, 1, 1, 0, 0, 0),
            )
            entry.external_attr = 0o100644 << 16
            archive.writestr(entry, source.read_bytes())
    temporary.replace(destination)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--jar",
        type=Path,
        help="package the compiled application classes into this deterministic JAR",
    )
    arguments = parser.parse_args()
    if arguments.jar is None:
        compile_source()
        print(f"typecheck ok: {len(java_sources(SOURCE_ROOT))} canonical sources")
        return 0
    with tempfile.TemporaryDirectory(prefix="gothic-java-jar-") as temporary:
        classes = Path(temporary) / "classes"
        compile_source(classes)
        write_jar(classes, arguments.jar)
    print(f"wrote {arguments.jar}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
