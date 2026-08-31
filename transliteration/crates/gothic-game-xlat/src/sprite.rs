//! `c` (GameCanvas) — the sprite ATLAS subsystem: opening the packed `/i` index
//! (`init_sprite_atlas`), streaming one sprite's PNG out of it
//! (`read_packed_sprite`), decoding it into a device `Image` and building its
//! frame-region table (`load_sprite_frame`), and blitting one frame
//! (`draw_sprite_frame`).
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `c` (jadx/cfr `c.java`).
//!
//! ## The `/i` packed atlas
//! `init_sprite_atlas` (`c.S`) opens `/i`, sizes the shared decode buffer
//! `image_read_buffer` from its header, and flags every sprite whose page id is
//! present (bit 4 of `sprite_meta[i*11+9]`). `load_sprite_frame` (`c.c:(II)Z`)
//! then lazily pulls a page: `read_packed_sprite` (`c.b:(II)Z`) forward-seeks the
//! `/i` cursor to the page's record and copies its PNG into `image_read_buffer`,
//! and `Image.createImage(image_read_buffer, 0, image_read_len)` decodes it. The
//! frame-region table comes from a `.off` resource, or is synthesized as a
//! `cols×rows` grid. The `/i` byte layout is the same one the independent
//! `gothic_formats::pack::ImagePack` parser reads — that parser is the oracle
//! this loader is cross-checked against (tests/sprite_oracle.rs).

use gothic_jvm::{ishr, java_div, JavaError};

use gothic_me::graphics::{Graphics, TOP_LEFT};

use crate::game::Game;
use crate::jio::ByteSource;

/// The number of sprite slots the atlas tables are sized to (`c.S` allocates
/// `new short[273][]` / `new Image[273][]`). Each slot owns 11 shorts in
/// `sprite_meta`.
const SPRITE_SLOTS: usize = 273;

/// `sprite_meta[i*11 + k]` — the widened (`short -> i32`, R8) meta field `k` of
/// sprite `i`. Field roles: 0 width, 1 height, 2 frame count, 3 page/file id,
/// 4 model id, 5 cols, 6 rows, 7 anchor-x mode, 8 anchor-y mode, 9 flags, 10
/// alias.
#[inline]
fn meta(g: &Game, i: i32, k: i32) -> i32 {
    g.canvas.sprite_meta[(i.wrapping_mul(11).wrapping_add(k)) as usize] as i32
}

/// Store `v as i16` into `sprite_meta[i*11 + k]`.
#[inline]
fn set_meta(g: &mut Game, i: i32, k: i32, v: i32) {
    g.canvas.sprite_meta[(i.wrapping_mul(11).wrapping_add(k)) as usize] = v as i16;
}

/// `c.S:()V` — `init_sprite_atlas`. Reset the model-id column, allocate the
/// per-sprite region/image/request tables, open the packed `/i` index and size
/// the shared decode buffer from its header, then flag (`|= 4`) every sprite
/// whose page id appears in the index. Finally mark the persistent sprites
/// (`flags & 2`) for preload and schedule them. `f179b` (the scaled-variant
/// table) is empty in the 2D build, so a model id resolves to a single frame.
///
/// Numeric shape `[imul,iadd,iinc, imul,iadd, imul,iadd,ior,i2s, iinc,iinc,
/// imul,iadd,iand, imul,iadd,idiv,iadd, iinc,iinc]` (index math + the `|= 4`
/// narrow; the preload-bound `idiv` is over the empty `f179b`, never reached with
/// real data).
pub fn init_sprite_atlas(g: &mut Game) {
    // for (i2 = 0; i2 < 273; i2++) f175b[(i2*11)+4] = -1;
    let mut i2 = 0i32;
    while i2 < SPRITE_SLOTS as i32 {
        set_meta(g, i2, 4, -1);
        i2 = i2.wrapping_add(1);
    }
    g.canvas.sprite_regions = vec![None; SPRITE_SLOTS]; // f176c = new short[273][]
    g.canvas.sprite_frames = vec![None; SPRITE_SLOTS]; // f177a = new Image[273][]
    g.canvas.sprite_load_flags = vec![0i32; SPRITE_SLOTS]; // f178j = new int[273]
    g.canvas.image_read_buffer = Vec::new(); // f181g = null
    g.canvas.last_loaded_sprite = -1; // U = -1

    // try { open /i, size the decode buffer, flag present pages } catch { fallback }
    let opened: Result<(), JavaError> = (|g: &mut Game| {
        // f182a = new DataInputStream(getResourceAsStream("/i"))
        let bytes = match g.shell.resources.get("/i") {
            Some(b) => b.clone(),
            None => return Err(JavaError::NullPointer), // null stream -> NPE on read
        };
        let mut stream = ByteSource::new(bytes);
        // f181g = new byte[readShort()]
        let buf_len = stream.read_short()? as i32;
        if buf_len < 0 {
            return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
        }
        g.canvas.image_read_buffer = vec![0i8; buf_len as usize];
        if g.canvas.image_read_buffer.is_empty() {
            // `Vec::new()` represents Java null. Keep an allocated byte[0]
            // distinguishable without changing the field's non-null Vec shape.
            g.canvas.image_read_buffer.reserve_exact(1);
        }
        // short s2 = readShort(); for (i3=0; i3<s2; i3++) flag matching sprites
        let s2 = stream.read_short()? as i32;
        let mut i3 = 0i32;
        while i3 < s2 {
            let s3 = stream.read_short()? as i32; // directory page id
            let mut i4 = 0i32;
            while i4 < SPRITE_SLOTS as i32 {
                if s3 == meta(g, i4, 3) {
                    // f175b[(i4*11)+9] |= 4
                    let cur = meta(g, i4, 9);
                    set_meta(g, i4, 9, cur | 4);
                }
                i4 = i4.wrapping_add(1);
            }
            i3 = i3.wrapping_add(1);
        }
        // The directory is now consumed; leave the cursor at the records for the
        // lazy loads to seek from (read_packed_sprite re-seeks as needed).
        g.canvas.sprite_index_stream = Some(stream);
        Ok(())
    })(g);
    if opened.is_err() {
        // catch (Exception) { f181g = new byte[32767]; }
        g.canvas.image_read_buffer = vec![0i8; 32767];
        g.canvas.sprite_index_stream = None;
    }

    // Preload pass: for each persistent sprite (flags & 2) mark its frames for
    // the loading-screen scheduler. `f179b` is empty, so the frame bound is 1.
    let mut i6 = 0i32;
    while i6 < SPRITE_SLOTS as i32 {
        if (meta(g, i6, 9) & 2) != 0 {
            let s4 = meta(g, i6, 4); // model id (short)
            let bound = frame_bound(s4);
            let mut i7 = 0i32;
            while i7 < bound {
                mark_sprite_request(g, i6, i7); // g(i6, i7)
                i7 = i7.wrapping_add(1);
            }
        }
        i6 = i6.wrapping_add(1);
    }
    load_flagged_sprites(g, true, 0, 75); // a(true, 0, 75)
                                          // load_flagged_sprites closes/nulls the index itself, so retail's following
                                          // redundant close/null leaves the same None owner. System.gc() is a host no-op.
}

/// The number of frames a model id resolves to. `f179b` (the scaled-variant
/// table `c.b:[[[I`) is empty in the 2D build, so any non `-1` model id would
/// index out of bounds exactly as the original — reached only if the data ever
/// carries one, which it does not for the flagged sprites.
#[inline]
fn frame_bound(model_id: i32) -> i32 {
    if model_id == -1 {
        1
    } else {
        // 1 + (f179b[s4][1].length / f179b[s4][0].length) — f179b is empty, so
        // this is the faithful AIOOBE the original would raise.
        panic!("boundary: scaled-variant model frames (f179b) not modeled in the 2D build")
    }
}

/// `c.g:(II)V` — `mark_sprite_request`. Set the load-request bit for sprite `i2`
/// frame `i3` in `sprite_load_flags` (`f178j`). Bit 0 requests the sprite; bit
/// `1 + i3` requests frame `i3` (only for `i3 < 15`). The guard `i2 >= 0 || i2 <
/// 273` is the original's (an always-true `||`, a preserved defect).
pub(crate) fn mark_sprite_request(g: &mut Game, i2: i32, i3: i32) {
    if i2 >= 0 || i2 < SPRITE_SLOTS as i32 {
        let idx = i2 as usize;
        g.canvas.sprite_load_flags[idx] |= 1;
        if i3 < 15 {
            g.canvas.sprite_load_flags[idx] |= 1i32.wrapping_shl((1 + i3) as u32);
        }
    }
}

