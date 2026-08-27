# Class map — Gothic 3: The Beginning (J2ME), official corpus

Reviewed map of the obfuscated classes across the five official builds, produced
by `tools/corpus/classify.py` (parses `.class` bytes directly — no decompiler)
and cross-checked by hand. Regenerate the evidence with `just classify`; the
artifacts land in git-ignored `_reference/` (`class-inventory.json`,
`class-delta.json`, `builds.tsv`).

Identity is content hash, and correspondence is matched **on shape first, name
only as a fallback** (rulebook R10): the obfuscated single-letter names could in
principle be reassigned per build. In this corpus they are **not** — `a`/`b`/`c`/
`d`/`HG` denote the same roles in every official build (verified: method-shape
overlap on the name-matched pairs is 0.72–1.0, and `b` even matches by exact
shape). That stability is a gift to the transliteration.

## The classes (baseline `handygames_en_v10`)

| Obf. | Superclass | Implements | Fields | Methods | Provisional role |
| ---- | ---------- | ---------- | -----: | ------: | ---------------- |
| `HG` | `MIDlet` | `CommandListener`, `PlayerListener` | 89 | 101 | **Application shell / MIDlet**: lifecycle, `Display`, menus, MMAPI audio (`Manager`/`Player`), and **RMS save** (`RecordStore`). Named in the manifest `MIDlet-1: …,HG`. |
| `c` | `FullCanvas` (Nokia) | `Runnable` | 249 | 305 | **Main game canvas / renderer + gameplay loop** (the ~151 KB core). Drives `DirectGraphics`/`DirectUtils`, `Font`/`Graphics`/`Image`, and loads `.mdl`/`.png`/`.off` assets. |
| `a` | `Object` | — | 81 | 99 | **World / level data-pack loader + entity model** (~48 KB, no J2ME API calls). Reviewed (Phase 2/3): `a` parses the extension-less **`"d"` world pack**, NOT `.mdl` — the `.mdl` model reader is `c.load_model` (`c.c:(I)V`). See NAMING.md and FORMATS.md. |
| `b` | `Object` | `Runnable` | 8 | 5 | **Small worker** (Runnable thread body). Byte-shape identical across every official build. |
| `d` | `Thread` | — | 5 | 5 | **Background thread** (uses `Vector`); a loader/ticker worker. |

`RMSBackup.class` (named in some fan ports) does **not** exist in any official
build — save/load lives inside `HG` via `javax.microedition.rms.RecordStore`.

## Device-adapter classes (only in the German `gothic3_zip_*` builds)

The two `gothic3_zip` builds add **10** non-game classes so the same game runs on
non-Nokia handsets; they are **not** transliteration surface (the baseline
expects the runtime/platform to supply this behavior):

`com/nokia/mid/ui/{FullCanvas,DirectGraphics,DirectGraphicsImplemented,DirectUtils,DeviceControl}`,
`com/nokia/mid/sound/{Sound,SoundListener}`,
`com/alcatelonetouchx/CanvasPlus`,
`com/kimjunco/j2me/{ConvKeyCanvas,Convert_Keycode_Canvas}`.

## Code families and the transliteration surface

Three code families, grouped by identical game-class shape-set:

| Family | Builds | Lang | `c` superclass | CLDC | Notes |
| ------ | ------ | ---- | -------------- | ---- | ----- |
| **base** | `handygames_en_v10`, `pl_en_v10` | en | Nokia `FullCanvas` | 1.0 | Game bytecode **byte-identical** between the two; PL differs only in the 5 `EN.*.lng` files + manifest name. |
| **ru** | `gothic3_ru_v10` | ru | MIDP `GameCanvas` | 1.1 | Retargeted off the Nokia path; Playfon/Sket4er distribution (`mi` tracking URL). |
| **de** | `gothic3_zip_v10`, `gothic3_zip_v10a` | de | Nokia `FullCanvas` (+ bundled adapters) | 1.0 | Multi-device SKU with a raster PNG asset set; `v10a` differs from `v10` **only** by the `s00.png` splash. |

- **Transliteration surface = the baseline's 515 methods** across `a`/`b`/`c`/`d`/
  `HG` (`c` 305, `HG` 101, `a` 99, `b` 5, `d` 5). Device-adapter classes are out.
- **400 of those 515 method shapes are common to all five official builds** — the
  ~78 % stable core the modern engine can target with high confidence.

## Where the families diverge

- **base ↔ PL**: no code divergence at all (code-dice 1.000, all 515 methods
  byte-identical). PL is the base program with a revised English string table.
- **base ↔ RU**: same program (method-shape dice 0.77), but a genuine **fork** —
  `c` swaps `FullCanvas` → `GameCanvas`, CLDC 1.0 → 1.1, and virtually every
  method body is recompiled (code-dice 0.065; only 35/515 byte-identical). `c` is
  the most-diverged class (shape dice 0.72); `b` is unchanged.
- **base ↔ DE**: closer to base than RU (method-shape dice 0.84, code-dice 0.058)
  but carries +126 game methods and the 10 adapter classes.
