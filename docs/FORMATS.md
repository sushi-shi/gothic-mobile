# Original resource formats (Gothic 3: The Beginning, J2ME)

Status: **Phase 1 in progress.** `.lng`, the `c`/`ldf`/`mi`/`i` packs are fully
decoded; `.mdl` has a confident header and a characterized (not yet decoded)
body; `a`/`d`/`f` are characterized as hypotheses. Every parser lives in
`crates/gothic-formats`, rejects malformed/truncated input with a typed error
without panicking, and is exercised against every applicable unique blob by the
`corpus_acceptance` test (rulebook R1/R2/R3).

The game is 2D (Graphics2D). A build's JAR carries `.mid` music, numbered
`.png` sprites, custom `.mdl` models, `.lng` string tables, and extension-less
data packs. All multi-byte fields below are stated with their endianness — the
formats mix orders (see each section).

## Corpus scope

Only the **official** `[[payload]]` builds in `builds.toml` were reversed:
`handygames_en_v10` (baseline), `gothic3_ru_v10`, `gothic3_zip_v10` /
`gothic3_zip_v10a` (inside `…_EN_v10(2).zip`), and `pl_en_v10`. The `[[archived]]`
fan mods were ignored.

### Language classification (declared vs. actual)

The `ldf` pack (below) is the **authoritative** per-build language key. The
`<LANG>.*.lng` *filenames* are unreliable and, in two builds, wrong — semantics
must come from data, never the filename (rulebook R10):

| build              | `ldf` code | `.lng` filenames | actual text  | `.lng` flag |
|--------------------|-----------|------------------|--------------|-------------|
| handygames_en_v10  | `EN`      | `EN.*`           | English      | 0 (Latin-1) |
| gothic3_ru_v10     | `RU`      | `RU.*`           | Russian      | 2 (UTF-8)   |
| pl_en_v10          | `EN`      | `EN.*`           | **Polish**   | 2 (UTF-8)   |
| gothic3_zip_v10(a) | `DE`      | `DE.*`           | **Chinese**  | 2 (UTF-8)   |

## `.mid` — music
Standard MIDI. Playback via the host's MMAPI model (R9). No custom parser.

## numbered `.png` — sprites / tiles / UI
Standard PNG. Slot numbering (`NNN.png`, `s00.png`) maps to a role. The builds
that ship loose `NNN.png` files (`gothic3_zip_v10(a)`) are exactly the ones with
no `i` pack — `i` is the *packed* form of those same slots (see below).

## `.lng` — localization string tables  → `gothic_formats::lng`

**Not glyph indices.** Despite the project's early hypothesis, the bytes are a
plain **string table of encoded text**. Decisive evidence: flag-0 tables contain
lone high bytes that are invalid UTF-8 lead bytes but valid Latin-1
(`0xA9` = `©` in `"Gothic © 2007 by Pluto 13 GmbH"`, `0xEA` = `ê` in
`"raison d'être"`), while flag-2 tables are 100% valid multibyte UTF-8. The
codepoint→bitmap-glyph mapping (rulebook R11) is a **render-time font-atlas**
concern, not part of this container.

Layout (**little-endian** throughout — the writer was not Java `DataOutput`):

```text
offset  size          field
0       u16 LE        file_size    (equals the blob length; validated)
2       u8            encoding     (0 = Latin-1/ISO-8859-1, 2 = UTF-8; closed set)
3       u16 LE        count        (number of string slots)
5       count×u16 LE  offsets      (see below)
5+2n    u16 LE        pool_marker  (equals file_size − 2; redundant, validated)
7+2n    …             string pool  (encoded text, concatenated, NO delimiters)
```

Slot `i` = `data[offsets[i] + 2 .. offsets[i+1] + 2]`; the last slot ends at
`file_size`. `offsets[0]` always equals the end of the offset table, so the
`+2` skips the two-byte `pool_marker`. The `+2` shift was pinned by UTF-8
validity (the only shift under which every Cyrillic table stays byte-valid), not
by a decode↔re-encode self-test.

**Cross-language identity (external evidence, R11).** Every language ships the
*same slot count* per file — `MAIN`=499, `QUESTS`=72, `DIALOGUE_INITRIA`=260,
`DIALOGUE_KHORINIS`=439, `DIALOGUE_MISC`=553 — so slot `i` is the same concept in
every build. `MAIN[0]` = EN `"Admiral's lucky charm"` = RU
`"Счастливый талисман адмирала"` = PL `"Szczęśliwe zaklęcie admirała"`. Reading a
slot against the English build pins its meaning.