/// `c.a:(ZII)V` — `load_flagged_sprites`. The staged sprite load: compact + sort
/// the requests ([`schedule_preloads`]), ensure the `/i` index is open (`c.h`),
/// load every flagged frame of every requested sprite in page order
/// ([`load_sprite_frame`], `c.c(II)Z`) — stepping the load bar across
/// `[from, to)` when `bl` — then close the index (`c.N`) and clear every
/// request flag. Retires the `build_render_progress` no-op collapse: the live
/// build now loads the marked pages exactly as retail does, which is what lets
/// the tile/entity painters keep retail's `a[s][n4]` crash surface (G-13).
pub fn load_flagged_sprites(g: &mut Game, bl: bool, from: i32, to: i32) {
    let count = schedule_preloads(g); // the compaction + page-order sort (n7)
    ensure_sprite_index_open(g); // c.h()
    let mut done = 0i32; // n8
    for i in 0..count {
        let packed = g.canvas.sprite_load_flags[i as usize]; // j[n5]
        let page = ishr(packed & (-65536), 16); // (j[n5] & 0xFFFF0000) >> 16
        if bl {
            // b.f96a = (n2 - n) * n8 / n7 + n;
            g.level_load_task.progress_percent =
                java_div(to.wrapping_sub(from).wrapping_mul(done), count)
                    .expect("count > 0 inside the loop")
                    .wrapping_add(from);
        }
        for bit in 0..15 {
            // if ((j[n5] & 1 << 1 + n3) == 0) continue; c.c(n4, n3);
            if packed & 1i32.wrapping_shl((1 + bit) as u32) == 0 {
                continue;
            }
            load_sprite_frame(g, page, bit);
        }
        done = done.wrapping_add(1);
    }
    close_sprite_index(g); // c.N()
    for i in 0..SPRITE_SLOTS {
        g.canvas.sprite_load_flags[i] = 0;
    }
}

/// `c.h:()V` — ensure the `/i` sprite index is open: a no-op when the stream
/// exists, else the reopen (`c.u`).
pub(crate) fn ensure_sprite_index_open(g: &mut Game) {
    if g.canvas.sprite_index_stream.is_some() {
        return;
    }
    reopen_sprite_index(g);
}

/// `c.N:()V` — close the `/i` sprite index and null the handle (the close
/// failure is swallowed; the finally always nulls).
pub(crate) fn close_sprite_index(g: &mut Game) {
    g.canvas.sprite_index_stream = None;
}

/// The compaction + page-order insertion sort half of `c.a:(ZII)V`: compact the
/// requested sprites (`sprite_load_flags & 1`) to the front, packing each sprite
/// id into the high 16 bits, then sort the run by page id (`sprite_meta` field 3)
/// so the loader fetches pages in stream order. Returns the run length (`n7`).
fn schedule_preloads(g: &mut Game) -> i32 {
    let flags = &mut g.canvas.sprite_load_flags;
    let mut i4 = 0i32;
    let mut i6 = 0i32;
    while i6 < SPRITE_SLOTS as i32 {
        if (flags[i6 as usize] & 1) != 0 {
            // f178j[i6] &= 65535; f178j[i6] |= (((short)i6) << 16) & -65536;
            flags[i6 as usize] &= 65535;
            flags[i6 as usize] |= (i6.wrapping_shl(16)) & (-65536);
            // f178j[i4++] = f178j[i6];
            flags[i4 as usize] = flags[i6 as usize];
            i4 = i4.wrapping_add(1);
        }
        i6 = i6.wrapping_add(1);
    }
    // Insertion sort of the compacted [0, i4) run by the page id in the high word.
    let meta_snapshot = g.canvas.sprite_meta.clone();
    let page_of = |packed: i32| -> i32 {
        let id = ishr(packed & (-65536), 16) as i16 as i32; // (short)((v & -65536) >> 16)
        meta_snapshot[(id.wrapping_mul(11).wrapping_add(3)) as usize] as i32
    };
    let flags = &mut g.canvas.sprite_load_flags;
    let mut i10 = 1i32;
    while i10 != 0 {
        if i10 == 0 {
            i10 = i10.wrapping_add(1);
        } else {
            if i10 >= i4 {
                break;
            }
            if page_of(flags[i10 as usize]) < page_of(flags[(i10 - 1) as usize]) {
                flags.swap(i10 as usize, (i10 - 1) as usize);
                i10 = i10.wrapping_sub(1);
            } else {
                i10 = i10.wrapping_add(1);
            }
        }
    }
    i4
}

/// `c.n:(I)Z` — `load_png_asset`. Stage a large one-off PNG and its optional
/// `.off` payload in `loose_png_bytes`/`loose_off_bytes`. Prefer the packed
/// `/i` record; otherwise read `/NNN.png` and `/NNN.off` resources. The first
/// `.off` byte is its frame count and is deliberately discarded. A failure
/// clears both scratches but returns whether the PNG had already loaded.
pub(crate) fn load_png_asset(g: &mut Game, asset_id: i32) -> bool {
    g.canvas.loose_png_bytes = Vec::new();
    g.canvas.loose_off_bytes = Vec::new();
    // System.gc() — host no-op.
    if read_packed_sprite(g, -1, asset_id) {
        return true;
    }

    let base = loose_asset_base_path(asset_id);
    let mut loaded = false;
    let result: Result<Option<bool>, JavaError> = (|g: &mut Game| {
        let png_bytes = match g.shell.resources.get(&(base.clone() + ".png")) {
            Some(bytes) => bytes.clone(),
            None => return Ok(Some(false)),
        };
        let mut stream = ByteSource::new(png_bytes);
        let png_len = stream.buf.len() - stream.pos;
        let mut png = vec![0i8; png_len];
        if png.is_empty() {
            png.reserve_exact(1);
        }
        stream.read(&mut png, 0, png_len);
        g.canvas.loose_png_bytes = png;
        loaded = true;

        let off_bytes = match g.shell.resources.get(&(base + ".off")) {
            Some(bytes) => bytes.clone(),
            None => return Ok(Some(true)),
        };
        let mut stream = ByteSource::new(off_bytes);
        stream.read_i8()?; // discard frame count
        let off_len = stream.buf.len() - stream.pos;
        let mut off = vec![0i8; off_len];
        if off.is_empty() {
            off.reserve_exact(1);
        }
        stream.read(&mut off, 0, off_len);
        g.canvas.loose_off_bytes = off;
        Ok(None)
    })(g);

    if result.is_err() {
        g.canvas.loose_png_bytes = Vec::new();
        g.canvas.loose_off_bytes = Vec::new();
        // System.gc() — host no-op.
    }
    match result {
        Ok(Some(value)) => value,
        _ => loaded,
    }
}

/// Build the original `/NNN` zero-padded base resource path.
fn loose_asset_base_path(asset_id: i32) -> String {
    let mut path = if asset_id < 10 {
        "/0".to_string()
    } else {
        "/".to_string()
    };
    if asset_id < 100 {
        path.push('0');
    }
    path.push_str(&asset_id.to_string());
    path
}

