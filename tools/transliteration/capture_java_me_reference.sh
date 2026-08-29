#!/usr/bin/env bash
#
# Capture Java ME reference frames for Gothic 3: The Beginning from a real J2ME
# runtime (FreeJ2ME-Plus), driven by the SHARED route scripts.
#
# This is an *independent witness* for what the phone platform did with the
# original bytecode. The game's classes contain no javax.* / com.nokia.* : the
# handset firmware was never shipped in the JAR, so MIDP/LCDUI/Nokia-UI/RMS/MMAPI
# can only ever be reimplemented. Our Rust port reimplements them; so does
# FreeJ2ME-Plus. Running the *original bytecode* on a *different* reimplementation
# is the only second opinion we have on the platform half of the port.
#
# An emulator is NOT the handset. Treat every capture as a second opinion, never
# as ground truth. See docs/RENDERING_TESTS.md.
#
# Nothing third-party is vendored into this repository (R1, resource-free). This
# script clones and builds FreeJ2ME-Plus into a git-ignored scratch directory,
# applies the two determinism patches in tools/transliteration/java-me/*.patch,
# and writes only PNGs plus a manifest into _reference/java-me-captures/.
#
# Gothic 3 is a PURE 2D LCDUI/Nokia-UI MIDlet -- no M3G/3D. So only the two
# game-agnostic determinism patches are applied (deterministic clock + input);
# stalker-mobile's 3D-specific FreeJ2ME patches do not apply here.
#
# The routes are in tools/transliteration/java-me/routes/. They are *shared* with
# the port -- `gothic-linux --script` reads the same files -- so the comparison
# is "the same keystrokes into both runtimes".
#
# Usage:
#   tools/transliteration/capture_java_me_reference.sh [options]
#
#     --scratch DIR    where to clone/build the emulator (default _temp/freej2me-build)
#     --out DIR        capture root (default _reference/java-me-captures/emulator)
#     --routes A,B     only these routes, by file stem
#     --route-dir DIR  read routes from here instead of tools/transliteration/java-me/routes
#     --passes N       run the whole matrix N times (default 2, for flakiness)
#     --build-only     build the emulator and stop
#
# Environment:
#   JAVA_HOME  a *non-headless* JDK. The nix devshell's openjdk-headless-17 has no
#              libfontmanager and FreeJ2ME's PlatformFont needs AWT font metrics.
#              A nixpkgs openjdk-21 in the store works. Autodetected if unset.
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRATCH="$REPO_ROOT/_temp/freej2me-build"
OUT_DIR="$REPO_ROOT/_reference/java-me-captures/emulator"
ROUTE_DIR="$REPO_ROOT/tools/transliteration/java-me/routes"
JAR="$REPO_ROOT/_originals/Gothic-3-The-Beginning_J2ME_EN_v10.jar"
ROUTE_FILTER=""
PASSES=2
BUILD_ONLY=0

# Pinned so a rerun reproduces these captures. This is the SAME revision
# stalker-mobile pins, which is what the two determinism patches were written
# against. Bump deliberately, never silently.
EMU_REPO="https://github.com/TASEmulators/freej2me-plus.git"
EMU_COMMIT="373c3636042a5ae80c745647e08d3633d08a95eb"

# The port's canvas (gothic-linux host.rs: W=240 H=320). The game reads
# getWidth()/getHeight() in c's constructor and lays out to them, so the emulator
# must run at the same screen size for a like-for-like frame.
CANVAS_W=240
CANVAS_H=320

while [ $# -gt 0 ]; do
  case "$1" in
    --scratch) SCRATCH="$2"; shift 2 ;;
    --out) OUT_DIR="$2"; shift 2 ;;
    --routes) ROUTE_FILTER="$2"; shift 2 ;;
    --route-dir) ROUTE_DIR="$2"; shift 2 ;;
    --passes) PASSES="$2"; shift 2 ;;
    --build-only) BUILD_ONLY=1; shift ;;
    -h|--help) sed -n '2,40p' "$0"; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done

log() { printf '[capture] %s\n' "$*" >&2; }

