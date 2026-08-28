set shell := ["bash", "-eu", "-o", "pipefail", "-c"]

default:
    @just --list

# --- Fresh clone -------------------------------------------------------------

# Fresh clone to buildable: fetch resources, then (Phase 1) classify + catalog.
# The resource location is passed explicitly; it is never baked into the repo.
bootstrap resources:
    nix run .#fetch-resources -- {{quote(resources)}}
    just originals-verify
    just classify
    just catalog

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

# Regenerate each method's numeric-opcode shape from the class bytes, then verify a
# second regeneration is byte-identical (R8). NOTE (gate-audit): the correctness
# teeth is the extraction itself asserting NON-EMPTY shapes (proven able to fail by
# `numeric-shape-canfail`); the `--check` re-run is a determinism/reproducibility
# check, not the correctness proof — kept because reproducibility matters.
numeric-shape:
    python3 tools/java/validate_numeric_shape.py
    python3 tools/java/validate_numeric_shape.py --check

# Prove the numeric-shape gate can fail (rulebook R3).
numeric-shape-canfail:
    python3 tools/java/validate_numeric_shape.py --self-test

# Verify every named symbol exists in the bytecode (R10/R14).
symbols:
    python3 tools/java/validate_symbols.py --check

# Prove the symbols gate can fail (rulebook R3).
symbols-canfail:
    python3 tools/java/validate_symbols.py --self-test

# --- Canonical named Java (java/src/main/java) --------------------------------

# Type-check the canonical named-Java reconstruction against the Java ME stubs.
java-typecheck:
    python3 tools/java/compile_named_java.py

# Compile the canonical classes and package a deterministic, stub-free JAR.
java-build:
    python3 tools/java/compile_named_java.py --jar target/java/gothic-java.jar

# --- AST-crosswalk method audit (Phase 3) -------------------------------------

# Compare reviewed Java/Rust bodies through complete AST node crosswalks:
# baseline bytecode (authority) + javac AST of the canonical named Java +
# syn AST of the Rust, all hash-locked. Findings: docs/CROSSWALK_FINDINGS.md.
port-method-audit-check:
    python3 tools/transliteration/validate_port_method_audit.py

# Prove the crosswalk gate can fail (rulebook R3): perturbed hashes/coverage go
# red on the live validator, and a one-operator source drift breaks its digest.
port-method-audit-canfail:
    python3 tools/transliteration/validate_port_method_audit.py --self-test

# List the bytecode bodies not yet crosswalked.
port-method-audit-pending:
    python3 tools/transliteration/validate_port_method_audit.py --list-pending

# List gothic-game-xlat production functions without full semantic AST coverage.
port-rust-function-audit:
    python3 tools/transliteration/validate_port_method_audit.py --list-unmapped-rust

# --- Corpus classification (Phase 1) -----------------------------------------

# Fingerprint the official builds' Java and emit class inventory/deltas.
classify:
    python3 tools/corpus/classify.py

# Prove the classify gate can fail (rulebook R3).
classify-canfail:
    python3 tools/corpus/classify.py --self-test

# Deduplicate every non-class resource across the official builds.
catalog:
    python3 tools/corpus/catalog_resources.py

# Prove the catalog gate can fail (rulebook R3).
catalog-canfail:
    python3 tools/corpus/catalog_resources.py --self-test

# --- Resource formats (Phase 1) ----------------------------------------------

# Parse every official resource blob from _originals (fails if _originals is
# absent; never skips). Can-fail proven in tests/corpus_acceptance.rs.
formats-corpus:
    cargo test -p gothic-formats --test corpus_acceptance

# Import every official build's resources into typed arenas (fails if _originals
# absent; never skips). Can-fail proven by perturbing a corpus count.
content-test:
    cargo test -p gothic-content

# --- Transliteration (Phase 3) -----------------------------------------------

# Behavioral unit tests for the strict transliteration.
xlat-test:
    cargo test -p gothic-game-xlat

# Cross-check the transliterated .lng decoder against gothic-formats' independent
# parser on every real corpus blob (two implementations, one truth; R3 rotation
# control inside the test). Fails if _originals absent.
xlat-lng-oracle:
    cargo test -p gothic-game-xlat --test lng_oracle

# The first rendered frame: boot -> build menu -> paint into a framebuffer and
# assert real pixels (distinct colours, foreground vs background). Fails on a
# blank frame (R3). Fails if _originals absent.
first-frame:
    cargo test -p gothic-game-xlat --test first_frame

# The first IN-GAME frame: New Game -> construct the world -> paint the tile world
# + player into a framebuffer and assert real pixels. Fails on a blank/clear-only
# frame (R3). Fails if _originals absent.
first-ingame-frame:
    cargo test -p gothic-game-xlat --test first_ingame_frame

# The native host headless loop: drive GameHost from real _originals with no
# display, assert a real non-blank frame + clean exit. Fails on a blank frame (R3).
native-smoke:
    cargo test -p gothic-linux --test headless_smoke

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
    just classify-canfail
    just catalog-canfail
    just numeric-shape
    just numeric-shape-canfail
    just symbols
    just symbols-canfail
    just java-typecheck
    just port-method-audit-check
    just port-method-audit-canfail
    python3 -m unittest discover -s tools/tests
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