/// `c.b:(II)Z` — `read_packed_sprite`. Forward-seek the packed `/i` cursor to the
/// record whose slot id is `page_id` and copy its PNG into `image_read_buffer`
/// (`image_read_len` = the PNG byte length). `dest_sprite` (`i2`) is the sprite
/// the page is being loaded for: `last_loaded_sprite = dest_sprite` records the
/// occupant of the shared buffer, and — when the record carries an embedded
/// off-table (`flags != 0`, absent in this corpus) — the region table is read
/// straight into `sprite_regions[dest_sprite]`. With `dest_sprite == -1`, the
/// image bytes and optional off-table tail are staged in `loose_png_bytes` and
/// `loose_off_bytes` for the standalone/model loaders. Returns whether the page
/// was found.
///
/// Numeric shape `[isub, imul,iadd, i2s, imul,imul, i2s, iinc, i2l, iadd, i2l]`.
pub fn read_packed_sprite(g: &mut Game, dest_sprite: i32, page_id: i32) -> bool {
    if g.canvas.image_read_buffer.is_empty() && g.canvas.image_read_buffer.capacity() == 0 {
        return false; // f181g == null
    }
    g.canvas.loose_png_bytes = Vec::new(); // f183f = null
    g.canvas.loose_off_bytes = Vec::new(); // f184b = null
    let mut z3 = false; // opened locally this call?
    let found: Result<bool, JavaError> = (|g: &mut Game| {
        let mut z4 = true; // first-pass / haven't dropped below page_id yet
        if g.canvas.sprite_index_stream.is_none() {
            reopen_sprite_index(g); // u()
            z3 = true;
            z4 = false;
        }
        loop {
            let (mut s2, mut e, mut s3) = read_record_header(g)?;
            // if (s2 > page_id && z4) { u(); re-read header } — the cursor started
            // past the target, so rewind to the first record.
            if s2 > page_id && z4 {
                reopen_sprite_index(g);
                let h = read_record_header(g)?;
                s2 = h.0;
                e = h.1;
                s3 = h.2;
            }
            if s2 < page_id {
                z4 = false;
            }
            if s2 > page_id || s2 == i16::MAX as i32 {
                break; // overshot, or the 0x7FFF terminator: not found
            }
            if s2 == page_id {
                if dest_sprite != -1 {
                    g.canvas.last_loaded_sprite = dest_sprite; // U = i2
                    let len = g.canvas.image_read_len;
                    read_into_image_buffer(g, len)?; // f182a.read(f181g, 0, f180E)
                    if s3 == 0 || g.canvas.sprite_regions[dest_sprite as usize].is_some() {
                        skip_stream(g, s3 as i64)?; // skip(s3)
                    } else {
                        read_embedded_off_table(g, dest_sprite)?;
                    }
                    return Ok(true);
                }
                read_loose_packed_payload(g, s3)?;
                return Ok(true);
            }
            // Not this record: skip its payload (image + off-table) and continue.
            skip_stream(g, (e.wrapping_add(s3)) as i64)?; // skip(f180E + s3)
        }
        Ok(false)
    })(g);
    if z3 {
        // if (z3) { f182a.close(); f182a = null; }
        g.canvas.sprite_index_stream = None;
    }
    found.unwrap_or(false) // catch (Exception) -> return z2 (false)
}

/// Read one `/i` record header — `[slot_id, png_len, flags]`, all big-endian
/// shorts — advancing the cursor. Sets `image_read_len` is done by the caller.
fn read_record_header(g: &mut Game) -> Result<(i32, i32, i32), JavaError> {
    let s = g
        .canvas
        .sprite_index_stream
        .as_mut()
        .ok_or(JavaError::NullPointer)?;
    let slot = s.read_short()? as i32;
    let png_len = s.read_short()? as i32;
    g.canvas.image_read_len = png_len;
    let s = g
        .canvas
        .sprite_index_stream
        .as_mut()
        .ok_or(JavaError::NullPointer)?;
    let flags = s.read_short()? as i32;
    Ok((slot, png_len, flags))
}

/// `f182a.read(f181g, 0, len)` — copy `len` bytes from the `/i` cursor into
/// `image_read_buffer[0..len]`.
fn read_into_image_buffer(g: &mut Game, len: i32) -> Result<(), JavaError> {
    let mut buf = std::mem::take(&mut g.canvas.image_read_buffer);
    if len < 0 || len as usize > buf.len() {
        let length = buf.len() as i32;
        g.canvas.image_read_buffer = buf;
        return Err(JavaError::ArrayIndexOutOfBounds { index: len, length });
    }
    let s = g
        .canvas
        .sprite_index_stream
        .as_mut()
        .ok_or(JavaError::NullPointer)?;
    s.read(&mut buf, 0, len as usize);
    g.canvas.image_read_buffer = buf;
    Ok(())
}