find_java() {
  # Probe every candidate JDK for headless AWT font metrics, which FreeJ2ME needs
  # before it can even construct MobilePlatform. JAVA_HOME is *probed like any
  # other candidate* rather than trusted: the devshell exports the headless
  # openjdk-17, which has no libfontmanager, and taking it on trust fails at
  # PlatformFont.<init> with an UnsatisfiedLinkError after the whole emulator has
  # compiled.
  local probe_dir="$SCRATCH/probe"
  mkdir -p "$probe_dir"
  cat > "$probe_dir/FontProbe.java" <<'EOF'
public class FontProbe { public static void main(String[] a) throws Exception {
  java.awt.image.BufferedImage i = new java.awt.image.BufferedImage(8,8,2);
  System.out.println(i.createGraphics().getFontMetrics(new java.awt.Font("Monospace",0,12)).getHeight());
}}
EOF
  local candidate
  for candidate in ${JAVA_HOME:+"$JAVA_HOME/bin"} \
      $(ls -d /nix/store/*openjdk-2[0-9].*/bin /nix/store/*openjdk-1[7-9]*/bin 2>/dev/null | grep -v headless) ; do
    [ -x "$candidate/javac" ] || continue
    "$candidate/javac" -d "$probe_dir" "$probe_dir/FontProbe.java" >/dev/null 2>&1 || continue
    if "$candidate/java" -Djava.awt.headless=true -cp "$probe_dir" FontProbe >/dev/null 2>&1; then
      echo "$candidate"; return
    fi
  done
  log "FATAL: no JDK with working headless AWT font metrics found. Set JAVA_HOME."
  exit 1
}

JAVA_BIN="$(find_java)"
JAVA_VERSION="$("$JAVA_BIN/java" -version 2>&1 | head -1)"
log "using JDK at $JAVA_BIN ($JAVA_VERSION)"

[ -f "$JAR" ] || { log "FATAL: missing $JAR"; exit 1; }

