#!/usr/bin/env python3
"""Compare Java ME reference frames with the Rust port's, pixel for pixel.

Both runtimes are driven by the *same* route files in
``tools/transliteration/java-me/routes`` and both write one frame per ``shot``
label, so frames pair by label rather than through a hand-maintained table.

Gothic 3: The Beginning is a PURE 2D game -- Graphics/DirectGraphics sprite and
tile blitting on both sides, no M3G/3D. So there is nothing to compare
structurally: **every frame is compared exactly**, and every differing pixel is
a real behavioural difference between the original bytecode (under FreeJ2ME-Plus)
and this transliteration. (stalker-mobile's 3D-structural machinery does not
apply here; this tool is deliberately its 2D layer only.)

The ratchet
-----------

The port does not yet agree with the emulator everywhere -- most obviously the
LCDUI *system* font is substituted differently by each runtime, so any text-
bearing frame carries a stable nonzero pixel difference that is not itself a
transliteration bug. ``tools/transliteration/java-me/agreement.toml`` records the
``differing_pixels`` each label currently achieves. A run fails on a **regression**
(more differing pixels) and equally on an **unrecorded improvement** (fewer), so a
number can only move by someone looking at the diff image and running
``--update-ratchet``. ``differing_pixels = 0`` is the only clean state; anything
else is a recorded, reviewed difference, not a tolerance.

Usage
-----

    tools/transliteration/compare_java_me_frames.py
    tools/transliteration/compare_java_me_frames.py --update-ratchet
    tools/transliteration/compare_java_me_frames.py --routes 00-boot,01-main-menu
"""

from __future__ import annotations

import argparse
import hashlib
import json
import math
import pathlib
import struct
import sys
import zlib
from collections import Counter
from dataclasses import dataclass, field

REPO_ROOT = pathlib.Path(__file__).resolve().parents[2]
DEFAULT_JAR = REPO_ROOT / "_originals" / "Gothic-3-The-Beginning_J2ME_EN_v10.jar"
ROUTE_DIR = REPO_ROOT / "tools/transliteration/java-me/routes"
PATCH_DIR = REPO_ROOT / "tools/transliteration/java-me"
RATCHET = REPO_ROOT / "tools/transliteration/java-me/agreement.toml"
REFERENCE_ENV = REPO_ROOT / "tools/transliteration/java-me/reference-environment.tsv"


# ---------------------------------------------------------------------------
# PNG (minimal, dependency-free: the devshell has neither Pillow nor numpy, and a
# gate that cannot run without an extra package is a gate that stops running).
# ---------------------------------------------------------------------------


@dataclass
class Image:
    width: int
    height: int
    # One 0xRRGGBB integer per pixel, row-major. Alpha is dropped: both runtimes
    # composite into one opaque surface, so alpha carries no information here.
    pixels: list


def _paeth(a: int, b: int, c: int) -> int:
    p = a + b - c
    pa, pb, pc = abs(p - a), abs(p - b), abs(p - c)
    if pa <= pb and pa <= pc:
        return a
    return b if pb <= pc else c


def read_png(path: pathlib.Path) -> Image:
    return decode_png(path.read_bytes(), str(path))


