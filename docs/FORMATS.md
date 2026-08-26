# Original resource formats (Gothic 3: The Beginning, J2ME)

Status: **skeleton** — filled in during Phase 1 from the corpus. Every parser
lives in `crates/gothic-formats`, rejects malformed/truncated input without
panicking, and is tested against every unique blob.

The game is 2D (Graphics2D). A build's JAR carries:

## `.mid` — music
Standard MIDI. Playback via the host's MMAPI model (R9). No custom parser.

## numbered `.png` — sprites / tiles / UI
Standard PNG. Numbering (e.g. `100.png`, `3xx.png`, `s00.png`) is a slot scheme;
map slot → role in Phase 1. Model text glyphs separately (see `.lng`).

## `.mdl` — model / animation (custom, TO REVERSE)
Length-prefixed binary. Observed headers begin with a big-endian-looking size
word followed by structured byte streams (e.g. `100.mdl`: `00 00 0a 7f ...`;
`103.mdl`: `00 00 01 8e ...`). Hypotheses to test: sprite-animation frame lists,
tile/room layout, or entity descriptors. Reverse against multiple builds; declare
the schema in data, never inferred from the filename.

## `.lng` — localization (glyph-index tables, R11)
`<LANG>.MAIN.lng`, `<LANG>.QUESTS.lng`, `<LANG>.DIALOGUE_{INITRIA,KHORINIS,MISC}.lng`.
Text is **runs of glyph indices** into the build's bitmap font atlas — NOT a
character encoding. EN and RU tables are present across the corpus. Model a
`GlyphPage` per build that encodes and decodes and refuses unknown glyphs; pin
readings with external cross-language evidence, never a decode/re-encode bijection.

## extension-less packs (`a`, `c`, `d`, `f`, `ldf`, `mi`, `Name`) — TO REVERSE
Data blobs (level/map/sprite-atlas/index tables, likely). Note: `c`, `d` also
exist as `c.class`, `d.class` — the extension-less siblings are data, distinct
from the classes. Reverse in Phase 1; key identity on content hash (R10).

## Class files
`c.class` (~145 KB, the game), `HG.class` (~53 KB, the MIDlet), `a.class`
(~38 KB), small `b`/`d`/`RMSBackup`. Some builds bundle Nokia UI
(`DirectGraphics`, `FullCanvas`) + a `hellomoto` fullscreen helper — the
engine-adapter axis. Covered by Phase 2 (decompile + reviewed naming).