/// The `dest_sprite == -1` packed-record branch. Retail allocates exactly the
/// signed short lengths, performs ordinary (possibly short) `read(byte[])`
/// calls, discards the off-table's leading frame count, and lets negative sizes
/// throw into `read_packed_sprite`'s catch.
fn read_loose_packed_payload(g: &mut Game, off_len_with_count: i32) -> Result<(), JavaError> {
    let png_len = g.canvas.image_read_len;
    if png_len < 0 {
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    let mut png = vec![0i8; png_len as usize];
    if png.is_empty() {
        png.reserve_exact(1); // distinguish allocated byte[0] from Java null
    }
    let stream = g
        .canvas
        .sprite_index_stream
        .as_mut()
        .ok_or(JavaError::NullPointer)?;
    stream.read(&mut png, 0, png_len as usize);
    g.canvas.loose_png_bytes = png;

    if off_len_with_count != 0 {
        let stream = g
            .canvas
            .sprite_index_stream
            .as_mut()
            .ok_or(JavaError::NullPointer)?;
        stream.read_i8()?; // discard the region/frame count
        let off_len = off_len_with_count.wrapping_sub(1);
        if off_len < 0 {
            return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
        }
        let mut off = vec![0i8; off_len as usize];
        if off.is_empty() {
            off.reserve_exact(1); // distinguish allocated byte[0] from Java null
        }
        let stream = g
            .canvas
            .sprite_index_stream
            .as_mut()
            .ok_or(JavaError::NullPointer)?;
        stream.read(&mut off, 0, off_len as usize);
        g.canvas.loose_off_bytes = off;
    }
    Ok(())
}

/// `f182a.skip(n)` on the `/i` cursor.
fn skip_stream(g: &mut Game, n: i64) -> Result<(), JavaError> {
    let s = g
        .canvas
        .sprite_index_stream
        .as_mut()
        .ok_or(JavaError::NullPointer)?;
    s.skip(n);
    Ok(())
}

/// The embedded off-table branch (`flags != 0`): `readByte` frame count then
/// `count*7` signed bytes into `sprite_regions[dest]`. Absent from this corpus
/// (`flags` is always 0), but faithful.
fn read_embedded_off_table(g: &mut Game, dest_sprite: i32) -> Result<(), JavaError> {
    let s = g
        .canvas
        .sprite_index_stream
        .as_mut()
        .ok_or(JavaError::NullPointer)?;
    let b2 = s.read_i8()? as i32; // readByte()
    set_meta(g, dest_sprite, 2, b2); // f175b[dest*11+2] = b2
    let row_len = b2.wrapping_mul(7);
    if row_len < 0 {
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    g.canvas.sprite_regions[dest_sprite as usize] = Some(vec![0i16; row_len as usize]);
    let mut i4 = 0i32;
    while i4 < b2.wrapping_mul(7) {
        let value = {
            let s = g
                .canvas
                .sprite_index_stream
                .as_mut()
                .ok_or(JavaError::NullPointer)?;
            s.read_i8()? as i16 // readByte() sign-extended into short
        };
        g.canvas.sprite_regions[dest_sprite as usize]
            .as_mut()
            .expect("region row was just allocated")[i4 as usize] = value;
        i4 = i4.wrapping_add(1);
    }
    Ok(())
}

/// `u()` — reposition the `/i` cursor to the first sprite record: (re)open the
/// resource and skip the `[bufSize][count][count ids]` directory header. Models
/// both `u()` branches (mark/reset vs reopen) — they leave the cursor at the
/// same records-start byte, the only observable.
fn reopen_sprite_index(g: &mut Game) {
    let bytes = match g.shell.resources.get("/i") {
        Some(b) => b.clone(),
        None => {
            g.canvas.sprite_index_stream = None;
            return;
        }
    };
    let mut stream = ByteSource::new(bytes);
    // readShort() (buffer size); short s = readShort() (count); skip count shorts.
    if stream.read_short().is_err() {
        g.canvas.sprite_index_stream = None;
        return;
    }
    let count = match stream.read_short() {
        Ok(c) => c as i32,
        Err(_) => {
            g.canvas.sprite_index_stream = None;
            return;
        }
    };
    let mut i = 0i32;
    while i < count {
        if stream.read_short().is_err() {
            g.canvas.sprite_index_stream = None;
            return;
        }
        i = i.wrapping_add(1);
    }
    g.canvas.sprite_index_stream = Some(stream);
}

/// `c.l:(I)Z` — the thin wrapper: `load_sprite_frame(i2, 0)`.
pub fn load_sprite_frame_default(g: &mut Game, i2: i32) -> bool {
    load_sprite_frame(g, i2, 0)
}

/// `c.c:(II)Z` — `load_sprite_frame`. Ensure sprite `i2`'s page image is decoded
/// into `sprite_frames[i2][0]` and its frame-region table into
/// `sprite_regions[i2]`. The image comes from the packed `/i` (via
/// `read_packed_sprite` + `Image.createImage`); the region table from a `.off`
/// resource, or a synthesized `cols×rows` grid when none exists. Returns whether
/// the frame is available. On a primary decode/read failure the sprite is marked
/// failed (`flags |= 1`), then field 10 is tried as the fallback sprite. A successful
/// fallback shares that sprite's page/region data and metadata while preserving the
/// target's model id and recording the alias id. `i3` selects a scaled variant (always
/// 0 in the 2D build).
///
/// Numeric shape: the long `[imul,iadd,…,idiv,…,i2s,…]` index/grid arithmetic —
/// consulted per store below (R8).
pub fn load_sprite_frame(g: &mut Game, i2: i32, _i3: i32) -> bool {
    if i2 < 0 || i2 >= g.canvas.sprite_frames.len() as i32 {
        return false;
    }
    let s2 = meta(g, i2, 3); // page/file id (short widened)
    let s3 = meta(g, i2, 4); // model id
    let mut s4 = s3;
    if s3 < -1 || s4 >= 0 {
        // s4 >= f179b.length (== 0): the empty scaled table clamps any model id.
        s4 = -1;
    }
    let bound = frame_bound(s4); // (s4 == -1) ? 1 : ...
    if 0 >= bound {
        return false;
    }
    // if (f177a[i2] == null) f177a[i2] = new Image[bound];
    if g.canvas.sprite_frames[i2 as usize].is_none() {
        g.canvas.sprite_frames[i2 as usize] = Some(vec![None; bound.max(0) as usize]);
    }
    // if (f177a[i2][0] != null) return true;
    if g.canvas.sprite_frames[i2 as usize]
        .as_ref()
        .and_then(|row| row.first())
        .map(|slot| slot.is_some())
        .unwrap_or(false)
    {
        return true;
    }
    // if ((f175b[i2*11+9] & 1) != 0) return false;  (marked failed before)
    if (meta(g, i2, 9) & 1) != 0 {
        return false;
    }
    if s2 == -1 {
        return false;
    }
    // string2 = zero-padded 3-digit page path ("/0" + pad + s2), used for ".off".
    let off_path = sprite_off_path(s2);

    let result: Result<bool, JavaError> = (|g: &mut Game| {
        // if (flags & 4 && (U == i2 || read_packed_sprite(i2, s2)))
        //     f177a[i2][0] = createImage(f181g, 0, f180E);
        if (meta(g, i2, 9) & 4) != 0
            && (g.canvas.last_loaded_sprite == i2 || read_packed_sprite(g, i2, s2))
        {
            let len = g.canvas.image_read_len;
            let img = gothic_me::create_image_region(&g.canvas.image_read_buffer, 0, len)?;
            if let Some(row) = g.canvas.sprite_frames[i2 as usize].as_mut() {
                row[0] = Some(img);
            }
        }
        // if (f177a[i2][0] == null) throw;  -> caught, marks failed.
        let img_dims = g.canvas.sprite_frames[i2 as usize]
            .as_ref()
            .and_then(|row| row.first())
            .and_then(|slot| slot.as_ref())
            .map(|img| (img.width(), img.height()));
        let (w, h) = match img_dims {
            Some(d) => d,
            None => return Err(JavaError::NullPointer),
        };
        set_meta(g, i2, 0, w); // f175b[i2*11+0] = width
        set_meta(g, i2, 1, h); // f175b[i2*11+1] = height
        if g.canvas.sprite_regions[i2 as usize].is_some() {
            return Ok(true); // off-table already present
        }
        // Load the ".off" region table, or synthesize a grid if the resource is absent.
        match g.shell.resources.get(&off_path).cloned() {
            None => synthesize_grid_regions(g, i2, w, h)?,
            Some(off_bytes) => read_off_resource(g, i2, off_bytes)?,
        }
        Ok(true)
    })(g);

    match result {
        Ok(v) => v,
        Err(_) => {
            // catch (Exception): drop the partial load and mark the sprite failed,
            // then run the original alias tail (z2 == true).
            if let Some(row) = g.canvas.sprite_frames[i2 as usize].as_mut() {
                if let Some(slot) = row.first_mut() {
                    *slot = None;
                }
            }
            g.canvas.sprite_regions[i2 as usize] = None;
            let cur = meta(g, i2, 9);
            set_meta(g, i2, 9, cur | 1);

            let alias = meta(g, i2, 10); // short s5
            if alias == -1 || !load_sprite_frame(g, alias, 0) {
                return false;
            }

            // f177a[i2][0] = f177a[s5][0]; f176c[i2] = f176c[s5]. Java shares
            // the Image/table objects. Rust's immutable Image/table clones preserve
            // the same observable ownership because neither is mutated after load.
            let alias_image = g.canvas.sprite_frames[alias as usize]
                .as_ref()
                .and_then(|row| row.first())
                .and_then(|slot| slot.as_ref())
                .cloned();
            let alias_regions = g.canvas.sprite_regions[alias as usize].clone();
            if let Some(row) = g.canvas.sprite_frames[i2 as usize].as_mut() {
                row[0] = alias_image;
            }
            g.canvas.sprite_regions[i2 as usize] = alias_regions;

            // Copy all 11 metadata shorts, then restore the target's model id and
            // field-10 alias exactly as the bytecode does.
            let target_model = s3;
            let alias_meta: Vec<i16> = (0..11)
                .map(|k| g.canvas.sprite_meta[(alias * 11 + k) as usize])
                .collect();
            for (k, value) in alias_meta.into_iter().enumerate() {
                g.canvas.sprite_meta[(i2 * 11) as usize + k] = value;
            }
            set_meta(g, i2, 10, alias);
            set_meta(g, i2, 4, target_model);
            let flags = meta(g, i2, 9);
            set_meta(g, i2, 9, flags & -2);
            true
        }
    }
}

/// Build the `.off` resource path for a page id — `"/" + zero-pad-to-3 + id`
/// (e.g. 5 -> `/005`, 50 -> `/050`, 150 -> `/150`), then the caller appends
/// `.off`. Mirrors the `StringBuffer` chain in `load_sprite_frame`.
fn sprite_off_path(s2: i32) -> String {
    let mut s = if s2 < 10 {
        "/0".to_string()
    } else {
        "/".to_string()
    };
    if s2 < 100 {
        s.push('0');
    }
    s.push_str(&s2.to_string());
    s.push_str(".off");
    s
}

/// Synthesize the frame-region table as a `cols×rows` grid over the page image
/// (`.off` resource absent). Anchor modes 7/8 in `sprite_meta` offset each frame.
fn synthesize_grid_regions(g: &mut Game, i2: i32, w: i32, h: i32) -> Result<(), JavaError> {
    let cols = meta(g, i2, 5);
    let rows = meta(g, i2, 6);
    // f175b[i2*11+2] = cols * rows;
    set_meta(g, i2, 2, cols.wrapping_mul(rows));
    let count = meta(g, i2, 2);
    let table_len = count.wrapping_mul(7);
    if table_len < 0 {
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    let mut table = vec![0i16; table_len as usize];
    // int i4 = anchor-x offset by mode; int i5 = anchor-y offset by mode.
    let i4 = match meta(g, i2, 7) {
        1 => java_div(-w, cols)?,
        2 => -(ishr(java_div(w, cols)?, 1)),
        _ => 0,
    };
    let i5 = match meta(g, i2, 8) {
        1 => java_div(-h, rows)?,
        2 => -(ishr(java_div(h, rows)?, 1)),
        _ => 0,
    };
    let mut i6 = 0i32;
    let mut i7 = 0i32;
    while i7 < rows {
        let mut i8 = 0i32;
        while i8 < cols {
            table[i6 as usize] = i2 as i16;
            table[(i6 + 1) as usize] = java_div(w.wrapping_mul(i8), cols)? as i16;
            table[(i6 + 2) as usize] = java_div(h.wrapping_mul(i7), rows)? as i16;
            table[(i6 + 3) as usize] = java_div(w, cols)? as i16;
            table[(i6 + 4) as usize] = java_div(h, rows)? as i16;
            table[(i6 + 5) as usize] = i4 as i16;
            table[(i6 + 6) as usize] = i5 as i16;
            i6 = i6.wrapping_add(7);
            i8 = i8.wrapping_add(1);
        }
        i7 = i7.wrapping_add(1);
    }
    g.canvas.sprite_regions[i2 as usize] = Some(table);
    Ok(())
}

/// Read the `.off` region-table resource: `readByte` frame count then `count*7`
/// signed bytes (each sign-extended into a `short`). Faithful to the
/// `DataInputStream.readByte()` loop.
fn read_off_resource(g: &mut Game, i2: i32, off_bytes: Vec<i8>) -> Result<(), JavaError> {
    let mut src = ByteSource::new(off_bytes);
    let b2 = src.read_i8()? as i32; // readByte()
    set_meta(g, i2, 2, b2); // f175b[i2*11+2] = b2
    let n = b2.wrapping_mul(7);
    if n < 0 {
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    let mut table = vec![0i16; n as usize];
    let mut i9 = 0i32;
    while i9 < n {
        table[i9 as usize] = src.read_i8()? as i16; // readByte() sign-extended
        i9 = i9.wrapping_add(1);
    }
    g.canvas.sprite_regions[i2 as usize] = Some(table);
    Ok(())
}

// ===========================================================================
// Sprite frame drawing (`c.a` overload family)
// ===========================================================================

/// `c.a:(IIIILjavax/microedition/lcdui/Graphics;)V` — `draw_sprite_frame`. Blit
/// frame `frame` of sprite `sprite` at `(x, y)` with no transform. The 5-arg
/// entry the menu paint uses; forwards to the private 9-arg with
/// `i5=0, i7=0, i8=0, i9=0` (the identity transform).
pub fn draw_sprite_frame(g: &Game, gfx: &mut Graphics, x: i32, y: i32, sprite: i32, frame: i32) {
    draw_sprite(g, gfx, x, y, sprite, 0, frame, 0, 0, 0);
}

/// `c.b:(IIIILjavax/microedition/lcdui/Graphics;)V` — the default world-space
/// sprite overload. Forward with the ignored scale slot and transform both zero.
pub fn draw_sprite_frame_world_default(
    g: &Game,
    gfx: &mut Graphics,
    x: i32,
    y: i32,
    sprite: i32,
    frame: i32,
) {
    draw_sprite_frame_world(g, gfx, x, y, sprite, 0, frame, 0);
}

/// `c.b:(IIIIIILjavax/microedition/lcdui/Graphics;)V` — the WORLD-space sprite
/// blit. `x`/`y` are world pixels; the method translates them by the camera
/// (`- f166q` / `- f167c`) then forwards to [`draw_sprite`] (via the `c.a` 6-int
/// overload, `i8 = i9 = 0`). The in-world paint (`c.q`/`c.d`) draws the player
/// and entities through this. `frame` is the frame index (`* 7` stride) and
/// `transform` the Nokia manipulation; a MIRROR transform (1/2/3) is painted by
/// the ported flip inside `draw_sprite`, a rotation (4-7) stays gated (R10/D23).
/// `i5` is the ignored scale slot. Shape `[isub, isub]` (the two camera subtractions).
#[allow(clippy::too_many_arguments)]
pub fn draw_sprite_frame_world(
    g: &Game,
    gfx: &mut Graphics,
    x: i32,
    y: i32,
    sprite: i32,
    i5: i32,
    frame: i32,
    transform: i32,
) {
    draw_sprite(
        g,
        gfx,
        x.wrapping_sub(g.canvas.camera_x),
        y.wrapping_sub(g.canvas.camera_y),
        sprite,
        i5,
        frame,
        transform,
        0,
        0,
    );
}

/// `c.a:(IIIIIILjavax/microedition/lcdui/Graphics;)V` — the 7-arg entry: `x, y,
/// sprite, i5, frame, transform`. Used by the menu background for a mirrored
/// divider (`transform = 2`), now painted by the ported horizontal flip in
/// `draw_sprite`.
#[allow(clippy::too_many_arguments)]
pub fn draw_sprite_frame_t(
    g: &Game,
    gfx: &mut Graphics,
    x: i32,
    y: i32,
    sprite: i32,
    i5: i32,
    frame: i32,
    transform: i32,
) {
    draw_sprite(g, gfx, x, y, sprite, i5, frame, transform, 0, 0);
}

/// `c.a:(IIIIIIILjavax/microedition/lcdui/Graphics;)V` — the sheared sprite
/// entry used by projectile/effect painters. Retail scales the logical frame
/// by four, selects the directional frame group from `(shear_x, shear_y)`, and
/// paints the result one atlas strip at a time in [`draw_sprite`].
#[allow(clippy::too_many_arguments)]
pub fn draw_sprite_frame_sheared(
    g: &Game,
    gfx: &mut Graphics,
    x: i32,
    y: i32,
    sprite: i32,
    i5: i32,
    frame: i32,
    shear_x: i32,
    shear_y: i32,
) {
    draw_sprite(
        g,
        gfx,
        x,
        y,
        sprite,
        i5,
        frame.wrapping_shl(2),
        0,
        shear_x,
        shear_y,
    );
}

/// `c.a:(IIIIIIIILjavax/microedition/lcdui/Graphics;)V` — the private draw. Clips
/// to the frame's destination rectangle, then blits the whole atlas so only the
/// frame's source sub-rectangle shows — exactly what
/// `DirectGraphics.drawImage(img, x, y, TOP|LEFT, manip)` does. All eight
/// orientations are ported against the `c.a` switch (R8):
///   - `0` identity (manip 0);
///   - the MIRROR family: `2` horizontal (manip 8192, destination mirrored about
///     the anchor to `x - frame_w - off_x`), `1` vertical (8372 =
///     `FLIP_HORIZONTAL | ROTATE_180`), `3` both (180);
///   - the ROTATION family (transpose the frame via the `s`/`s7` swap, so the
///     clip rect becomes `frame_h × frame_w`): `4` (16474), `5` (270), `6` (90),
///     `7` (16654), each dispatched to [`Graphics::draw_image_transposed`] with
///     the `(rev_u, rev_v)` pinned from the reference offset math (see the switch
///     body). Retires the D23/D38 rotation boundary.
///
/// A non-zero direction vector takes retail's facing-indexed per-line shear:
/// choose the directional frame group, then blit one clipped column or row at
/// each slope-adjusted destination coordinate.
///
/// Numeric shape (identity path): `[imul, iadd, ... iadd, ineg, iadd]` — the
/// `i10 = frame*7` stride, the `x + off5` / `y + off6` placement, and the
/// `- srcX` / `- srcY` atlas offsets, all short-widened. A flip negates an
/// `img_dim - src - frame` span in place of the plain `- src` (the mirror anchor);
/// a rotation additionally swaps the clip dimensions.
#[allow(clippy::too_many_arguments)]
fn draw_sprite(
    g: &Game,
    gfx: &mut Graphics,
    x: i32,
    y: i32,
    sprite: i32,
    _i5: i32,
    frame: i32,
    transform: i32,
    i8: i32,
    i9: i32,
) {
    let i10 = frame.wrapping_mul(7); // i6 * 7
                                     // The EXACT Java guard ladder, in bytecode order (crosswalk finding G-13 —
                                     // the port had coalesced it into safe gets, silently no-opping three states
                                     // retail CRASHES on). Empty tables model the pre-init Java nulls.
    if g.canvas.sprite_regions.is_empty() {
        return; // if (c == null) return;
    }
    if g.canvas.sprite_meta.is_empty() {
        return; // if (b == null) return;
    }
    // if (b[n3*11+3] == -1) return; — the saload runs BEFORE the bounds check:
    // an out-of-range sprite id panics exactly as retail's AIOOBE.
    if g.canvas.sprite_meta[(sprite.wrapping_mul(11).wrapping_add(3)) as usize] == -1 {
        return;
    }
    if sprite < 0 || sprite >= g.canvas.sprite_regions.len() as i32 {
        return; // if (n3 < 0 || n3 >= c.length) return;
    }
    let regions = match g.canvas.sprite_regions[sprite as usize].as_ref() {
        Some(r) => r,
        None => return, // if (c[n3] == null) return;
    };
    if i10 < 0 || i10 >= regions.len() as i32 {
        return; // if (n9 < 0 || n9 >= c[n3].length) return;
    }
    // if (a[n3][0] == null) return; — a missing/short frames row is retail's
    // uncaught NPE/AIOOBE, modeled as the panic it is.
    if g.canvas.sprite_frames[sprite as usize]
        .as_ref()
        .expect("Java NPE: null sprite_frames row (a[n3])")[0]
        .is_none()
    {
        return;
    }

    // The per-line SHEAR block: i8/i9 select a facing-frame group and the
    // major axis decides whether the atlas is exposed in 1px columns or rows.
    if i8 != 0 || i9 != 0 {
        let frame_w = regions[(i10 + 3) as usize] as i32;
        let frame_h = regions[(i10 + 4) as usize] as i32;
        let facing = crate::npc::direction_from_delta(i8, i9);
        let directional = i10.wrapping_add(facing.wrapping_mul(7));
        if directional < 0 || directional >= regions.len() as i32 {
            return;
        }
        let img = g.canvas.sprite_frames[sprite as usize]
            .as_ref()
            .expect("Java NPE: null sprite_frames row (a[n3])")[0]
            .as_ref()
            .expect("the sprite-frame guard established a[n3][0]");
        if crate::world::iabs(i8) > crate::world::iabs(i9) {
            let run = java_div(frame_w.wrapping_mul(i9), i8).unwrap();
            let mut i = 0i32;
            while i < frame_w {
                let skew = java_div(i.wrapping_mul(i9), i8)
                    .unwrap()
                    .wrapping_sub(ishr(run, 1));
                let src_x = (regions[(directional + 1) as usize] as i32).wrapping_add(i);
                let src_y = regions[(directional + 2) as usize] as i32;
                let strip_h = regions[(directional + 4) as usize] as i32;
                let dest_x = x.wrapping_add(i).wrapping_sub(ishr(frame_w, 1));
                let dest_y = y.wrapping_add(skew).wrapping_sub(ishr(frame_h, 1));
                let (cx, cy, cw, ch) = (
                    gfx.clip_x(),
                    gfx.clip_y(),
                    gfx.clip_width(),
                    gfx.clip_height(),
                );
                // Retail calls getWidth/getHeight here for their exception side
                // effects, then ignores both values. `img` is already resolved.
                let _ = (img.width(), img.height());
                gfx.clip_rect(dest_x, dest_y, 1, strip_h);
                gfx.draw_image(
                    img,
                    dest_x.wrapping_sub(src_x),
                    dest_y.wrapping_sub(src_y),
                    TOP_LEFT,
                );
                gfx.set_clip(cx, cy, cw, ch);
                i = i.wrapping_add(1);
            }
        } else {
            let run = java_div(frame_h.wrapping_mul(i8), i9).unwrap();
            let mut i = 0i32;
            while i < frame_h {
                let skew = java_div(i.wrapping_mul(i8), i9)
                    .unwrap()
                    .wrapping_sub(ishr(run, 1));
                let src_x = regions[(directional + 1) as usize] as i32;
                let src_y = (regions[(directional + 2) as usize] as i32).wrapping_add(i);
                let strip_w = regions[(directional + 3) as usize] as i32;
                let dest_x = x.wrapping_add(skew).wrapping_sub(ishr(frame_w, 1));
                let dest_y = y.wrapping_add(i).wrapping_sub(ishr(frame_h, 1));
                let (cx, cy, cw, ch) = (
                    gfx.clip_x(),
                    gfx.clip_y(),
                    gfx.clip_width(),
                    gfx.clip_height(),
                );
                let _ = (img.width(), img.height());
                gfx.clip_rect(dest_x, dest_y, strip_w, 1);
                gfx.draw_image(
                    img,
                    dest_x.wrapping_sub(src_x),
                    dest_y.wrapping_sub(src_y),
                    TOP_LEFT,
                );
                gfx.set_clip(cx, cy, cw, ch);
                i = i.wrapping_add(1);
            }
        }
        return;
    }

    // The frame's atlas rectangle and placement offset (short -> i32, R8).
    let src_x = regions[(i10 + 1) as usize] as i32; // c[n3][n9+1]
    let src_y = regions[(i10 + 2) as usize] as i32; // c[n3][n9+2]
    let frame_w = regions[(i10 + 3) as usize] as i32; // c[n3][n9+3] (short s)
    let frame_h = regions[(i10 + 4) as usize] as i32; // c[n3][n9+4] (short s7)
    let off_x = regions[(i10 + 5) as usize] as i32; // c[n3][n9+5]
    let off_y = regions[(i10 + 6) as usize] as i32; // c[n3][n9+6]

    let img = match g
        .canvas
        .sprite_frames
        .get(sprite as usize)
        .and_then(|row| row.as_ref())
        .and_then(|row| row.first())
        .and_then(|slot| slot.as_ref())
    {
        Some(img) => img, // a[n3][0]
        None => return,
    };
    let img_w = img.width(); // a[n3][0].getWidth()  (n21 / n34)
    let img_h = img.height(); // a[n3][0].getHeight() (n22 / n35)

    // The `c.a` transform switch (R8). `(dest_x, dest_y)` is the clip rect's
    // top-left; `(clip_w, clip_h)` its size (SWAPPED to `frame_h × frame_w` for a
    // rotation); `(draw_off_x, draw_off_y)` is the whole-atlas drawImage offset
    // that lands the frame in that rect; `xform` selects the Nokia manipulation.
    //
    // Transform 2 (horizontal flip) MIRRORS the destination about the anchor
    // (`x - frame_w - off_x`, the `n6==2` outer block); the others keep
    // `x + off_x` (the common block). Rotations 4..7 (manip 16474/270/90/16654)
    // TRANSPOSE the frame (the `s`/`s7` swap): the clip rect is `(x+off_x,
    // y+off_y, frame_h, frame_w)` and the atlas is drawn transposed at the
    // case-specific `(n30, n31)` offset. Each rotation's `(rev_u, rev_v)` is the
    // UNIQUE transposing map that lands the frame inside that clip — derived from
    // the reference offset math (n30/n31 + swapped clip), never guessed:
    //   case 4 (16474): n30=-src_y, n31=-src_x                → T[u][v]=A[v][u]
    //   case 5 (270)  : n30=-(img_h-src_y-frame_h), n31=-src_x→ A[v][H-1-u]
    //   case 6 (90)   : n30=-src_y, n31=-(img_w-src_x-frame_w)→ A[W-1-v][u]
    //   case 7 (16654): n30=-(img_h-src_y-frame_h), n31=-(img_w-src_x-frame_w)
    //                                                         → A[W-1-v][H-1-u]
    let (dest_x, dest_y, draw_off_x, draw_off_y, clip_w, clip_h, xform) = match transform {
        // case 0: identity — n30 = -src_x, n31 = -src_y, n29 = 0.
        0 => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            src_x.wrapping_neg(),
            src_y.wrapping_neg(),
            frame_w,
            frame_h,
            Xform::Flip {
                flip_h: false,
                flip_v: false,
            },
        ),
        // case 1: vertical mirror — n31 = -(img_h - src_y - frame_h), n29 = 8372
        // (FLIP_HORIZONTAL | ROTATE_180).
        1 => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            src_x.wrapping_neg(),
            img_h
                .wrapping_sub(src_y)
                .wrapping_sub(frame_h)
                .wrapping_neg(),
            frame_w,
            frame_h,
            Xform::Flip {
                flip_h: false,
                flip_v: true,
            },
        ),
        // case 2: horizontal mirror — n19 = x - frame_w - off_x; n17 = -(img_w -
        // src_x - frame_w), n18 = -src_y; n16 = 8192 (FLIP_HORIZONTAL).
        2 => (
            x.wrapping_sub(frame_w).wrapping_sub(off_x),
            y.wrapping_add(off_y),
            img_w
                .wrapping_sub(src_x)
                .wrapping_sub(frame_w)
                .wrapping_neg(),
            src_y.wrapping_neg(),
            frame_w,
            frame_h,
            Xform::Flip {
                flip_h: true,
                flip_v: false,
            },
        ),
        // case 3: both — n30 = -(img_w - src_x - frame_w), n31 = -(img_h - src_y
        // - frame_h), n29 = 180 (ROTATE_180).
        3 => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            img_w
                .wrapping_sub(src_x)
                .wrapping_sub(frame_w)
                .wrapping_neg(),
            img_h
                .wrapping_sub(src_y)
                .wrapping_sub(frame_h)
                .wrapping_neg(),
            frame_w,
            frame_h,
            Xform::Flip {
                flip_h: true,
                flip_v: true,
            },
        ),
        // case 4 (16474 = FLIP_VERTICAL | ROTATE_90): pure transpose.
        4 => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            src_y.wrapping_neg(),
            src_x.wrapping_neg(),
            frame_h,
            frame_w,
            Xform::Transpose {
                rev_u: false,
                rev_v: false,
            },
        ),
        // case 5 (270 = ROTATE_270).
        5 => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            img_h
                .wrapping_sub(src_y)
                .wrapping_sub(frame_h)
                .wrapping_neg(),
            src_x.wrapping_neg(),
            frame_h,
            frame_w,
            Xform::Transpose {
                rev_u: true,
                rev_v: false,
            },
        ),
        // case 6 (90 = ROTATE_90).
        6 => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            src_y.wrapping_neg(),
            img_w
                .wrapping_sub(src_x)
                .wrapping_sub(frame_w)
                .wrapping_neg(),
            frame_h,
            frame_w,
            Xform::Transpose {
                rev_u: false,
                rev_v: true,
            },
        ),
        // case 7 (16654 = FLIP_VERTICAL | ROTATE_270).
        7 => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            img_h
                .wrapping_sub(src_y)
                .wrapping_sub(frame_h)
                .wrapping_neg(),
            img_w
                .wrapping_sub(src_x)
                .wrapping_sub(frame_w)
                .wrapping_neg(),
            frame_h,
            frame_w,
            Xform::Transpose {
                rev_u: true,
                rev_v: true,
            },
        ),
        // The Java tableswitch's DEFAULT falls through to the draw tail with the
        // offsets and manipulation still 0 (crosswalk finding G-14): an unknown
        // transform CLIPS at the common destination and draws the atlas with NO
        // source offset — retail paints the atlas's top-left corner through the
        // frame-sized clip; it does not paint nothing.
        _ => (
            x.wrapping_add(off_x),
            y.wrapping_add(off_y),
            0,
            0,
            frame_w,
            frame_h,
            Xform::Flip {
                flip_h: false,
                flip_v: false,
            },
        ),
    };

    // Save the clip, blit the atlas under a clip that exposes only the frame's
    // destination rectangle, restore it (the `clipRect` / `drawImage` /
    // `setClip` sequence in `c.a`).
    let (cx, cy, cw, ch) = (
        gfx.clip_x(),
        gfx.clip_y(),
        gfx.clip_width(),
        gfx.clip_height(),
    );
    gfx.clip_rect(dest_x, dest_y, clip_w, clip_h);
    let px = dest_x.wrapping_add(draw_off_x);
    let py = dest_y.wrapping_add(draw_off_y);
    match xform {
        Xform::Flip { flip_h, flip_v } => {
            if flip_h || flip_v {
                gfx.draw_image_flipped(img, px, py, TOP_LEFT, flip_h, flip_v);
            } else {
                gfx.draw_image(img, px, py, TOP_LEFT);
            }
        }
        Xform::Transpose { rev_u, rev_v } => {
            gfx.draw_image_transposed(img, px, py, TOP_LEFT, rev_u, rev_v);
        }
    }
    gfx.set_clip(cx, cy, cw, ch);
}

