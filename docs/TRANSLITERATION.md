# Java-to-Rust transliteration contract

The strict transliteration (`transliteration/crates/gothic-game-xlat`) exists to
be **provably the same program**, not good Rust. It is the executable spec the
idiomatic engine is validated against. Do not refactor it. Every rule below
exists because breaking it silently changes behavior.

## Layers

| Layer | Crate | Style |
| --- | --- | --- |
| Game classes | `gothic-game-xlat` | Transliteration; this document |
| Device runtime | `gothic-me` | Idiomatic Rust implementing Java ME contracts (Graphics2D, Image, Player/MMAPI, RMS, Canvas, Nokia DirectGraphics where a lineage needs it) |
| Java primitives | `gothic-jvm` | Idiomatic Rust implementing JVM semantics |
| Host | `gothic-linux` | Idiomatic Rust |

Only `gothic-game-xlat` is transliterated.

## The single most important rule (R8)

Java promotes `byte`/`short` to `int` before arithmetic; a cast back is a
narrowing of the `int` result. Every `(byte)(...)` / `(short)(...)` site widens
first: `as i32` first, `as i8`/`as i16` last, always. Writing `x + 1` on an `i8`
is wrong twice (debug panic at 127; release wrap at the wrong width).

## Primitive mapping

`boolean→bool`, `byte→i8` (`byte[]→Vec<i8>`, **not** `Vec<u8>` — glyph/sprite
comparisons hit negative sentinels), `short→i16`, `int→i32`, `long→i64`,
`float→f32`, `double→f64`, reference→`Option<Handle>`, `null→None`,
`T[]→Vec<T>` (fixed length; never `push` unless Java does).

## Arithmetic

- `+ - *` → `wrapping_add/sub/mul`. Never bare operators on integers.
- `/ %` → `java_div` / `java_rem` helpers (`i32::MIN / -1` wraps in Java, panics
  in Rust).
- `<< >>` → `wrapping_shl/shr` (Java masks the count); `>>>` → `((x as u32) >> (n
  & 31)) as i32`.
- Preserve float parenthesisation exactly (IEEE addition is not associative).
- **Check the bytecode before believing a decompiled numeric expression** — a
  decompiled `int/int` fed to a float may be per-operand widened in the bytecode.
  `tools/java/validate_numeric_shape.py` compares recovered opcodes to the class
  files; run it before transliterating a method.

## Statics and ownership (R4)

Java statics become fields on one `Game` struct; methods become **free
functions** `fn f(g: &mut Game)`, not `impl Game` methods. A Java static has one
persistent Rust owner; screens/HUD/host borrow or derive a frame-local view —
never a second stored copy. Consult the ownership ledger before porting a class;
do not invent a field's home.

## Exceptions

`gothic_jvm::JavaError`. A method the original wraps in `try/catch` returns
`Result<_, JavaError>` and the call site does what the catch did. A method the
original does not guard may panic (faithful — the MIDlet would have died too).
Getting this wrong in either direction changes control flow.

## Preserved defects

Recovered bugs are transliterated faithfully, each with a comment naming the
source class/line. A reviewer who "fixes" one has broken the port. Shipped
behavior changes live in the modern engine (data or a cleared config flag),
never here.

## Verification

A class is done when its behavior assertions pass, its fields match the reference
trace, and every deviation is recorded — not when it compiles. Compilation is not
equivalence. The reference trace comes from a JVM/emulator capture (FreeJ2ME-Plus)
and/or the reviewed decompiled Java (open decision #4).

## The AST-crosswalk method audit

There are two independent Java-side questions. `just named-java-ast-check`
asks whether the readable Java is the same javac AST as the freshly decompiled
obfuscated body modulo class/member/local relabeling and import qualification.
Its two-sided set ratchet currently proves 122/515 audited bodies exact and
keeps the 393 structurally changed bodies visible through `just
named-java-ast-report`; `just named-java-ast-require-all` is the terminal,
currently-red source-trust gate. This check catches a wrong call target as well
as an operator/literal/control-flow edit. It does not promote JADX above the
bytecode: a real decompiler correction must be modeled explicitly and derived
into both named and obfuscated views before it can count as an exact relabeling.

Every reviewed transliterated body is locked three ways by
`just port-method-audit-check` (manifest:
`transliteration/audits/method-audit.toml`):

1. the baseline **bytecode** body — the exact Code-attribute sha256, read
   straight from the verified `_originals` payload (the authority);
2. **javac's AST** of the canonical named-Java reconstruction
   (`java/src/main/java/defpackage/` — see `java/README.md`); and
3. **syn's AST** of every participating Rust function
   (`transliteration/tools/j2me-ast-audit`).

A `semantic_status = "crosswalked"` body must pair EVERY executable javac node
with syn nodes under shared semantic operations; every one-sided node is a
categorized `adaptation` with a written reason. A changed operator, cast,
literal, branch, loop, call, or exception boundary on either side invalidates
the hash and the gate goes red until the review is redone. The point is
exhaustiveness: a node that nobody explicitly decided about cannot exist.
`just port-method-audit-pending` lists what remains;
`just port-rust-function-audit` inventories candidate functions from the
reverse direction; every bug the crosswalk surfaces is logged durably in
`docs/CROSSWALK_FINDINGS.md`.

The canonical named Java is itself a first-class deliverable: a reviewed,
readable, compilable de-obfuscation of the original game (names verbatim from
`java/reconstruction/symbols.toml`), grown incrementally with the crosswalk —
the bytecode stays the authority wherever the decompiles disagree.
