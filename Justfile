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

# Prove the complete canonical-field set is a bijection with original classfile
# identities (plus four reviewed call-local scratch erasures). Catches ghost fields.
field-identities:
    python3 tools/java/validate_field_identities.py --check

# R3: duplicate one original identity and omit another; both must be rejected.
field-identities-canfail:
    python3 tools/java/validate_field_identities.py --self-test

# --- Canonical named Java (java/src/main/java) --------------------------------

# Type-check the canonical named-Java reconstruction against the Java ME stubs.
java-typecheck:
    python3 tools/java/compile_named_java.py

# Compile the canonical classes and package a deterministic, stub-free JAR.
java-build:
    python3 tools/java/compile_named_java.py --jar target/java/gothic-java.jar

# Prove that every currently exact named body remains an alpha-renaming of the
# freshly regenerated obfuscated JADX AST. The two-sided set ratchet is the
# honest 122/515 burn-down; `named-java-ast-require-all` is the terminal gate.
named-java-ast-check:
    python3 tools/java/validate_named_ast.py

# Print the first structural/name divergence in every body not yet exact.
named-java-ast-report:
    python3 tools/java/validate_named_ast.py --report-different

# Terminal source-trust gate: intentionally red until all audited bodies are
# pure relabelings or bytecode corrections derive through one explicit owner.
named-java-ast-require-all:
    python3 tools/java/validate_named_ast.py --require-all

# R3: mutate an operator and a call target in the live AST evidence, and prove
# the exact-body set ratchet cannot lose a member silently.
named-java-ast-canfail:
    python3 tools/java/validate_named_ast.py --self-test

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

# The generic per-node crosswalk verifier (schema 2) adopted from the shared
# J2ME kit. Its four per-node teeth — exhaustive coverage, coarse-blanket
# rejection, operator-realization parity, literal/index parity — are the ones
# reconciled into the live gothic gate above. This runs its self-contained
# self-test over the bundled fixtures, proving every tooth can fail (R3).
crosswalk-selftest-check:
    python3 tools/ast/validate_crosswalk.py --self-test

# The per-body per-node burn-down: which reviewed bodies pass all four schema-2
# teeth (fine/migrated) vs still carry a coarse blanket, plus the decided/total
# node count. `crosswalk_migrated_body_count` in the manifest is the ratchet
# floor and may only rise; the strict teeth are FATAL for every body marked
# `crosswalk = "per-node"` and advisory for the rest, so `just check` stays
# green while the migration burns down.
port-method-audit-coverage:
    python3 tools/transliteration/validate_port_method_audit.py --coverage

# --- Runtime landmines (advisory; the second completion axis) -----------------
# These flag the recurring runtime-crash class the per-node crosswalk cannot see:
# an array indexed by a signed value that can be -1 (or 0xFFFF-as-i16) cast to
# usize -> usize::MAX -> out-of-bounds panic, left behind by a recorded collapse.
# Advisory: reports only, kept OUT of the hard `check` fail-path.

# Scan the transliteration crate for signed-index landmines not provably >= 0.
# Ratchet: a site is silenced only by an `// index-safe:` annotation or an entry
# in tools/index-safety/allowlist.toml; the tool prints the UN-silenced count.
index-safety:
    python3 tools/index-safety/index_safety.py

# Prove the scanner flags a seeded `def_e[i as usize]` landmine and that a guard,
# an annotation, and an allowlist entry each silence it (rulebook R3, advisory).
index-safety-canfail:
    python3 tools/index-safety/index_safety.py --self-test

# The recorded runtime-collapse ledger: no-op/unported collapses grouped by
# D##/G## finding, OPEN vs retired — the backlog of stale-sentinel landmines.
collapse-ledger:
    python3 tools/index-safety/collapse_ledger.py

collapse-ledger-canfail:
    python3 tools/index-safety/collapse_ledger.py --self-test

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

