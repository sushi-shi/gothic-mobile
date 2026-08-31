# Canonical named-Java reconstruction

This directory is the reviewed, human-readable, compilable de-obfuscation of
the `handygames_en_v10` baseline — the "named Java as the reviewed behavioral
specification" the mission names. Someone who wants to investigate the original
game's source reads THIS, not the decompiler output.

```text
java/
  src/main/java/defpackage/   the canonical named application source (grows incrementally)
  api-stubs/                  compile-time Java ME / Nokia UI API declarations
  reconstruction/             builds.toml, symbols.toml — provenance and naming ledgers
```

Rules of the tree:

- **The bytecode is the authority.** Every recovered body is drafted from the
  jadx/CFR decompiles in `_reference/decompiled/` but verified against
  `javap` of the baseline classes; where a decompiler is wrong or an
  obfuscation collision misleads, the source follows the bytecode and says so.
- **One name per member.** Identifiers come verbatim (snake_case) from
  `java/reconstruction/symbols.toml`, the reviewed naming authority — the
  ledger, this Java, and the Rust transliteration share one name per
  `(obf, descriptor)` pair. Members the ledger has not yet reviewed carry
  behavioral names marked low-confidence in their javadoc.
- **Incremental, honestly marked.** Classes grow as bodies are recovered;
  a declared member whose body is still pending throws
  `UnsupportedOperationException("NOT YET RECOVERED: <obf id>")` so nothing
  reads as recovered that is not.
- **Hash-locked where crosswalked.** Bodies reviewed by the AST crosswalk
  (`just port-method-audit-check`) have their javac AST locked in
  `transliteration/audits/method-audit.toml`; editing them re-opens the review.
- **Relabeling is checked independently.** `just named-java-ast-check`
  regenerates JADX from the hash-verified baseline, pairs each body by its real
  `(class, method, descriptor)`, and compares the obfuscated and named javac
  ASTs under binding-aware alpha-renaming. Its two-sided exact-body set lives in
  `reconstruction/named-ast.toml`: currently 122/505 audited bodies are pure
  relabelings and 383 contain structural changes. `just
  named-java-ast-report` is that explicit burn-down; `just
  named-java-ast-require-all` is the intentionally-red terminal gate. A
  bytecode correction is not falsely called a relabeling—it must eventually be
  represented as one explicit derived correction shared by both views.

```sh
just java-typecheck   # compile the whole tree against the API stubs
just java-build       # package target/java/gothic-java.jar (stub-free)
just named-java-ast-check   # preserve every currently exact relabeling
just named-java-ast-report  # list all non-identical bodies
```

The stubs declare the MIDP/LCDUI/RMS/MMAPI/Nokia-UI types a phone supplies at
runtime; they are compiled on a separate class path and never packaged.
