# Original resource formats (Gothic 3: The Beginning, J2ME)

Status: **Phase 2 in progress.** `.lng`, the `c`/`ldf`/`mi`/`i` packs, the `a`
master-data pack, the `d` world pack, and the full `.mdl` body are decoded from
their consumers in the reviewed decompile (rulebook R10); only the 8-byte `f`
pack, which no code reads by name, remains a hypothesis. Every parser lives in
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

Header and **body** decoded, pinned by the consumer `c.load_model` (`c.c:(I)V`).
Header (big-endian, Java order):

```text
offset  size     field
0       u16 BE   lead        (0x0000 in every corpus blob)
2       u16 BE   element_ct  (primitive count; larger than, and NOT, part_count)
4       3 bytes  magic       (04 11 07 — constant across all 40 blobs)
7       u8       part_count  (01/02/04/06 observed; the loop bound in c.load_model)
8       …        body        (seven sections — see below)
```

`c.load_model` reads the header with `readInt()` (the `lead`+`element_ct`
words), the three magic bytes, then the `part_count` byte at offset 7 — what
Phase 1 called `sub_count`. `04 11 07` is a reliable signature (all 8 files × 5
builds). `part_count` is a genuine per-model count: the four files byte-identical
across all builds (`101/103/104/105.mdl`) carry `1`; the per-build files
(`100/102/106/107.mdl`) carry `2`/`4`, and the RU fork's rise to `6`.

**Body (decoded — `c.load_model`).** Seven sections in a fixed order; the parser
[`gothic_formats::mdl::Mdl`] reproduces the read sequence and decodes EOF-exact
against all 40 corpus blobs (including the recompiled RU fork):

```text
1 part_streams  : part_count × ( 17 × [u8 m][m*5 bytes] )     per-part anim streams
2 part_attach   : part_count × ( [u8 k][k*68 bytes] )         (68 = 17*4) attach rows
3 frame_meta    : [u8 frame_count][frame_count × 6 × i16]
4 blob_table    : [i32 count][count × ([u8 len][len bytes])]
5 int_matrices  : [u8 count][count × ([u8 rows][u8 cols][rows*cols × i32])]
6 trailing      : [u8 len][len bytes]
7 frame_content : [i32 reserved][frame_count × ([i32 reserved][i32 payload_len]
                    [i32 region_len][payload_len bytes][region_len bytes])]
```

Section 7 loops `frame_count` (section 3's count); each entry advances the stream
by exactly `12 + payload_len + region_len` bytes in every branch of
`c.load_model` — the branch only decides whether the payload is decoded as a PNG,
skipped, or shared with another sprite. The obfuscator collapses several distinct
`c.a/b/c` fields onto one letter, so the decompiler shows one field reused for
many types; only the **read sequence** (bytes consumed), not the field identity,
matters to the container and is what is decoded here.

Still unknown: the internal meaning of the 5-byte stream entries (section 1), the
68-byte attach rows (section 2), and the 6-short frame-meta tuples (section 3) —
these feed `c.render_model`'s paper-doll assembly and are a render-time concern.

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

### `d` — world / level pack (decoded)  → `gothic_formats::dpack::DPack`
97 550 bytes, byte-identical across all builds → language-independent. Opened as
resource `"d"` by `a.load_map`/`a.try_load_map` and parsed by class `a` (World).
Big-endian (Java order) throughout. Structure (proven EOF-exact on all 5 builds):

```text
9 header sections   each [i16 len][i16 count][len-2 record bytes]   (a.read_pack_header)
                    in order: c.a[30] c.r[7] c.c[5] c.e[17] c.p[14]
                              c.w[6] c.h[12] c.u[11] c.g[5]
[i16 reserved][i16 map_count]                                       (a.read_map_section)
map_count × ( [i16 section_len][section_len bytes] )               map directory
```

`a.read_pack_header` reads the nine global definition sections back to back —
each `len` frames `count + records` and re-opens `skip(len - 2)` past an
already-loaded table, so `len` is the authoritative size. The map directory is a
plain table of lengths: every non-target section is `skip(section_len)`-ed, and
the sections tile the file to the last byte (baseline `map_count = 144`).

Each **map body** opens with a **tile table** (`a.read_int_table` →
`a.read_packed_int_table`):

```text
[i16 dim0][i16 dim1][u8 plane_count]
plane_count × ( [i16 width][i16 height][u8 flag][u8 encoding]{data} )
```

`encoding` is a **closed set**: `0` = raw (`width*height` little-endian-in-pair
cells), `1` = RLE (a signed control byte: `-k` = `k` fill cells `0xFFFF`, `+k` =
`k` literal 2-byte cells); any other value is rejected (`a`'s `switch default`
throws). Each plane merges into one `height × width` `i32` grid at word offset
`16 * plane_index`, so plane 0 is the low half of each tile id and plane 1 the
high half. Every corpus map is `30 × 40`, 2 planes (plane 0 raw, plane 1 RLE).

**Still characterized-unknown:** the ten per-map placement tables after the tile
table inside a map body (entity/item/exit/trigger placement, read by `a.b`). Their
per-record field layouts are legible in `a.f/g/a/h/n/k/j`, but carry
conditional-width records; `DPack` frames the map body and decodes the tile table,
exposing the remainder via `MapSection::placement_bytes` rather than inventing a
schema (R10). The map directory's leading `reserved` short is read and discarded
by the game.

### `a` — master data (decoded)  → `gothic_formats::pack::MasterData`
~8 KB (8066 EN, 8074 RU). Opened as `"/a"` and read by `c.load_master_data`
(`c.b:()Z`) as three big-endian `i16`-count-prefixed short tables:

```text
[i16 n0][n0 × i16]                            sprite_meta  (-> c.b; 11 shorts/sprite)
[i16 menu_count]                              menus        (-> HG.menus, ragged)
  menu_count × ( [i16 row_len][row_len × i16] )
[i16 n2][n2 × i16]                            globals      (-> c.B)
```

Baseline: `n0 = 3003` (= 273 sprites × 11), `menu_count = 27`, `n2 = 256`. The
`0xFFFF` bytes the Phase-1 hypothesis flagged are `-1` short sentinels for unset
menu-item slots — not "null indices in a fixed-record table".

### `f` — build-constant config (hypothesis, no reachable consumer)
8 bytes, byte-identical across all builds: `00 03 00 62 02 0a 00 52` = four
big-endian u16 (`3, 98, 522, 82`). No class opens a resource named `f` (the only
literal resource opens are `/a`, `d`, `/i`, `/ldf`, `/mi`), so its consumer — if
any — is unreached and its semantics stay unknown. No parser (R10).

## Class files
`c.class` (the game), `HG.class` (the MIDlet), `a.class`, small `b`/`d`. Some
builds bundle Nokia UI classes (`DirectGraphics`, `FullCanvas`) — the
engine-adapter axis. Covered by Phase 2 (decompile + reviewed naming).