Open: the exact charset of flag-0 tables is *Latin-1* here because the corpus
only uses bytes ≥ `0xA0` (`© à é ê`), where Latin-1 and CP1252 agree; a build
using `0x80–0x9F` would need re-checking against CP1252.

## `.mdl` — model / animation (2D vector)  → `gothic_formats::mdl`

Header decoded; record body characterized but **not** decoded (no speculative
schema, R10). Header (big-endian, Java order):

```text
offset  size     field
0       u16 BE   lead        (0x0000 in every corpus blob)
2       u16 BE   element_ct  (primitive count; scales with size, never == size)
4       3 bytes  magic       (04 11 07 — constant across all 40 blobs)
7       u8       sub_count   (01/02/04/06 observed)
8       …        body        (record stream — see below)
```

`04 11 07` is a reliable signature (all 8 files × 5 builds). `sub_count`
co-varies with the model and language: the four files byte-identical across all
builds (`101/103/104/105.mdl`) carry `sub_count = 1`; the per-build files
(`100/102/106/107.mdl`, larger in RU) carry `2`/`4`/`6` — consistent with a
frame/part count.

**Body (hypothesis).** A stream of small records: short control bytes interleaved
with runs of signed bytes that ascend then descend around zero (e.g. `+7,+8,+9`
then `−13,−14,−15`), reading as grouped vertex/index runs of a 2D outline or
skeletal animation. The record grammar is unresolved; `MdlHeader::body()` exposes
the raw bytes for a later pass.

## Extension-less packs  → `gothic_formats::pack`

Siblings of `c.class`/`d.class` but *data*, not classes. `c`, `d`, `f` are
byte-identical across all builds; `ldf` differs only in its language code.

### `i` — packed sprite atlas (decoded)  `ImagePack`
Present in the builds that do **not** ship loose PNGs. Big-endian:

```text
[u16 BE field0]                 unknown/reserved (== first image's length in baseline)
[u16 BE count]
[count × u16 BE slot_id]        directory (ascending slot ids)
count records:
  [u16 BE slot_id]              repeats the directory id (self-check)
  [u16 BE png_len]
  [u16 BE flags]                always 0 in corpus
  [png_len bytes]               a complete PNG
[u16 BE 0x7FFF][u16 0][u16 0]   terminator sentinel
```

Baseline `i` holds 158 PNGs (slots `0..7, 100, 101, …857`) matching the loose
`NNN.png` naming; RU `i` holds 256.

### `c` — colour palette (decoded)  `Palette`
`[u32 BE count][count × u32 BE color]`; `4 + count*4` == file length. 30 entries.
Colours are `0x00RRGGBB` (opaque); a few carry `0xFF`/`0x80` in the high byte as
a flag. Byte-identical across all builds.

### `ldf` — language descriptor (decoded)  `LangDescriptor`
`[u8 version=1][u8 code_count=1][ per code: u8 len, len ASCII bytes, u8 0x00 ]`.
Baseline: `01 01 02 "EN" 00`. The authoritative build language key (see the
classification table above).

### `mi` — carrier analytics URL (decoded)  `EventUrl`
RU build only. `[u16 BE length][ASCII url]`, e.g.
`http://wapg.playfon.ru/event.php?v=277&d=7977004` — a carrier event ping.

### `d` — build-constant blob (hypothesis, not decoded)
97 550 bytes, byte-identical across all builds → language-independent. Header
`0f 77 00 61 …`. Likely the world/level or master sprite-descriptor table. No
parser yet.

### `a` — fixed-record table (hypothesis, not decoded)
~8 KB (8066 EN, 8074 RU). A table of fixed-size records dense with `0xFFFF`
sentinels (null indices) and small incrementing ids. No parser yet.

### `f` — build-constant config (hypothesis, not decoded)
8 bytes, byte-identical across all builds: `00 03 00 62 02 0a 00 52` = four
big-endian u16 (`3, 98, 522, 82`). Semantics unknown. No parser yet.

## Class files
`c.class` (the game), `HG.class` (the MIDlet), `a.class`, small `b`/`d`. Some
builds bundle Nokia UI classes (`DirectGraphics`, `FullCanvas`) — the
engine-adapter axis. Covered by Phase 2 (decompile + reviewed naming).