/// The `c.a` transform-switch outcome: either a MIRROR manipulation (identity is
/// the `flip_h == flip_v == false` case) or a TRANSPOSING rotation. Keeps the
/// clip/offset arithmetic (which is identical in shape across all cases) separate
/// from the final blit dispatch.
enum Xform {
    Flip { flip_h: bool, flip_v: bool },
    Transpose { rev_u: bool, rev_v: bool },
}

#[cfg(test)]
mod tests {
    use super::*;
    use gothic_me::Image;

    #[test]
    fn sheared_sprite_entry_paints_both_major_axes() {
        let make = || {
            let mut g = Game::default();
            g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
            g.canvas.sprite_frames = vec![None; SPRITE_SLOTS];
            g.canvas.sprite_regions = vec![None; SPRITE_SLOTS];
            set_meta(&mut g, 0, 3, 0);
            let img = Image::from_argb(
                3,
                3,
                vec![
                    0xFFFF_0000,
                    0xFF00_FF00,
                    0xFF00_00FF,
                    0xFFFF_FF00,
                    0xFFFF_00FF,
                    0xFF00_FFFF,
                    0xFF88_0000,
                    0xFF00_8800,
                    0xFF00_0088,
                ],
            );
            g.canvas.sprite_frames[0] = Some(vec![Some(img)]);
            let mut regions = vec![0i16; 4 * 7];
            // Base dimensions drive the strip count; direction groups 1 and 2
            // carry the east/south atlas rectangles selected by the two probes.
            regions[3] = 3;
            regions[4] = 3;
            for dir in [1usize, 2] {
                regions[dir * 7 + 3] = 3;
                regions[dir * 7 + 4] = 3;
            }
            g.canvas.sprite_regions[0] = Some(regions);
            g
        };
        let paint = |sx: i32, sy: i32| {
            let g = make();
            let mut fb = Image::create_mutable(16, 16);
            {
                let mut gfx = Graphics::new(&mut fb);
                draw_sprite_frame_sheared(&g, &mut gfx, 8, 8, 0, 0, 0, sx, sy);
            }
            fb.pixels()
                .iter()
                .filter(|&&pixel| pixel != 0xFFFF_FFFF)
                .count()
        };

        assert!(
            paint(4096, 2048) > 0,
            "horizontal-major shear painted nothing"
        );
        assert!(
            paint(2048, 4096) > 0,
            "vertical-major shear painted nothing"
        );
    }

