#!/usr/bin/env bash
#
# Drive the shared route scripts into the Rust port and capture one frame per
# `shot`, in the layout `tools/transliteration/compare_java_me_frames.py` expects.
#
# The routes in tools/transliteration/java-me/routes are the *same files* that
# drive FreeJ2ME-Plus through capture_java_me_reference.sh. Feeding the same
# keystrokes into both runtimes is what makes the comparison a comparison of
# behaviour, and it exercises the input path -- which seeding a save into both
# would not. `gothic-linux --script` boots GameHost to the main menu (state 5)
# and drives it; the emulator-only boot preamble is marked `port=skip` in the
# routes (see docs/ORACLE.md).
#
# Usage:
#   tools/transliteration/capture_port_frames.sh [options]
#
#     --out DIR        capture root (default _reference/java-me-captures/port)
#     --routes A,B     only these routes, by file stem
#     --route-dir DIR  read routes from here instead of tools/transliteration/java-me/routes
#     --passes N       run the whole matrix N times (default 2, for the comparator's
#                      per-side stability check)
#     --binary PATH    use this gothic-linux instead of building one
#     --jar PATH       archive to run (default the baseline EN v10 JAR)
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
OUT_DIR="$REPO_ROOT/_reference/java-me-captures/port"
ROUTE_DIR="$REPO_ROOT/tools/transliteration/java-me/routes"
JAR="$REPO_ROOT/_originals/Gothic-3-The-Beginning_J2ME_EN_v10.jar"
BINARY=""
ROUTE_FILTER=""
PASSES=2

while [ $# -gt 0 ]; do
  case "$1" in
    --out) OUT_DIR="$2"; shift 2 ;;
    --routes) ROUTE_FILTER="$2"; shift 2 ;;
    --route-dir) ROUTE_DIR="$2"; shift 2 ;;
    --passes) PASSES="$2"; shift 2 ;;
    --binary) BINARY="$2"; shift 2 ;;
    --jar) JAR="$2"; shift 2 ;;
    -h|--help) sed -n '2,26p' "$0"; exit 0 ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done

log() { printf '[port-capture] %s\n' "$*" >&2; }

[ -f "$JAR" ] || { log "FATAL: missing $JAR"; exit 1; }

if [ -z "$BINARY" ]; then
  log "building gothic-linux (release)"
  ( cd "$REPO_ROOT" && cargo build --release -p gothic-linux >/dev/null )
  BINARY="$REPO_ROOT/target/release/gothic-linux"
fi
[ -x "$BINARY" ] || { log "FATAL: $BINARY is not executable"; exit 1; }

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

# Do not let a scoped or lower-pass rerun inherit stale selected-route frames
# from a pass it will not rewrite. Unselected routes in the same root survive.
for pass_dir in "$OUT_DIR"/pass-*; do
  [ -d "$pass_dir" ] || continue
  for stem in "${routes[@]}"; do
    rm -rf "$pass_dir/$stem"
  done
  rmdir "$pass_dir" 2>/dev/null || true
done

mkdir -p "$OUT_DIR"
for pass in $(seq 1 "$PASSES"); do
  log "pass $pass of $PASSES"
  dir="$OUT_DIR/pass-$pass"
  mkdir -p "$dir"
  for stem in "${routes[@]}"; do
    if ! "$BINARY" --jar "$JAR" --renderer=cpu \
      --script="$ROUTE_DIR/$stem.txt" --capture-dir="$dir" \
      > "$dir/$stem.run.log" 2>&1; then
      log "FATAL: $stem failed; see $dir/$stem.run.log"
      exit 1
    fi
    # Stamp the route beside the frames it produced, so a partial re-run cannot
    # date one route's keystrokes by another route's capture.
    sha256sum "$ROUTE_DIR/$stem.txt" | cut -d' ' -f1 > "$dir/$stem/route.sha256"
    log "  $stem: $(find "$dir/$stem" -name '*.png' | wc -l) frames"
  done
done

row() { printf '%s\t%s\n' "$1" "$2"; }
{
  echo "# Rust port capture provenance. Regenerate with tools/transliteration/capture_port_frames.sh."
  echo "# Read by tools/transliteration/compare_java_me_frames.py, which refuses to"
  echo "# compare frames whose recorded routes or archive no longer match the tree."
  row captured_utc "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
  row repo_head "$(git -C "$REPO_ROOT" rev-parse --short HEAD)"
  row jar "$(basename "$JAR")"
  row jar_sha256 "$(sha256sum "$JAR" | cut -d' ' -f1)"
  row binary_sha256 "$(sha256sum "$BINARY" | cut -d' ' -f1)"
  row renderer cpu
  row passes "$PASSES"
  row routes_captured "${routes[*]}"
  for stamp in "$OUT_DIR"/pass-1/*/route.sha256; do
    [ -f "$stamp" ] || continue
    printf 'route_sha256\t%s\t%s\n' "$(basename "$(dirname "$stamp")")" "$(cat "$stamp")"
  done
} > "$OUT_DIR/manifest.tsv"

log "captures written to $OUT_DIR"
