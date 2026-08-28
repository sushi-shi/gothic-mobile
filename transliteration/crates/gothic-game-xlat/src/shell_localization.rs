//! `HG` localization — the `.lng` string-table system.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `HG` (GameShell): `load_language_descriptor` (`b:()I`),
//! `select_language` (`a:(Ljava/lang/String;)I`), `refresh_language_tables`
//! (`a:()I`), `load_language_table` (`a:(I)I`), `decode_lng_string`
//! (`c:(I)Ljava/lang/String;`), `localized_text` (`a:(I)Ljava/lang/String;`),
//! `localized_text_by_parts` (`a:(SS)Ljava/lang/String;`) — jadx lines 663-885,
//! 3140. Numeric shapes verified against `_reference/numeric-shapes.json` (R8).
//!
//! CR→LF: `decode_lng_string` replaces `'\r'` with `'\n'` in every branch
//! (rulebook R11). The independent `gothic_formats::lng` parser does NOT, so the
//! `.lng` cross-check applies the same normalization to its output before
//! comparing (recorded in docs/PORT_PROGRESS.md).

use crate::game::Game;
use crate::jio::{read_utf, string_latin1};
use crate::shell_resource::get_resource_stream;
use gothic_jvm::{ishl, ishr, iushr, jget, JavaError};

/// `(f7d[idx] & 255)` with the JVM bounds check (the Java array read can throw,
/// and the caller's `try/catch` handles it).
fn u8b(arr: &[i8], idx: i32) -> Result<i32, JavaError> {
    Ok((jget!(arr, idx)? as i32) & 0xFF)
}

/// `String.replace('\r', '\n')`.
fn replace_cr_lf(s: &str) -> String {
    s.replace('\r', "\n")
}