    #[test]
    fn failed_primary_sprite_load_falls_back_to_its_alias() {
        let mut g = Game::default();
        g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
        g.canvas.sprite_frames = vec![None; SPRITE_SLOTS];
        g.canvas.sprite_regions = vec![None; SPRITE_SLOTS];

        let target = 0i32;
        let alias = 1i32;
        set_meta(&mut g, target, 3, 502); // absent primary page
        set_meta(&mut g, target, 4, 23); // target model id survives the copy
        set_meta(&mut g, target, 5, 1);
        set_meta(&mut g, target, 6, 1);
        set_meta(&mut g, target, 10, alias);

        let alias_image = Image::from_argb(2, 1, vec![0xFF12_3456, 0xFF65_4321]);
        let alias_regions = vec![alias as i16, 0, 0, 2, 1, -1, -2];
        g.canvas.sprite_frames[alias as usize] = Some(vec![Some(alias_image.clone())]);
        g.canvas.sprite_regions[alias as usize] = Some(alias_regions.clone());
        for k in 0..11 {
            set_meta(&mut g, alias, k, 100 + k);
        }
        set_meta(&mut g, alias, 9, 6);
        set_meta(&mut g, alias, 10, -1);

        assert!(
            load_sprite_frame(&mut g, target, 0),
            "the missing primary page must resolve through metadata field 10"
        );
        assert_eq!(
            g.canvas.sprite_frames[target as usize]
                .as_ref()
                .and_then(|row| row.first())
                .and_then(|slot| slot.as_ref()),
            Some(&alias_image)
        );
        assert_eq!(
            g.canvas.sprite_regions[target as usize].as_ref(),
            Some(&alias_regions)
        );
        assert_eq!(meta(&g, target, 4), 23, "target model id is restored");
        assert_eq!(meta(&g, target, 10), alias, "alias id is recorded");
        assert_eq!(meta(&g, target, 9) & 1, 0, "failed bit is cleared");
        assert_eq!(meta(&g, target, 3), meta(&g, alias, 3));
    }

