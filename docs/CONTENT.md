# Content import model (`gothic-content`) — Phase 4a

`gothic-content` is the **faithful decode / preprocessing** half of Phase 4: it
imports one OFFICIAL build's JAR into typed, id-stable, content-addressed asset
arenas using the Phase-1 `gothic-formats` parsers. It invents **no** gameplay
data — the authored-definitions / game-balance half of Phase 4 is deferred until
Phases 2–3 supply game semantics.

The eventual shipped game loads a **baked** asset tree, not a JAR; this crate is
the inspection/preprocessing step that produces the arenas a bake will consume
(rulebook R6). The JAR is input, never a runtime dependency of the game.

## API

```rust
let db = gothic_content::ContentDatabase::import_jar(jar_bytes)?;
```

- reads the JAR **in-process** with the `zip` crate (never shells out);
- routes every member to its Phase-1 parser (see the graph below);
- returns typed arenas, or a typed `ImportError` on any malformed member —
  never a panic and never a coerced default (rulebook R10).

## Import graph

| member                     | parser                            | arena / field                         |
|----------------------------|-----------------------------------|---------------------------------------|
| `<LANG>.<FILE>.lng`        | `gothic_formats::lng`             | `strings[LngFile]` (slot count asserted) |
| `NNN.mdl`                  | `gothic_formats::mdl::MdlHeader`  | `models[ModelId]` (raw body kept whole) |
| `i` (packed atlas)         | `pack::ImagePack` → PNG decode    | `sprites[SpriteId]`                    |
| `NNN.png` (loose, numeric) | PNG decode                        | `sprites[SpriteId]`                    |
| `name.png` (loose, other)  | PNG decode                        | `named_images[name]` (splash/icon)    |
| `c`                        | `pack::Palette`                   | `palette` (`0xAARRGGBB`)              |
| `ldf`                      | `pack::LangDescriptor`            | declared language code                |
| `mi`                       | `pack::EventUrl`                  | `event_url` (RU build only)          |
| `a` / `d` / `f`            | *(Phase-1 hypotheses, undecoded)* | `raw_packs` (bytes kept whole)        |
| `*.class`, `META-INF/*`    | —                                 | ignored (code / archive metadata)     |
| `*.mid`, `*.amr`           | —                                 | ignored (host MMAPI media, R9)        |

### Ids (rulebook R10 — newtype every id, closed enums)

`SpriteId`/`StringId` are re-used from `gothic-formats`; `ModelId`, `PaletteId`,
`LngFile` (5-variant closed set) and `ContentLanguage` (4-variant closed set) are
defined here. A slot's identity is its numeric value, shared between the packed
and loose image sources — never the filename.

### The image-source dichotomy

A build ships **either** the packed `i` atlas **or** loose `NNN.png` slots, never
both (see `FORMATS.md`). Import selects on presence and **rejects** a build that
carries both (`ImportError::MixedImageSources`). Verified on real data: the
baseline is packed (158 slots), the Chinese `gothic3_zip` SKU is loose (159
slots). The non-numeric splash/icon PNGs (`icon`, `s00`, `s01`) are present in
every build and are kept out of the sprite arena in `named_images`.

### Language: declared vs. actual (rulebook R10/R11)

The `ldf` code and the `<LANG>.*.lng` filenames **lie** in three of the five
official builds. So the database records two things:

- `declared_language_code()` — the raw `ldf` code (`EN`/`RU`/`DE`), kept verbatim
  even when it is wrong;
- `content_language()` — the *reconciled* language from `builds.toml`, resolved by
  **content hash** (`sha256`) of the JAR against the five reviewed official
  payloads. An un-recognized payload yields `None`; we never guess.

### The string slot-count invariant (rulebook R11)

Every language ships the same slot count per file — `MAIN`=499, `QUESTS`=72,
`DIALOGUE_INITRIA`=260, `DIALOGUE_KHORINIS`=439, `DIALOGUE_MISC`=553 — so slot
`i` is the same concept across builds. Import asserts these counts; a table whose
count disagrees is a decode error, not data.

## Boundary note (resolved)

Decoded sprites are `gothic_canvas::Image` (the shared ARGB buffer), which lives
in the neutral `crates/gothic-canvas` crate. Both this production layer and the
transliteration device runtime (`gothic-me`) depend on `gothic-canvas`, so
production never depends on the `transliteration/` tree — the
`REPOSITORY_STRUCTURE.md` boundary holds. (Phase 4a shipped depending on
`gothic-me`; the `Image` type was relocated to `gothic-canvas` right after the
Phase-3 lane landed.)

## Gates

- `cargo test -p gothic-content` — synthetic routing/arena unit tests, each with a
  malformed-input negative control (rulebook R3), plus the corpus import test.
- The corpus import test reads `_originals/` at runtime, locates the official
  builds by `sha256`, and asserts exact arena counts and pinned decoded strings.
  It **fails loudly** if `_originals/` is absent (never skips) and was shown red
  by perturbing the baseline sprite count 158 → 159.
