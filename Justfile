set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

default:
    @just --list

# --- Fresh clone -------------------------------------------------------------

# Fresh clone to buildable: fetch resources, then (Phase 1) classify + catalog.
# The resource location is passed explicitly; it is never baked into the repo.
bootstrap resources:
    nix run .#fetch-resources -- {{quote(resources)}}
    just originals-verify
    # Phase 1 will add: just classify && just catalog

# Verify the materialized _originals against builds.toml's sha256/bytes table.
originals-verify:
    python3 tools/originals/verify.py

# Prove the originals-verify gate can fail (rulebook R3). Must exit 0.
originals-verify-canfail:
    python3 tools/originals/verify.py --self-test

# --- Java recovery -----------------------------------------------------------

# Decompile a recovery-target build (default: builds.toml baseline) into the
# git-ignored _reference/ tree, with jadx (primary) + cfr (cross-check).
decompile build="":
    python3 tools/java/decompile.py {{build}}

# --- Test batteries ----------------------------------------------------------

# Run the Python tool tests (if any) and the Rust workspace tests.
test:
    if [ -d tools/tests ]; then python3 -m unittest discover -s tools/tests; fi
    cargo test --workspace

# Every gate the project has today. Grows as phases land; every gate cited here
# must exist and be proven able to fail (rulebook R3, R14).
check:
    just originals-verify
    just originals-verify-canfail
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