    #[test]
    fn failed_primary_without_an_alias_stays_failed() {
        let mut g = Game::default();
        g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
        g.canvas.sprite_frames = vec![None; SPRITE_SLOTS];
        g.canvas.sprite_regions = vec![None; SPRITE_SLOTS];
        set_meta(&mut g, 0, 3, 502);
        set_meta(&mut g, 0, 4, -1);
        set_meta(&mut g, 0, 10, -1);

        assert!(!load_sprite_frame(&mut g, 0, 0));
        assert_eq!(meta(&g, 0, 9) & 1, 1);
    }

    #[test]
    fn negative_off_count_reaches_the_java_negative_array_failure() {
        let mut g = Game::default();
        g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
        g.canvas.sprite_regions = vec![None; SPRITE_SLOTS];

        assert_eq!(
            read_off_resource(&mut g, 0, vec![-1]),
            Err(JavaError::IllegalArgument("NegativeArraySizeException"))
        );
        assert!(g.canvas.sprite_regions[0].is_none());
    }

    #[test]
    fn negative_atlas_buffer_size_uses_the_retail_fallback() {
        let mut g = Game::default();
        g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
        g.shell.resources.insert("/i".to_string(), vec![-1, -1]);

        init_sprite_atlas(&mut g);

        assert_eq!(g.canvas.image_read_buffer.len(), 32767);
        assert!(g.canvas.sprite_index_stream.is_none());
    }