/// `HG.c:(I)Ljava/lang/String;` — `decode_lng_string`. Decode one string from
/// `lng_decode_buffer` using the file's encoding byte (`f7d[0]`: 0 Latin-1,
/// 1 UTF-16LE, 2 modified-UTF8), CR→LF. Array reads past the offset table can
/// throw `ArrayIndexOutOfBounds` (unguarded here; the caller catches it).
pub fn decode_lng_string(g: &Game, i2: i32) -> Result<String, JavaError> {
    let mut str_replace = String::new(); // ""
    if g.shell.language_mode == 0 {
        return Ok("null_3".to_string());
    }
    let f7d = g
        .shell
        .lng_decode_buffer
        .as_ref()
        .ok_or(JavaError::NullPointer)?;
    let i3 = i2.wrapping_add(1).wrapping_mul(2);
    if i3 < 0 || i3 >= f7d.len() as i32 {
        return Ok(String::new());
    }
    let i4 = ishl(u8b(f7d, i3.wrapping_add(4))?, 8) | u8b(f7d, i3.wrapping_add(3))?;
    let i5 = ishl(u8b(f7d, i3.wrapping_add(2))?, 8) | u8b(f7d, i3.wrapping_add(1))?;
    if i5 >= f7d.len() as i32 {
        return Ok(String::new());
    }
    // byte[] bArr = new byte[i4 - i5]; System.arraycopy(f7d, i5, bArr, 0, len)
    let len = i4.wrapping_sub(i5);
    if len < 0 {
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    let start = i5 as usize;
    let end = start.wrapping_add(len as usize);
    if end > f7d.len() {
        return Err(JavaError::ArrayIndexOutOfBounds {
            index: end as i32,
            length: f7d.len() as i32,
        });
    }
    let b_arr: Vec<i8> = f7d[start..end].to_vec();

    match jget!(f7d, 0i32)? {
        0 => {
            // new String(bArr) — device default charset is ISO-8859-1.
            str_replace = replace_cr_lf(&string_latin1(&b_arr));
        }
        1 => {
            // UTF-16LE: append (char)((bArr[i6+1]&255)<<8 | (bArr[i6]&255)).
            let mut units: Vec<u16> = Vec::with_capacity(b_arr.len() / 2);
            let mut i6 = 0i32;
            while i6 < b_arr.len() as i32 - 1 {
                let hi = u8b(&b_arr, i6.wrapping_add(1))?;
                let lo = u8b(&b_arr, i6)?;
                units.push((ishl(hi, 8) | lo) as u16);
                i6 = i6.wrapping_add(2);
            }
            str_replace = replace_cr_lf(&String::from_utf16_lossy(&units));
        }
        2 => {
            // Prepend a 2-byte big-endian length, then DataInputStream.readUTF().
            let blen = b_arr.len() as i32;
            let mut framed: Vec<i8> = Vec::with_capacity(b_arr.len() + 2);
            framed.push(iushr(blen, 8) as i8); // (byte)(bArr.length >>> 8)
            framed.push(blen as i8); // (byte)bArr.length
            framed.extend_from_slice(&b_arr);
            // try { ...readUTF().replace(...) } catch(Exception) {}  -> "" on error
            if let Ok(s) = read_utf(&framed) {
                str_replace = replace_cr_lf(&s);
            }
        }
        _ => {} // no case: strReplace stays ""
    }
    Ok(str_replace)
}

/// `HG.a:(I)I` — `load_language_table`. Open `"/<lang>.<TABLE>.lng"`, read the
/// header + offset table into `lng_decode_buffer`, and decode each string via
/// `decode_lng_string` into `language_strings[table]`. Returns 0 on success or on
/// a caught exception (faithful: the original's outer `catch` returns 0), -1 on
/// the explicit missing/short-read paths.
pub fn load_language_table(g: &mut Game, i2: i32) -> i32 {
    match load_language_table_inner(g, i2) {
        Ok(code) => code,
        Err(_) => {
            // catch(Exception): is.close() [is==null: inert], f7d=null, return 0.
            g.shell.lng_decode_buffer = None;
            0
        }
    }
}

fn load_language_table_inner(g: &mut Game, i2: i32) -> Result<i32, JavaError> {
    // `if (f11c == null) f11c = f9a;` is inert: current_language_code is "" (not
    // null) from <clinit> and never becomes null in this model.
    let path = format!(
        "/{}.{}.{}",
        g.shell.current_language_code, g.shell.language_table_names[i2 as usize], "lng"
    );
    let mut ras = match get_resource_stream(g, &path) {
        Some(s) => s,
        None => {
            g.shell.lng_decode_buffer = None;
            return Ok(-1);
        }
    };
    let mut b_arr = [0i8; 2];
    ras.read(&mut b_arr, 0, 2); // return value ignored (as in the original)
                                // i3 = (((bArr[1]&255)<<8) | (bArr[0]&255)) - 2   (file_size LE, minus 2)
    let i3 = (ishl(u8b(&b_arr, 1)?, 8) | u8b(&b_arr, 0)?).wrapping_sub(2);
    if i3 < 0 {
        g.shell.lng_decode_buffer = None;
        return Ok(-1);
    }
    let mut b_arr2 = vec![0i8; i3 as usize];
    if ras.read(&mut b_arr2, 0, i3 as usize) != i3 {
        g.shell.language_strings[i2 as usize] = Some(Vec::new()); // new String[0]
        g.shell.lng_decode_buffer = None;
        return Ok(-1);
    }
    // i4 = count = ((bArr2[2]&255)<<8) | (bArr2[1]&255)
    let i4 = ishl(u8b(&b_arr2, 2)?, 8) | u8b(&b_arr2, 1)?;
    g.shell.lng_decode_buffer = Some(b_arr2);
    // b[n] = new String[i4]; for (i) b[n][i] = c(i); — the bytecode PUBLISHES the
    // table before the loop and aastores each decoded string in place, so a
    // mid-loop decode throw leaves the partially decoded table behind (nulls at
    // the tail) for the outer catch to keep (crosswalk finding G-8; the port
    // previously built the table locally and published only on success).
    g.shell.language_strings[i2 as usize] = Some(vec![None; i4 as usize]);
    for i5 in 0..i4 {
        let s = decode_lng_string(g, i5)?;
        g.shell.language_strings[i2 as usize]
            .as_mut()
            .expect("just published")[i5 as usize] = Some(s);
    }
    // close; f7d = null; return 0
    g.shell.lng_decode_buffer = None;
    Ok(0)
}

/// `HG.a:()I` — `refresh_language_tables`. Load each table its policy/wanted
/// flags demand and drop the rest; returns -1 if a required table failed to load.
pub fn refresh_language_tables(g: &mut Game) -> i32 {
    let mut i2 = 0;
    let n = g.shell.language_table_names.len();
    for i3 in 0..n {
        if g.shell.language_strings[i3].is_none() {
            let policy = g.shell.language_table_load_policy[i3];
            let wanted = g.shell.language_table_wanted[i3];
            if (policy == 1 || (policy != 0 && wanted)) && load_language_table(g, i3 as i32) == -1 {
                i2 = -1;
                break;
            }
        } else {
            let policy = g.shell.language_table_load_policy[i3];
            let wanted = g.shell.language_table_wanted[i3];
            if policy != 1 && !wanted {
                g.shell.language_strings[i3] = None;
            }
        }
    }
    i2
}

/// `HG.a:(Ljava/lang/String;)I` — `select_language`. Set `current_language_code`
/// per `language_mode` (fixed / passed-through / code-mapped), then
/// `refresh_language_tables`.
pub fn select_language(g: &mut Game, str_arg: &str) -> i32 {
    let mut i_m6a = 0;
    match g.shell.language_mode {
        0 => {
            i_m6a = -1;
        }
        1 => {
            g.shell.current_language_code = g.shell.default_language_code.clone();
        }
        2 => {
            g.shell.current_language_code = str_arg.to_string();
        }
        3 => {
            let mut z2 = true;
            let mut chosen: Option<Option<String>> = None;
            // `for (i = 0; i < a.length && bl; ...)` — a null map (a malformed /ldf
            // whose mode-3 map read failed) is Java's UNCAUGHT NPE here, i.e. a
            // crash, not a silent skip (crosswalk finding G-9): model it faithfully.
            let map = g
                .shell
                .language_code_map
                .as_ref()
                .expect("Java NPE: /ldf mode 3 with a null language_code_map");
            let mut i2 = 0usize;
            while i2 < map.len() && z2 {
                // f10a[i2][0].compareTo(str) — a null entry (partial /ldf map read)
                // is likewise Java's uncaught NPE.
                let entry = map[i2][0]
                    .as_deref()
                    .expect("Java NPE: null language_code_map entry");
                if entry == str_arg {
                    chosen = Some(map[i2][1].clone());
                    z2 = false;
                }
                i2 += 1;
            }
            if let Some(code) = chosen {
                // f11c = f10a[i2][1] (may be null -> modeled as "")
                g.shell.current_language_code = code.unwrap_or_default();
            }
        }
        _ => {}
    }
    if i_m6a != -1 {
        i_m6a = refresh_language_tables(g);
    }
    i_m6a
}

/// `HG.b:()I` — `load_language_descriptor`. Read `/ldf`: `language_mode`,
/// `default_language_code`, and (mode 3) the `language_code_map`. Returns 0 or -1.
// The explicit match mirrors the original `try { ... } catch(Exception) { -1 }`.
#[allow(clippy::manual_unwrap_or)]
pub fn load_language_descriptor(g: &mut Game) -> i32 {
    match load_language_descriptor_inner(g) {
        Ok(code) => code,
        Err(_) => -1, // every catch path in the original returns -1
    }
}

fn load_language_descriptor_inner(g: &mut Game) -> Result<i32, JavaError> {
    let mut ras = match get_resource_stream(g, "/ldf") {
        Some(s) => s,
        None => return Ok(-1),
    };
    ras.read_byte(); // skip the first byte
    g.shell.language_mode = ras.read_byte() as i8; // f8a = (byte) read()
    let name_len = ras.read_byte() as i8; // (byte) read()
    if name_len < 0 {
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    let mut b_arr = vec![0i8; name_len as usize];
    ras.read(&mut b_arr, 0, name_len as usize);
    g.shell.default_language_code = string_latin1(&b_arr);
    if g.shell.language_mode == 3 {
        let count = ras.read_byte() as i8; // (byte) read()
        if count < 0 {
            return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
        }
        let mut map: Vec<Vec<Option<String>>> = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let l0 = ras.read_byte() as i8;
            if l0 < 0 {
                return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
            }
            let mut b0 = vec![0i8; l0 as usize];
            ras.read(&mut b0, 0, l0 as usize);
            let s0 = string_latin1(&b0);
            let l1 = ras.read_byte() as i8;
            if l1 < 0 {
                return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
            }
            let mut b1 = vec![0i8; l1 as usize];
            ras.read(&mut b1, 0, l1 as usize);
            let s1 = string_latin1(&b1);
            map.push(vec![Some(s0), Some(s1)]);
        }
        g.shell.language_code_map = Some(map);
    }
    Ok(0)
}

/// `HG.a:(I)Ljava/lang/String;` — `localized_text`. Packed id → low16 index,
/// bits16-23 table; returns `language_strings[table][index]`, lazily reloading a
/// policy-4 table.
pub fn localized_text(g: &mut Game, i2: i32) -> String {
    let mut s = String::new();
    let i3 = i2 & 65535;
    let i4 = ishr(i2 & 16711680, 16);
    // `f6b != null` is always true here (the Vec exists once <clinit> ran).
    if i4 >= 0 && i4 < g.shell.language_strings.len() as i32 {
        if g.shell.language_strings[i4 as usize].is_none() {
            if g.shell.language_table_load_policy[i4 as usize] == 4 {
                load_language_table(g, i4);
                if g.shell.language_strings[i4 as usize].is_some() {
                    s = localized_text(g, i2);
                }
            }
        } else {
            let table = g.shell.language_strings[i4 as usize].as_ref().unwrap();
            if i3 >= 0 && i3 < table.len() as i32 {
                if let Some(Some(txt)) = table.get(i3 as usize) {
                    s = txt.clone();
                }
            }
        }
    }
    s
}

/// `HG.a:(SS)Ljava/lang/String;` — `localized_text_by_parts`. Resolve a menu
/// entry `menus[table][row*4]` to a packed id, apply the table-25 flag, and look
/// it up. Requires `menus` to be populated (by the `c` engine).
pub fn localized_text_by_parts(g: &mut Game, s2: i16, s3: i16) -> String {
    let mut s = String::new();
    // short s4 = f38a[s2][(s3 << 2) + 0];
    let idx = ishl(s3 as i32, 2).wrapping_add(0);
    let s4: i16 = g.shell.menus[s2 as usize][idx as usize];
    let mut i2 = s4 as i32; // widen short -> int
    if s4 >= 0 {
        if s2 == 25 {
            i2 |= 262144;
        }
        s = localized_text(g, i2);
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;

    /// Build a synthetic `.lng` blob (same layout the reversed parser documents):
    /// u16 file_size, u8 flag, u16 count, count×u16 offsets, u16 pool_marker, pool.
    fn build_lng(flag: u8, slots: &[&[u8]]) -> Vec<u8> {
        let count = slots.len();
        let base = 5 + 2 * count;
        let mut offsets = Vec::new();
        let mut pool = Vec::new();
        let mut cursor = base;
        for s in slots {
            offsets.push(cursor as u16);
            pool.extend_from_slice(s);
            cursor += s.len();
        }
        let total = base + 2 + pool.len();
        let mut out = Vec::new();
        out.extend_from_slice(&(total as u16).to_le_bytes());
        out.push(flag);
        out.extend_from_slice(&(count as u16).to_le_bytes());
        for o in &offsets {
            out.extend_from_slice(&o.to_le_bytes());
        }
        out.extend_from_slice(&((total - 2) as u16).to_le_bytes());
        out.extend_from_slice(&pool);
        out
    }

    fn as_i8(v: &[u8]) -> Vec<i8> {
        v.iter().map(|&b| b as i8).collect()
    }

    #[test]
    fn decodes_latin1_table_end_to_end() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.language_mode = 2; // any non-zero mode so decode proceeds
        g.shell.current_language_code = "EN".to_string();
        let blob = build_lng(0, &[b"Hello", &[b'c', b'a', b'f', 0xE9], b"\xA9 2008"]);
        g.shell
            .resources
            .insert("/EN.MAIN.lng".to_string(), as_i8(&blob));

        assert_eq!(load_language_table(&mut g, 0), 0);
        let table = g.shell.language_strings[0].as_ref().unwrap();
        assert_eq!(table[0].as_deref(), Some("Hello"));
        assert_eq!(table[1].as_deref(), Some("café"));
        assert_eq!(table[2].as_deref(), Some("© 2008"));
        // f7d is nulled after decode.
        assert!(g.shell.lng_decode_buffer.is_none());
    }

    #[test]
    fn decodes_utf8_cyrillic_table() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.language_mode = 2;
        g.shell.current_language_code = "RU".to_string();
        let blob = build_lng(2, &["Дух".as_bytes(), "Копье".as_bytes()]);
        g.shell
            .resources
            .insert("/RU.MAIN.lng".to_string(), as_i8(&blob));
        assert_eq!(load_language_table(&mut g, 0), 0);
        let table = g.shell.language_strings[0].as_ref().unwrap();
        assert_eq!(table[0].as_deref(), Some("Дух"));
        assert_eq!(table[1].as_deref(), Some("Копье"));
    }

    #[test]
    fn a_malformed_lng_keeps_the_partially_decoded_table() {
        // G-8 (docs/CROSSWALK_FINDINGS.md): the bytecode publishes
        // `b[n] = new String[count]` BEFORE the decode loop and aastores each
        // string in place, so a mid-loop decode throw leaves the decoded prefix
        // behind (nulls at the tail) and the outer catch returns 0 — never a
        // clean "no table".
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.language_mode = 2;
        g.shell.current_language_code = "EN".to_string();
        let mut blob = build_lng(0, &[b"A", b"B"]);
        // Corrupt the end pointer the LAST slot's decode reads (the pool marker
        // u16 at file offset 5 + 2*count): i4 = 0xFFFF -> the copy overruns ->
        // the AIOOBE mid-loop, exactly at slot 1.
        blob[9] = 0xFF;
        blob[10] = 0xFF;
        g.shell
            .resources
            .insert("/EN.MAIN.lng".to_string(), as_i8(&blob));
        assert_eq!(load_language_table(&mut g, 0), 0); // the outer catch returns 0
        let table = g.shell.language_strings[0]
            .as_ref()
            .expect("the partially decoded table must survive the caught throw");
        assert_eq!(table[0].as_deref(), Some("A")); // the decoded prefix survives
        assert!(table[1].is_none()); // the throw point stays null
        assert!(g.shell.lng_decode_buffer.is_none()); // the catch also nulls f7d
    }

    #[test]
    fn language_mode_zero_yields_null_3() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.language_mode = 0;
        g.shell.lng_decode_buffer = Some(as_i8(&[0, 0, 0, 0, 0, 0, 0, 0]));
        assert_eq!(decode_lng_string(&g, 0).unwrap(), "null_3");
    }

    #[test]
    fn localized_text_unpacks_table_and_index() {
        let mut g = Game::default();
        class_init_all(&mut g);
        // Place a string at table 1, index 2.
        g.shell.language_strings[1] = Some(vec![
            Some("a".to_string()),
            Some("b".to_string()),
            Some("hit".to_string()),
        ]);
        // packed id: table 1 in bits 16-23, index 2 in low 16.
        let packed = (1 << 16) | 2;
        assert_eq!(localized_text(&mut g, packed), "hit");
        // Out-of-range index yields "".
        assert_eq!(localized_text(&mut g, (1 << 16) | 99), "");
    }

    #[test]
    fn descriptor_and_select_drive_mode_two() {
        // Build a synthetic /ldf: skip, mode=2, len, "EN".
        let mut g = Game::default();
        class_init_all(&mut g);
        let ldf: Vec<u8> = vec![0x00, 0x02, 0x02, b'E', b'N'];
        g.shell.resources.insert("/ldf".to_string(), as_i8(&ldf));
        assert_eq!(load_language_descriptor(&mut g), 0);
        assert_eq!(g.shell.language_mode, 2);
        assert_eq!(g.shell.default_language_code, "EN");
        // mode 2 passes the argument straight through as the language code.
        let blob = build_lng(0, &[b"x"]);
        g.shell
            .resources
            .insert("/DE.MAIN.lng".to_string(), as_i8(&blob));
        // Only MAIN (policy 1) is resident; the others (policy 2) need no load.
        select_language(&mut g, "DE");
        assert_eq!(g.shell.current_language_code, "DE");
        assert_eq!(
            g.shell.language_strings[0].as_ref().unwrap()[0].as_deref(),
            Some("x")
        );
    }
}