def decode_png(data: bytes, name: str) -> Image:
    if data[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError(f"{name}: not a PNG")
    pos = 8
    width = height = depth = colour = 0
    idat = bytearray()
    palette: list = []
    while pos < len(data):
        (length,) = struct.unpack(">I", data[pos : pos + 4])
        kind = data[pos + 4 : pos + 8]
        body = data[pos + 8 : pos + 8 + length]
        pos += 12 + length
        if kind == b"IHDR":
            width, height, depth, colour, _, _, interlace = struct.unpack(">IIBBBBB", body)
            if depth not in (1, 2, 4, 8):
                raise ValueError(f"{name}: bit depth {depth} is not read")
            if interlace:
                raise ValueError(f"{name}: interlaced PNGs are not read")
        elif kind == b"PLTE":
            palette = [(body[i], body[i + 1], body[i + 2]) for i in range(0, len(body), 3)]
        elif kind == b"IDAT":
            idat += body
        elif kind == b"IEND":
            break

    channels = {0: 1, 2: 3, 3: 1, 4: 2, 6: 4}[colour]
    raw = zlib.decompress(bytes(idat))
    stride = (width * channels * depth + 7) // 8
    step = max(1, channels * depth // 8)
    rows = []
    previous = bytearray(stride)
    offset = 0
    for _ in range(height):
        filter_type = raw[offset]
        offset += 1
        line = bytearray(raw[offset : offset + stride])
        offset += stride
        if filter_type == 1:
            for i in range(step, stride):
                line[i] = (line[i] + line[i - step]) & 0xFF
        elif filter_type == 2:
            for i in range(stride):
                line[i] = (line[i] + previous[i]) & 0xFF
        elif filter_type == 3:
            for i in range(stride):
                left = line[i - step] if i >= step else 0
                line[i] = (line[i] + ((left + previous[i]) >> 1)) & 0xFF
        elif filter_type == 4:
            for i in range(stride):
                left = line[i - step] if i >= step else 0
                upper_left = previous[i - step] if i >= step else 0
                line[i] = (line[i] + _paeth(left, previous[i], upper_left)) & 0xFF
        elif filter_type != 0:
            raise ValueError(f"{name}: unknown PNG filter {filter_type}")
        rows.append(line)
        previous = line

    samples: list = []
    if depth == 8:
        for line in rows:
            samples.extend(line[: width * channels])
    else:
        mask = (1 << depth) - 1
        per_byte = 8 // depth
        for line in rows:
            row_samples = []
            for byte in line:
                for slot in range(per_byte):
                    row_samples.append((byte >> (8 - depth * (slot + 1))) & mask)
            samples.extend(row_samples[: width * channels])

    pixels = []
    if colour == 2:
        for i in range(0, len(samples), 3):
            pixels.append((samples[i] << 16) | (samples[i + 1] << 8) | samples[i + 2])
    elif colour == 6:
        for i in range(0, len(samples), 4):
            pixels.append((samples[i] << 16) | (samples[i + 1] << 8) | samples[i + 2])
    elif colour == 0:
        scale = 255 // ((1 << depth) - 1)
        for value in samples:
            value *= scale
            pixels.append((value << 16) | (value << 8) | value)
    elif colour == 4:
        for i in range(0, len(samples), 2):
            value = samples[i]
            pixels.append((value << 16) | (value << 8) | value)
    elif colour == 3:
        for index in samples:
            red, green, blue = palette[index]
            pixels.append((red << 16) | (green << 8) | blue)
    else:
        raise ValueError(f"{name}: unsupported colour type {colour}")
    return Image(width, height, pixels)


def write_png(path: pathlib.Path, width: int, height: int, pixels: list) -> None:
    raw = bytearray()
    for row in range(height):
        raw.append(0)
        for value in pixels[row * width : (row + 1) * width]:
            raw += bytes(((value >> 16) & 0xFF, (value >> 8) & 0xFF, value & 0xFF))

    def chunk(kind: bytes, body: bytes) -> bytes:
        return (
            struct.pack(">I", len(body))
            + kind
            + body
            + struct.pack(">I", zlib.crc32(kind + body) & 0xFFFFFFFF)
        )

    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(bytes(raw), 9))
        + chunk(b"IEND", b"")
    )


# ---------------------------------------------------------------------------
# routes
# ---------------------------------------------------------------------------


@dataclass
class Shot:
    label: str
    route: str
    layer: str = "2d"
    port_unreachable: bool = False
    reason: str = ""
    same_as: str = ""

    @property
    def key(self) -> str:
        return f"{self.route}/{self.label}"


def read_routes(route_dir: pathlib.Path, only: set | None = None) -> tuple:
    shots = []
    directives: dict = {}
    for path in sorted(route_dir.glob("*.txt")):
        route = path.stem
        if only and route not in only:
            continue
        for raw in path.read_text().splitlines():
            if raw.strip().startswith("#!"):
                directives.setdefault(route, []).append(raw.strip()[2:].strip())
            line = raw.strip()
            if not line.startswith("shot"):
                continue
            tokens = line.split()
            named = {}
            positional = []
            for token in tokens[1:]:
                if "=" in token:
                    key, _, value = token.partition("=")
                    named[key] = value
                else:
                    positional.append(token)
            shots.append(
                Shot(
                    label=positional[0],
                    route=route,
                    layer=named.get("layer", "2d"),
                    port_unreachable=named.get("port") == "unreachable",
                    reason=named.get("reason", "").replace("_", " "),
                    same_as=named.get("same-as", ""),
                )
            )
    return shots, directives


# ---------------------------------------------------------------------------
# capture provenance -- a recorded provenance nobody verifies is worse than none,
# because it reads as evidence. Fail-closed: a missing or disagreeing manifest
# stops the run before any frame is compared.
# ---------------------------------------------------------------------------