    #[test]
    fn packed_preload_stages_png_and_off_payloads() {
        let mut g = Game::default();
        g.canvas.image_read_buffer = vec![0i8; 16];
        g.shell.resources.insert(
            "/i".to_string(),
            vec![
                0, 16, // shared-buffer size
                0, 1, // directory count
                0, 7, // directory page id
                0, 7, 0, 3, 0, 3, // record: id, PNG length, off length
                1, 2, 3, // PNG
                1, 4, 5, // frame count (discarded), raw off payload
            ],
        );

        assert!(read_packed_sprite(&mut g, -1, 7));
        assert_eq!(g.canvas.loose_png_bytes, vec![1, 2, 3]);
        assert_eq!(g.canvas.loose_off_bytes, vec![4, 5]);
        assert!(
            g.canvas.sprite_index_stream.is_none(),
            "a cursor opened locally for the preload is closed on return"
        );
    }

    #[test]
    fn standalone_png_asset_uses_the_padded_path_and_discards_off_count() {
        let mut g = Game::default();
        g.shell
            .resources
            .insert("/007.png".to_string(), vec![1, 2, 3]);
        g.shell
            .resources
            .insert("/007.off".to_string(), vec![1, 4, 5]);

        assert!(load_png_asset(&mut g, 7));
        assert_eq!(g.canvas.loose_png_bytes, vec![1, 2, 3]);
        assert_eq!(g.canvas.loose_off_bytes, vec![4, 5]);
    }

    #[test]
    fn standalone_png_without_off_succeeds_but_empty_off_catches_and_clears() {
        let mut g = Game::default();
        g.shell.resources.insert("/042.png".to_string(), vec![7, 8]);

        assert!(load_png_asset(&mut g, 42));
        assert_eq!(g.canvas.loose_png_bytes, vec![7, 8]);
        assert_eq!(g.canvas.loose_off_bytes.capacity(), 0);

        g.shell.resources.insert("/042.off".to_string(), vec![]);
        assert!(
            load_png_asset(&mut g, 42),
            "retail keeps the PNG-success boolean after the off read throws"
        );
        assert_eq!(g.canvas.loose_png_bytes.capacity(), 0);
        assert_eq!(g.canvas.loose_off_bytes.capacity(), 0);
    }

    #[test]
    fn packed_png_asset_wins_before_the_standalone_resource_probe() {
        let mut g = Game::default();
        g.canvas.image_read_buffer = vec![0i8; 16];
        g.shell.resources.insert(
            "/i".to_string(),
            vec![
                0, 16, // shared-buffer size
                0, 0, // empty directory
                0, 7, 0, 2, 0, 0, // record
                1, 2, // packed PNG
            ],
        );
        g.shell.resources.insert("/007.png".to_string(), vec![9, 9]);

        assert!(load_png_asset(&mut g, 7));
        assert_eq!(g.canvas.loose_png_bytes, vec![1, 2]);
    }

    #[test]
    fn negative_packed_preload_length_is_caught_and_clears_scratches() {
        let mut g = Game::default();
        g.canvas.image_read_buffer = vec![0i8; 16];
        g.canvas.loose_png_bytes = vec![9];
        g.canvas.loose_off_bytes = vec![8];
        g.shell.resources.insert(
            "/i".to_string(),
            vec![
                0, 16, // shared-buffer size
                0, 1, // directory count
                0, 7, // directory page id
                0, 7, -1, -1, 0, 0, // record with signed PNG length -1
            ],
        );

        assert!(!read_packed_sprite(&mut g, -1, 7));
        assert!(g.canvas.loose_png_bytes.is_empty());
        assert!(g.canvas.loose_off_bytes.is_empty());
        assert!(g.canvas.sprite_index_stream.is_none());
    }

    #[test]
    fn allocated_zero_length_atlas_buffer_is_not_java_null() {
        let mut g = Game::default();
        g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
        g.shell.resources.insert(
            "/i".to_string(),
            vec![
                0, 0, // allocated shared byte[0]
                0, 0, // empty directory
                0, 7, 0, 0, 0, 1, // zero-length page 7 record, count-only off
                0, // discarded off count
            ],
        );

        init_sprite_atlas(&mut g);

        assert!(g.canvas.image_read_buffer.is_empty());
        assert_ne!(g.canvas.image_read_buffer.capacity(), 0);
        assert!(read_packed_sprite(&mut g, -1, 7));
        assert!(g.canvas.loose_png_bytes.is_empty());
        assert_ne!(g.canvas.loose_png_bytes.capacity(), 0);
        assert!(g.canvas.loose_off_bytes.is_empty());
        assert_ne!(g.canvas.loose_off_bytes.capacity(), 0);
    }

    #[test]
    fn truncated_record_header_keeps_the_read_png_length_side_effect() {
        let mut g = Game::default();
        g.canvas.image_read_buffer = vec![0i8; 16];
        g.canvas.image_read_len = 99;
        g.shell.resources.insert(
            "/i".to_string(),
            vec![
                0, 16, // shared-buffer size
                0, 0, // empty directory
                0, 7, 0, 5, // page and PNG length, but no off-length short
            ],
        );

        assert!(!read_packed_sprite(&mut g, -1, 7));
        assert_eq!(g.canvas.image_read_len, 5);
    }

    #[test]
    fn truncated_embedded_off_table_leaves_the_partial_java_row_visible() {
        let mut g = Game::default();
        g.canvas.image_read_buffer = vec![0i8; 16];
        g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
        g.canvas.sprite_regions = vec![None; SPRITE_SLOTS];
        g.shell.resources.insert(
            "/i".to_string(),
            vec![
                0, 16, // shared-buffer size
                0, 0, // empty directory
                0, 7, 0, 1, 0, 8,  // page, one PNG byte, count + seven off bytes
                42, // PNG payload
                1, 9, 8, // count and only two of the promised seven cells
            ],
        );

        assert!(!read_packed_sprite(&mut g, 0, 7));
        assert_eq!(meta(&g, 0, 2), 1);
        assert_eq!(
            g.canvas.sprite_regions[0].as_deref(),
            Some(&[9, 8, 0, 0, 0, 0, 0][..])
        );
    }

    #[test]
    fn synthesized_grid_division_by_zero_reaches_the_java_failure() {
        let mut g = Game::default();
        g.canvas.sprite_meta = vec![0i16; SPRITE_SLOTS * 11];
        g.canvas.sprite_regions = vec![None; SPRITE_SLOTS];
        set_meta(&mut g, 0, 5, 0); // cols
        set_meta(&mut g, 0, 6, 1); // rows
        set_meta(&mut g, 0, 7, 1); // anchor_x = -width / cols

        assert_eq!(
            synthesize_grid_regions(&mut g, 0, 8, 8),
            Err(JavaError::Arithmetic)
        );
        assert!(g.canvas.sprite_regions[0].is_none());
    }
}