# Save persistence: a real save made in one GameHost survives dropping the host and is
# restored, byte-for-byte on the save wire, by a fresh host built from the same on-disk
# directory. Its R3 proven-red controls (a different/empty dir does NOT see the save; a
# corrupt file is rejected — R10) live in the same file. Fails if _originals absent.
save-persistence:
    cargo test -p gothic-linux --test save_persistence

# Audio: the sim's MMAPI sound ops reach real PCM on the host output graph. A known
# sound event (the menu song) driven through the REAL sound engine selects the correct
# MIDI track and its rendered samples are non-silent; R3 controls prove silence without
# the event and without the track bytes. Fails if _originals absent.
audio-gate:
    cargo test -p gothic-linux --test audio_engine

# Boot audio: the REAL boot actually PLAYS the menu music. Drives a GameHost boot
# through the sound-engine init + the "Activate sound?" default + the per-frame sound
# ticker pump, and asserts the menu song reaches AUDIBLE PCM on the live graph (with a
# pre-tick-silence R3 control). Catches "boots silent" the engine-only gate could not.
boot-audio-gate:
    cargo test -p gothic-linux --test boot_audio

# The native host headless loop: drive GameHost from real _originals with no
# display, assert a real non-blank frame + clean exit. Fails on a blank frame (R3).
native-smoke:
    cargo test -p gothic-linux --test headless_smoke

# --- Live Java ME frame oracle (Phase 3; heavy, run separately) --------------

# Capture FreeJ2ME-Plus (the original bytecode) and this port on the SAME routes,
# then compare the frames pixel-for-pixel. HEAVY: first run clones + builds the
# emulator (network, ~1 min) into git-ignored _temp, then drives both runtimes.
# Gothic 3 is pure 2D, so frames compare EXACTLY; a differing pixel is a real
# behavioural difference (see the compare tool's docstring + docs/ORACLE.md).
java-me-frames:
    tools/transliteration/capture_java_me_reference.sh --passes 2
    tools/transliteration/capture_port_frames.sh --passes 2
    python3 tools/transliteration/compare_java_me_frames.py --json _reference/java-me-captures/diff/report.json

# Compare the frames already captured, without re-running either runtime.
java-me-frames-check:
    python3 tools/transliteration/compare_java_me_frames.py --json _reference/java-me-captures/diff/report.json

# Record new per-label agreement after reviewing every diff image the run wrote.
java-me-frames-update:
    python3 tools/transliteration/compare_java_me_frames.py --update-ratchet

# Prove the frame oracle can fail (rulebook R3): the comparison + ratchet go red
# on a divergence and green only on a match (self-contained; no captures needed).
java-me-frames-canfail:
    python3 tools/transliteration/compare_java_me_frames.py --self-test

# Finite behavioral-oracle inventory: exact differential-frame checkpoints plus
# executable substitutes for known high-risk surfaces not yet frame-deterministic.
oracle-coverage:
    python3 tools/transliteration/validate_oracle_coverage.py --check

# Terminal frame-oracle gate; intentionally red until all declared checkpoints
# have original-vs-port frame routes.
oracle-coverage-require-all:
    python3 tools/transliteration/validate_oracle_coverage.py --require-all

# R3: missing route shots and missing substitute regressions must be detected.
oracle-coverage-canfail:
    python3 tools/transliteration/validate_oracle_coverage.py --self-test

# --- Play (native windowed host) ---------------------------------------------

# Play the game in a window (native host). scale = integer pixel scale.
# The JAR defaults to the _originals baseline when --jar is omitted.
play scale="3":
    cargo run -p gothic-linux --release -- --scale {{scale}}

# Play, jumping straight into a New Game (the walkable world).
play-ingame scale="3":
    cargo run -p gothic-linux --release -- --scene ingame --scale {{scale}}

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
    just field-identities
    just field-identities-canfail
    just java-typecheck
    just named-java-ast-check
    just named-java-ast-canfail
    just port-method-audit-check
    just port-method-audit-canfail
    just crosswalk-selftest-check
    just java-me-frames-canfail
    just oracle-coverage
    just oracle-coverage-canfail
    python3 -m unittest discover -s tools/tests
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    cargo test --workspace