def sha256_of(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def read_manifest(path: pathlib.Path) -> dict:
    rows: dict = {}
    for line in path.read_text().splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        key, *rest = line.split("\t")
        if not rest:
            continue
        rows.setdefault(key.strip(), []).append(tuple(part.strip() for part in rest))
    return rows


def single(rows: dict, key: str) -> str | None:
    values = rows.get(key)
    if not values or len(values[0]) != 1:
        return None
    return values[0][0]


def check_capture_provenance(roots: dict, jar: pathlib.Path, routes: set, expected_passes: dict) -> list:
    failures: list = []
    manifests: dict = {}
    for side, root in roots.items():
        path = root / "manifest.tsv"
        if not path.is_file():
            script = "capture_java_me_reference" if side == "emulator" else "capture_port_frames"
            failures.append(
                f"{side}: no manifest.tsv under {root}; captures without recorded "
                f"provenance cannot be shown to match these routes -- recapture with "
                f"tools/transliteration/{script}.sh"
            )
            continue
        manifests[side] = read_manifest(path)
    if failures:
        return failures

    jar_digest = sha256_of(jar) if jar.is_file() else None
    for side, rows in manifests.items():
        recorded = single(rows, "jar_sha256")
        if recorded is None:
            failures.append(f"{side}: manifest records no jar_sha256")
        elif jar_digest is not None and recorded != jar_digest:
            failures.append(
                f"{side}: captured from archive {recorded[:12]}, comparing against "
                f"{jar_digest[:12]} ({jar.name})"
            )

    for side, rows in manifests.items():
        recorded = {name: digest for name, digest in rows.get("route_sha256", []) if digest}
        if not recorded:
            failures.append(
                f"{side}: manifest records no route_sha256 rows, so nothing proves "
                "these frames came from the routes being compared"
            )
            continue
        for route in sorted(routes):
            source = ROUTE_DIR / f"{route}.txt"
            if not source.is_file():
                failures.append(f"{route}: no route file at {source}")
                continue
            current = sha256_of(source)
            if route not in recorded:
                failures.append(f"{side}: {route} was never captured (no route_sha256 row)")
            elif recorded[route] != current:
                failures.append(
                    f"{side}: {route} was captured from route {recorded[route][:12]}, "
                    f"the route on disk is {current[:12]} -- these frames answer "
                    "different keystrokes"
                )

    emulator = manifests.get("emulator", {})
    if not REFERENCE_ENV.is_file():
        failures.append(f"emulator: pinned reference environment is missing: {REFERENCE_ENV}")
        expected_environment = {}
    else:
        expected_environment = read_manifest(REFERENCE_ENV)
    for key in (
        "platform",
        "emulator_repo",
        "emulator_commit",
        "jvm",
        "java_sha256",
        "java_home_nar_sha256",
        "reference_font_family",
        "reference_font_sha256",
    ):
        expected = single(expected_environment, key)
        recorded = single(emulator, key)
        if expected is None:
            failures.append(f"emulator: reference environment records no {key}")
        elif recorded is None:
            failures.append(f"emulator: capture manifest records no {key}")
        elif recorded != expected:
            failures.append(
                f"emulator: capture {key} is {recorded!r}, pinned value is {expected!r}"
            )
    recorded_patches = {
        pathlib.PurePosixPath(name).name: digest
        for name, digest in emulator.get("emulator_patch", [])
        if digest
    }
    current_patches = {p.name: sha256_of(p) for p in sorted(PATCH_DIR.glob("*.patch"))}
    if recorded_patches != current_patches:
        added = sorted(set(current_patches) - set(recorded_patches))
        removed = sorted(set(recorded_patches) - set(current_patches))
        changed = sorted(
            name
            for name in set(recorded_patches) & set(current_patches)
            if recorded_patches[name] != current_patches[name]
        )
        failures.append(
            "emulator: the captures were made with a different patched emulator; "
            f"applied since={added}, no longer applied={removed}, edited={changed}"
        )

    for side, rows in manifests.items():
        recorded = single(rows, "passes")
        found = expected_passes.get(side, 0)
        if recorded is None:
            failures.append(f"{side}: manifest records no pass count")
        elif not recorded.isdigit() or int(recorded) != found:
            failures.append(f"{side}: manifest records {recorded} passes, {found} are on disk")
    return failures


# ---------------------------------------------------------------------------
# comparison + diff images
# ---------------------------------------------------------------------------


@dataclass
class Result:
    label: str
    route: str
    layer: str
    verdict: str  # compared | unstable | port-missing | port-unreachable | emulator-missing
    ok: bool = True
    detail: str = ""
    metrics: dict = field(default_factory=dict)
    diff_image: str = ""

    @property
    def key(self) -> str:
        return f"{self.route}/{self.label}"


def compare_exact(emulator: Image, port: Image) -> dict:
    differing = 0
    squared = 0
    for left, right in zip(emulator.pixels, port.pixels):
        if left == right:
            continue
        differing += 1
        for shift in (16, 8, 0):
            delta = ((left >> shift) & 0xFF) - ((right >> shift) & 0xFF)
            squared += delta * delta
    total = len(emulator.pixels)
    return {
        "differing_pixels": differing,
        "differing_fraction": round(differing / total, 6),
        "rmse": round(math.sqrt(squared / (total * 3)), 4),
    }


PANEL_GAP = 4


def write_diff(path: pathlib.Path, emulator: Image, port: Image) -> None:
    """Panels: emulator | port | amplified difference. A number alone is not
    reviewable; someone has to be able to look."""
    width, height = emulator.width, emulator.height
    panels = 3
    out_width = width * panels + PANEL_GAP * (panels - 1)
    canvas = [0x101010] * (out_width * height)

    def blit(panel: int, pixels: list) -> None:
        x0 = panel * (width + PANEL_GAP)
        for y in range(height):
            row = y * out_width + x0
            canvas[row : row + width] = pixels[y * width : (y + 1) * width]

    blit(0, emulator.pixels)
    blit(1, port.pixels)
    amplified = []
    for left, right in zip(emulator.pixels, port.pixels):
        value = 0
        for shift in (16, 8, 0):
            delta = abs(((left >> shift) & 0xFF) - ((right >> shift) & 0xFF))
            value |= min(255, delta * 4) << shift
        amplified.append(value)
    blit(2, amplified)
    write_png(path, out_width, height, canvas)


# ---------------------------------------------------------------------------
# capture directories
# ---------------------------------------------------------------------------


def passes_of(root: pathlib.Path) -> list:
    if not root.exists():
        return []
    return sorted(root.glob("pass-*"), key=lambda path: int(path.name.split("-")[1]))


def frame_path(pass_dir: pathlib.Path, shot: Shot) -> pathlib.Path:
    return pass_dir / shot.route / f"{shot.label}.png"


def check_stability(root: pathlib.Path, shots: list) -> tuple[list, list]:
    """Every pass must produce the same bytes for the same label. Averaging an
    unstable frame away would hide exactly the class of defect this suite exists
    to find, so instability is a failure of its own. The port is deterministic by
    construction; the emulator runs on wall time, so this is where that assumption
    is actually tested rather than assumed."""
    unstable = []
    missing = []
    dirs = passes_of(root)
    if len(dirs) < 2:
        return unstable, missing
    for shot in shots:
        digests = []
        for pass_dir in dirs:
            path = frame_path(pass_dir, shot)
            if path.exists():
                digests.append((pass_dir.name, f"{zlib.crc32(path.read_bytes()):08x}"))
            else:
                missing.append((shot.key, pass_dir.name))
        if len({digest for _, digest in digests}) > 1:
            unstable.append((shot.key, digests))
    return unstable, missing


# ---------------------------------------------------------------------------
# ratchet
# ---------------------------------------------------------------------------


def load_ratchet(path: pathlib.Path) -> dict:
    if not path.exists():
        return {}
    import tomllib

    return tomllib.loads(path.read_text()).get("shots", {})


def write_ratchet(path: pathlib.Path, results: list, preserve_existing: bool = False) -> None:
    lines = [
        "# Per-label pixel agreement between FreeJ2ME-Plus and this port.",
        "#",
        "# Regenerate with `tools/transliteration/compare_java_me_frames.py",
        "# --update-ratchet` and only after looking at every diff image the run",
        "# wrote. A run fails on a regression AND on an unrecorded improvement, so a",
        "# number here can only move deliberately. Never raise one to make a change",
        "# pass.",
        "#",
        "# Every frame is 2D and compared exactly: `differing_pixels = 0` is the only",
        "# clean state; anything else is a recorded, reviewed difference (most often",
        "# the LCDUI system font, substituted differently by each runtime), not a",
        "# tolerance.",
        "",
    ]
    entries = load_ratchet(path) if preserve_existing else {}
    for result in results:
        entry = {"layer": result.layer, "verdict": result.verdict}
        if result.verdict == "compared":
            value = result.metrics.get("differing_pixels")
            if value is not None:
                entry["differing_pixels"] = value
        entries[result.key] = entry
    for key, entry in sorted(entries.items()):
        lines.append(f'[shots."{key}"]')
        lines.append(f'layer = "{entry["layer"]}"')
        lines.append(f'verdict = "{entry["verdict"]}"')
        if entry["verdict"] == "compared" and "differing_pixels" in entry:
            lines.append(f"differing_pixels = {entry['differing_pixels']}")
        lines.append("")
    path.write_text("\n".join(lines))


# ---------------------------------------------------------------------------
# self-test (R3 can-fail): prove the gate has teeth -- that its comparison and
# ratchet actually FAIL when frames differ more than recorded, and PASS only when
# they match. A gate that cannot be shown to fail asserts nothing. This is
# self-contained (no captures, no emulator) so it always runs, like every other
# `*-canfail` recipe.
# ---------------------------------------------------------------------------


def _ratchet_regressed(recorded: int, now: int) -> bool:
    """The exact regression predicate main() applies to a 2D `compared` label: a
    run fails when the differing-pixel count moved in either direction from the
    recorded value (regression up, unrecorded improvement down)."""
    return now != recorded


def self_test() -> int:
    import tempfile

    failures = []

    def check(name: str, condition: bool) -> None:
        if not condition:
            failures.append(name)

    # 1. The PNG round-trip the whole gate rests on: what the port writes must
    #    read back byte-for-byte, or every pixel count is measuring an artefact.
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = pathlib.Path(tmp)
        original = [((x * 7 + y * 3) & 0xFF) << 16 | ((x * 5) & 0xFF) << 8 | (y & 0xFF)
                    for y in range(8) for x in range(8)]
        write_png(tmp_path / "rt.png", 8, 8, original)
        restored = read_png(tmp_path / "rt.png")
        check("png-roundtrip", restored.pixels == original)

    # 2. compare_exact must report ZERO on identical frames and the EXACT count on
    #    known differences -- not "close", not "a fraction". A gate that undercounts
    #    a real difference is the vacuous-gate failure mode (docs/GATE_AUDIT.md).
    blank = Image(4, 4, [0x000000] * 16)
    check("exact-identical-is-zero", compare_exact(blank, blank)["differing_pixels"] == 0)
    perturbed_pixels = [0x000000] * 16
    perturbed_pixels[5] = 0xFF0000
    perturbed_pixels[10] = 0x00FF00
    perturbed = Image(4, 4, perturbed_pixels)
    check("exact-counts-differences", compare_exact(blank, perturbed)["differing_pixels"] == 2)

    # 3. The ratchet decision itself: recorded == now passes; any move fails. This
    #    is the teeth -- a real capture drifting by even one pixel goes red.
    check("ratchet-match-passes", not _ratchet_regressed(2, 2))
    check("ratchet-regression-fails", _ratchet_regressed(2, 3))
    check("ratchet-improvement-fails", _ratchet_regressed(2, 1))

    # 4. End-to-end: a perturbed frame beyond its recorded count must make main()
    #    return a non-zero (failing) exit. This exercises the real comparison path,
    #    manifests and all, and proves the assembled gate -- not just its parts --
    #    goes red on a divergence.
    end_to_end = _self_test_end_to_end()
    check("end-to-end-green-baseline", end_to_end[0] == 0)
    check("end-to-end-red-on-perturbation", end_to_end[1] != 0)
    check("end-to-end-red-on-reference-environment-drift", end_to_end[2] != 0)

    if failures:
        print("SELF-TEST FAILED -- the gate does not have the teeth it claims:")
        for name in failures:
            print(f"  vacuous: {name}")
        return 1
    print(
        "self-test OK: comparison, ratchet, and environment provenance "
        "fail for their intended divergences and pass on a match"
    )
    return 0


def _self_test_end_to_end() -> tuple[int, int, int]:
    """Build a synthetic two-pass capture pair with matching manifests and a
    ratchet, run the real comparator once unperturbed (expect green) and once with
    one port frame perturbed beyond its recorded count (expect red), and once
    with capture-environment provenance drift (expect red). Returns all three
    exit codes."""
    import subprocess
    import tempfile

    tool = pathlib.Path(__file__).resolve()
    with tempfile.TemporaryDirectory() as tmp:
        base = pathlib.Path(tmp)
        route_dir = base / "routes"
        route_dir.mkdir()
        (route_dir / "z.txt").write_text("wait 0 frames=1\nshot only layer=2d\n")
        route_sha = sha256_of(route_dir / "z.txt")
        jar = base / "fake.jar"
        jar.write_bytes(b"synthetic")
        jar_sha = sha256_of(jar)
        environment = base / "reference-environment.tsv"
        environment_rows = {
            "platform": "synthetic-platform",
            "emulator_repo": "synthetic-repo",
            "emulator_commit": "synthetic",
            "jvm": "synthetic-jvm",
            "java_sha256": "synthetic-java",
            "java_home_nar_sha256": "synthetic-java-home",
            "reference_font_family": "synthetic-font",
            "reference_font_sha256": "synthetic-font-sha",
        }
        environment.write_text(
            "".join(f"{key}\t{value}\n" for key, value in environment_rows.items())
        )
        # The real patch set on disk, so the emulator-patch provenance check agrees.
        patch_rows = "".join(
            f"emulator_patch\ttools/transliteration/java-me/{p.name}\t{sha256_of(p)}\n"
            for p in sorted(PATCH_DIR.glob("*.patch"))
        )

        emu = base / "emulator"
        port = base / "port"
        # Two matching frames per side, per pass -- identical, so the baseline is
        # byte-clean and stable.
        clean = [0x102030] * 16
        for root, tag in ((emu, "emulator"), (port, "port")):
            for p in (1, 2):
                d = root / f"pass-{p}" / "z"
                d.mkdir(parents=True)
                write_png(d / "only.png", 4, 4, clean)
                (d / "route.sha256").write_text(route_sha)
            manifest = [
                f"jar_sha256\t{jar_sha}",
                "passes\t2",
                f"route_sha256\tz\t{route_sha}",
            ]
            if tag == "emulator":
                manifest.extend(f"{key}\t{value}" for key, value in environment_rows.items())
                manifest.append(patch_rows.rstrip("\n"))
            (root / "manifest.tsv").write_text("\n".join(m for m in manifest if m) + "\n")

        ratchet = base / "agreement.toml"
        ratchet.write_text('[shots."z/only"]\nlayer = "2d"\nverdict = "compared"\ndiffering_pixels = 0\n')

        def run() -> tuple[int, str]:
            completed = subprocess.run(
                [
                    sys.executable, str(tool),
                    "--emulator", str(emu), "--port", str(port),
                    "--out", str(base / "diff"), "--jar", str(jar),
                    "--routes", "z",
                ],
                env={**_env(), "GOTHIC_JAVAME_ROUTE_DIR": str(route_dir),
                     "GOTHIC_JAVAME_RATCHET": str(ratchet),
                     "GOTHIC_JAVAME_ENV_SPEC": str(environment)},
                capture_output=True,
                text=True,
            )
            return completed.returncode, completed.stdout + completed.stderr

        green, _ = run()
        # Perturb the port frame in BOTH passes (so it stays stable, not "unstable")
        # beyond its recorded 0 -- a real regression the gate must catch.
        for p in (1, 2):
            noisy = clean.copy()
            noisy[0] = 0xFFFFFF
            write_png(port / f"pass-{p}" / "z" / "only.png", 4, 4, noisy)
        red_code, red_output = run()
        # A crash is not proof that the ratchet rejected the changed pixel. Only
        # return red when the real assembled gate names its intended diagnosis.
        red = red_code if "a regression" in red_output else 0
        for p in (1, 2):
            write_png(port / f"pass-{p}" / "z" / "only.png", 4, 4, clean)
        emulator_manifest = emu / "manifest.tsv"
        emulator_manifest.write_text(
            emulator_manifest.read_text().replace(
                "reference_font_sha256\tsynthetic-font-sha",
                "reference_font_sha256\tinjected-drift",
            )
        )
        provenance_code, provenance_output = run()
        provenance_red = (
            provenance_code
            if "capture reference_font_sha256" in provenance_output
            and "pinned value" in provenance_output
            else 0
        )
        return green, red, provenance_red


def _env() -> dict:
    import os

    return dict(os.environ)


# ---------------------------------------------------------------------------
# main
# ---------------------------------------------------------------------------


def main() -> int:
    # Allow the self-test to redirect the route dir and ratchet without touching
    # the repository's real ones.
    import os

    global ROUTE_DIR, RATCHET, REFERENCE_ENV
    if os.environ.get("GOTHIC_JAVAME_ROUTE_DIR"):
        ROUTE_DIR = pathlib.Path(os.environ["GOTHIC_JAVAME_ROUTE_DIR"])
    if os.environ.get("GOTHIC_JAVAME_RATCHET"):
        RATCHET = pathlib.Path(os.environ["GOTHIC_JAVAME_RATCHET"])
    if os.environ.get("GOTHIC_JAVAME_ENV_SPEC"):
        REFERENCE_ENV = pathlib.Path(os.environ["GOTHIC_JAVAME_ENV_SPEC"])

    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--self-test", action="store_true", help="R3 can-fail: prove the gate has teeth")
    parser.add_argument("--emulator", default=str(REPO_ROOT / "_reference/java-me-captures/emulator"))
    parser.add_argument("--port", default=str(REPO_ROOT / "_reference/java-me-captures/port"))
    parser.add_argument("--out", default=str(REPO_ROOT / "_reference/java-me-captures/diff"))
    parser.add_argument("--jar", default=str(DEFAULT_JAR))
    parser.add_argument("--routes", default="", help="comma-separated route stems")
    parser.add_argument("--update-ratchet", action="store_true")
    parser.add_argument("--allow-single-pass", action="store_true")
    parser.add_argument("--json", default="")
    options = parser.parse_args()

    if options.self_test:
        return self_test()

    emulator_root = pathlib.Path(options.emulator)
    port_root = pathlib.Path(options.port)
    out_root = pathlib.Path(options.out)
    only = set(filter(None, options.routes.split(","))) or None

    shots, directives = read_routes(ROUTE_DIR, only)
    if not shots:
        print("no shots in the selected routes", file=sys.stderr)
        return 2

    # ---------------------------------------------------------- provenance
    provenance = check_capture_provenance(
        {"emulator": emulator_root, "port": port_root},
        pathlib.Path(options.jar),
        {shot.route for shot in shots},
        {"emulator": len(passes_of(emulator_root)), "port": len(passes_of(port_root))},
    )
    if provenance:
        print("capture provenance does not match this repository:", file=sys.stderr)
        for failure in provenance:
            print(f"  {failure}", file=sys.stderr)
        print(
            "\nComparing these frames would report label agreement for inputs that no\n"
            "longer exist. Recapture with `just java-me-frames`.",
            file=sys.stderr,
        )
        return 2

    failures = []
    unstable_labels: dict = {}
    print(f"routes    : {len({shot.route for shot in shots})}")
    print(f"labels    : {len(shots)}")
    for route, lines in sorted(directives.items()):
        for line in lines:
            print(f"deviation : {route}: {line}")

    # ------------------------------------------------------------ stability
    for side, root in (("emulator", emulator_root), ("port", port_root)):
        passes = passes_of(root)
        if not passes:
            print(f"{side:9} : no captures under {root}")
            failures.append(f"{side}: no captures under {root}")
            continue
        if len(passes) < 2:
            message = f"{side}: only one capture pass, so instability is undetectable"
            print(f"{side:9} : 1 pass -- stability NOT checked")
            if not options.allow_single_pass:
                failures.append(message)
            continue
        unstable, missing = check_stability(root, shots)
        print(f"{side:9} : {len(passes)} passes, {len(unstable)} unstable labels")
        for key, pass_name in missing:
            failures.append(f"{side}: {key} is missing from {pass_name}")
        for key, digests in unstable:
            unstable_labels.setdefault(key, []).append(f"{side} {digests}")

    emulator_passes = passes_of(emulator_root)
    if not emulator_passes:
        return 2
    emulator_pass = emulator_passes[0]
    port_passes = passes_of(port_root)
    port_pass = port_passes[0] if port_passes else None

    # ------------------------------------- declared identical-frame checks
    by_label = {shot.label: shot for shot in shots}
    for shot in shots:
        if not shot.same_as:
            continue
        other = by_label.get(shot.same_as)
        if other is None:
            failures.append(f"{shot.key}: same-as names an unknown label {shot.same_as}")
            continue
        for side, pass_dir, fatal in (("emulator", emulator_pass, True), ("port", port_pass, False)):
            if pass_dir is None:
                continue
            first, second = frame_path(pass_dir, shot), frame_path(pass_dir, other)
            if first.exists() and second.exists() and first.read_bytes() != second.read_bytes():
                message = f"{side}: {shot.key} is not identical to {other.key}"
                if fatal:
                    failures.append(message)
                else:
                    print(f"   note             {message}")

    # ------------------------------------------------------------ comparison
    results = []
    for shot in shots:
        emulator_file = frame_path(emulator_pass, shot)
        port_file = frame_path(port_pass, shot) if port_pass else None

        if shot.key in unstable_labels:
            results.append(
                Result(shot.label, shot.route, shot.layer, "unstable", True, "; ".join(unstable_labels[shot.key]))
            )
            continue
        if not emulator_file.exists():
            results.append(
                Result(shot.label, shot.route, shot.layer, "emulator-missing", False,
                       "the route did not reach this label in the emulator")
            )
            continue
        if port_file is None or not port_file.exists():
            results.append(
                Result(shot.label, shot.route, shot.layer,
                       "port-unreachable" if shot.port_unreachable else "port-missing",
                       shot.port_unreachable,
                       shot.reason or "the port produced no frame for this label")
            )
            continue
        if shot.port_unreachable:
            # The port always writes *a* frame -- it runs the script to the end --
            # so "unreachable" means it showed a different state, not that it wrote
            # nothing. A byte-identical frame would mean the declaration is stale.
            identical = emulator_file.read_bytes() == port_file.read_bytes()
            results.append(
                Result(shot.label, shot.route, shot.layer, "port-unreachable", not identical,
                       shot.reason if not identical
                       else "declared unreachable, but the port's frame is byte-identical; "
                            "the declaration is stale")
            )
            continue

        emulator_image = read_png(emulator_file)
        port_image = read_png(port_file)
        if (emulator_image.width, emulator_image.height) != (port_image.width, port_image.height):
            results.append(
                Result(shot.label, shot.route, shot.layer, "compared", False,
                       f"canvas {emulator_image.width}x{emulator_image.height} vs "
                       f"{port_image.width}x{port_image.height}")
            )
            continue

        metrics = compare_exact(emulator_image, port_image)
        detail = (
            "byte-identical"
            if metrics["differing_pixels"] == 0
            else f"{metrics['differing_pixels']} pixels differ, RMSE {metrics['rmse']}"
        )
        result = Result(shot.label, shot.route, shot.layer, "compared", True, detail, metrics)
        if metrics["differing_pixels"]:
            path = out_root / shot.route / f"{shot.label}.diff.png"
            write_diff(path, emulator_image, port_image)
            try:
                result.diff_image = str(path.relative_to(REPO_ROOT))
            except ValueError:
                result.diff_image = str(path.resolve())
        results.append(result)

    # ------------------------------------------------------------ ratchet
    if options.update_ratchet:
        write_ratchet(RATCHET, results, preserve_existing=only is not None)
        print(f"\nratchet rewritten: {RATCHET.relative_to(REPO_ROOT)}")
    else:
        recorded = load_ratchet(RATCHET)
        for result in results:
            entry = recorded.get(result.key)
            if entry is None:
                failures.append(f"{result.key}: no ratchet entry; review the frame and run --update-ratchet")
                continue
            was_verdict = entry.get("verdict")
            if was_verdict != result.verdict:
                # A label recorded `unstable` that is stable this run is not a
                # regression (one steady run is no evidence against a flake). The
                # reverse -- `compared` becoming `unstable` -- is a real failure.
                tolerated = was_verdict == "unstable" and result.verdict == "compared"
                if not tolerated:
                    failures.append(f"{result.key}: verdict {result.verdict}, ratchet says {was_verdict}")
                    continue
                if "differing_pixels" not in entry:
                    print(f"   note {result.key}: recorded unstable, stable this run; nothing recorded to hold it to")
                    continue
            if result.verdict != "compared":
                continue
            was, now = entry.get("differing_pixels", 0), result.metrics["differing_pixels"]
            if now > was:
                failures.append(f"{result.key}: {now} pixels differ, up from {was}; a regression -- see {result.diff_image or '(no diff)'}")
            elif now < was:
                failures.append(f"{result.key}: {now} pixels differ, down from {was}; an improvement, so review the diff and run --update-ratchet")

    # ------------------------------------------------------------ report
    print()
    width = max((len(result.label) for result in results), default=10)
    for result in results:
        flag = "  " if result.ok else "!!"
        print(f"{flag} {result.verdict:16} {result.layer:3} {result.label:{width}}  {result.detail}")
        if result.diff_image:
            print(f"   {'':16} {'':3} {'':{width}}  {result.diff_image}")
        if not result.ok and result.verdict in ("compared", "port-missing", "emulator-missing", "port-unreachable"):
            failures.append(f"{result.key}: {result.detail}")

    counts = Counter(result.verdict for result in results)
    print()
    print("  ".join(f"{verdict}={count}" for verdict, count in sorted(counts.items())))

    if options.json:
        pathlib.Path(options.json).parent.mkdir(parents=True, exist_ok=True)
        pathlib.Path(options.json).write_text(
            json.dumps(
                {
                    "results": [
                        {
                            "key": result.key,
                            "layer": result.layer,
                            "verdict": result.verdict,
                            "ok": result.ok,
                            "detail": result.detail,
                            "metrics": result.metrics,
                            "diff_image": result.diff_image,
                        }
                        for result in results
                    ],
                    "failures": failures,
                },
                indent=2,
            )
        )

    if failures:
        print()
        for failure in dict.fromkeys(failures):
            print(f"FAIL {failure}")
        return 1
    print("\nevery label matches its recorded pixel agreement")
    return 0


if __name__ == "__main__":
    sys.exit(main())