# ---------------------------------------------------------------- build emulator
EMU="$SCRATCH/freej2me-plus"
CLASSES="$EMU/build-patched/classes"
DRIVER="$SCRATCH/driver"
PATCHES=("$REPO_ROOT"/tools/transliteration/java-me/*.patch)
# A stamp over everything that decides what gets built, so repeated capture runs
# do not pay for a full recompile.
STAMP_WANT="$EMU_COMMIT $(sha256sum "${PATCHES[@]}" | cut -d' ' -f1 | tr '\n' ' ')$(sha256sum "$REPO_ROOT/tools/transliteration/java-me/HeadlessCapture.java" | cut -d' ' -f1) $JAVA_BIN"
STAMP_FILE="$SCRATCH/build.stamp"
if [ -f "$STAMP_FILE" ] && [ "$(cat "$STAMP_FILE")" = "$STAMP_WANT" ] && [ -d "$CLASSES" ] && [ -d "$DRIVER" ]; then
  log "emulator and driver already built for this pin; skipping rebuild"
  [ "$BUILD_ONLY" = "1" ] && exit 0
else
  if [ ! -d "$EMU/.git" ]; then
    log "cloning FreeJ2ME-Plus into $EMU"
    mkdir -p "$SCRATCH"
    git clone "$EMU_REPO" "$EMU"
  fi
  git -C "$EMU" fetch --depth 200 origin >/dev/null 2>&1 || true
  git -C "$EMU" checkout -q --force "$EMU_COMMIT"
  git -C "$EMU" clean -qfd -e build -e build-patched

  # The two local patches, applied in name order. Each adds a disabled-by-default
  # headless-capture hook to a *general* FreeJ2ME file; neither is tuned to make
  # the emulator agree with this port.
  #
  #   freej2me-plus-deterministic-clock.patch
  #     Adds a clock hook used only by HeadlessCapture. The original bytecode's
  #     System.currentTimeMillis calls are already routed through
  #     MIDletEnhancements by FreeJ2ME; the hook lets a gated comparison advance
  #     that substituted clock by each route command's exact time.
  #
  #   freej2me-plus-deterministic-input.patch
  #     Adds a Display hook used after the capture driver gates the event thread
  #     inside a completed paint. It drains the ordinary Canvas key callback at
  #     the route boundary, eliminating host-thread races without bypassing the
  #     original game's input delivery path.
  for patch in "${PATCHES[@]}"; do
    log "applying $(basename "$patch")"
    git -C "$EMU" apply --ignore-space-change "$patch"
  done

  log "compiling emulator"
  rm -rf "$EMU/build-patched"; mkdir -p "$CLASSES"
  find "$EMU/src" -name '*.java' -not -path "$EMU/src/libretro/*" > "$SCRATCH/srcs.txt"
  "$JAVA_BIN/javac" -g -nowarn -source 8 -target 8 -encoding utf-8 \
    -d "$CLASSES" "@$SCRATCH/srcs.txt" 2>&1 | grep -vE 'warning|^Note:' || true
  cp -r "$EMU/resources/." "$CLASSES/" 2>/dev/null || true

  log "compiling headless capture driver"
  rm -rf "$DRIVER"; mkdir -p "$DRIVER"
  "$JAVA_BIN/javac" -cp "$CLASSES" -d "$DRIVER" "$REPO_ROOT/tools/transliteration/java-me/HeadlessCapture.java"

  printf '%s' "$STAMP_WANT" > "$STAMP_FILE"
fi

[ "$BUILD_ONLY" = "1" ] && { log "build only; stopping"; exit 0; }

# ---------------------------------------------------------------- routes
routes=()
for file in "$ROUTE_DIR"/*.txt; do
  stem="$(basename "$file" .txt)"
  if [ -n "$ROUTE_FILTER" ]; then
    case ",$ROUTE_FILTER," in *",$stem,"*) ;; *) continue ;; esac
  fi
  routes+=("$stem")
done
[ "${#routes[@]}" -gt 0 ] || { log "FATAL: no routes selected"; exit 1; }
log "routes: ${routes[*]}"

# A scoped or lower-pass rerun must not inherit an older selected route from a
# pass it will not rewrite.
for pass_dir in "$OUT_DIR"/pass-*; do
  [ -d "$pass_dir" ] || continue
  for stem in "${routes[@]}"; do
    rm -rf "$pass_dir/$stem"
  done
  rmdir "$pass_dir" 2>/dev/null || true
done

run_route() { # run_route <out-dir> <route-stem>
  local dir="$1" stem="$2"; shift 2
  rm -rf "$dir"; mkdir -p "$dir"
  # A per-run working directory: FreeJ2ME writes its RMS record store beside the
  # process, so a fresh directory is what makes every route a fresh install.
  local work="$SCRATCH/work/$$-$RANDOM"
  rm -rf "$work"; mkdir -p "$work"
  if ! ( cd "$work" && "$JAVA_BIN/java" \
      --add-opens=java.base/java.lang=ALL-UNNAMED \
      --add-opens=java.base/java.util=ALL-UNNAMED \
      -Djava.awt.headless=true -Dfile.encoding=ISO_8859_1 \
      -cp "$CLASSES:$DRIVER" HeadlessCapture \
      --jar "$JAR" --width "$CANVAS_W" --height "$CANVAS_H" \
      --out "$dir" --script "$ROUTE_DIR/$stem.txt" --log 1 --backlight 0 \
      > "$dir/run.log" 2>&1 ); then
    log "FATAL: $stem failed; see $dir/run.log"
    rm -rf "$work"
    return 1
  fi
  rm -rf "$work"
  local shots
  shots="$(find "$dir" -name '*.png' | wc -l)"
  if [ "$shots" -eq 0 ]; then
    log "FATAL: $stem exited cleanly but wrote no frames; see $dir/run.log"
    return 1
  fi
  sha256sum "$ROUTE_DIR/$stem.txt" | cut -d' ' -f1 > "$dir/route.sha256"
  log "  $stem: $shots frames"
}

mkdir -p "$OUT_DIR"
for pass in $(seq 1 "$PASSES"); do
  log "pass $pass of $PASSES"
  for stem in "${routes[@]}"; do
    run_route "$OUT_DIR/pass-$pass/$stem" "$stem"
  done
done

# ---------------------------------------------------------------- manifest
row() { printf '%s\t%s\n' "$1" "$2"; }
{
  echo "# Java ME reference captures -- machine-readable provenance."
  echo "# Regenerate with tools/transliteration/capture_java_me_reference.sh."
  row captured_utc "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  row repo_head "$(git -C "$REPO_ROOT" rev-parse --short HEAD)"
  row jar "$(basename "$JAR")"
  row jar_sha256 "$(sha256sum "$JAR" | cut -d' ' -f1)"
  row canvas "${CANVAS_W}x${CANVAS_H}"
  row emulator_repo "$EMU_REPO"
  row emulator_commit "$EMU_COMMIT"
  for patch in "${PATCHES[@]}"; do
    printf 'emulator_patch\t%s\t%s\n' "tools/transliteration/java-me/$(basename "$patch")" \
      "$(sha256sum "$patch" | cut -d' ' -f1)"
  done
  row jvm "$JAVA_VERSION"
  row passes "$PASSES"
  row routes_captured "${routes[*]}"
  for stamp in "$OUT_DIR"/pass-1/*/route.sha256; do
    [ -f "$stamp" ] || continue
    printf 'route_sha256\t%s\t%s\n' "$(basename "$(dirname "$stamp")")" "$(cat "$stamp")"
  done
} > "$OUT_DIR/manifest.tsv"

log "captures written to $OUT_DIR"
