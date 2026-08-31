//! `c` (GameCanvas) — the state machine: `set_state` and its state-enter dispatch.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `c` (jadx/cfr `c.java`), `set_state` (`c.g:(I)V`) and its
//! state-enter dispatch `c.g:()V` (semantic `enter_state`).
//!
//! Increment 4 retires the three dispatch boundary arms increment 3 left:
//! * **state 2** (menu reset) is fully transliterated — clear the splash image,
//!   reset the three HG menu statics, `reset_key_release_state` (`c.A`), and the
//!   menu-music `request_sound(0)` (the real sound engine since inc 2).
//! * **state 1** runs `load_master_data` (`c.b`, the `/a` pack) — ported here.
//! * **state 5** (`HG.set_menu_state(0)` + `c.load_sprite_frame_default(159)`)
//!   builds the main-menu screen model and warms the loading-screen sprite via
//!   the real `sprite.rs` loader (a missing `/i` page fails soft: `meta[9] |= 1`,
//!   `false`). The tested load path (states 3/6) never dispatches.
//!
//! It also includes `boot_engine` (`c.i:(I)V`): language selection, localized boot
//! strings, menu setup, save timestamps, and the case-1 engine build.
//!
//! `set_state`/`enter_state` take a `&dyn Clock`: state 2's `request_sound`
//! reaches `System.currentTimeMillis()` (D9), the same host clock `b.run`/`d.run`
//! already thread. Both have an EMPTY numeric shape (R8) — pure control flow and
//! array stores; `load_master_data` is `[iinc×4]` (loop counters only).

use gothic_jvm::{ishl, ishr, java_div, Clock, JavaError};
use gothic_me::graphics::Graphics;

use crate::game::{EntityRef, EntitySource, Game};
use crate::jio::{read_utf, string_latin1, ByteSource};
use crate::world::iabs;

// The boundary! macro retired batch 9 — zero boundaries remain in the crate.

/// `c.g:(I)V` — `set_state`. Set the current state id, then run the state-enter
/// dispatch. Shape `[]`.
pub fn set_state(g: &mut Game, n: i32, clock: &dyn Clock) {
    g.canvas.game_state = n; // this.I = n
    dispatch_state(g, clock); // this.g()
}

/// `c.g:()V` — `enter_state` (the state-enter dispatch). A `switch (I)` over the
/// newly-entered state. Shape `[]`. States 3, 4, 6 and every other value have no
/// case and fall through to a no-op — so the load-task transitions (3, 6) are pure
/// `game_state` writes.
pub fn dispatch_state(g: &mut Game, clock: &dyn Clock) {
    match g.canvas.game_state {
        1 => {
            load_master_data(g); // b() — return value discarded (as in the switch)
        }
        2 => {
            // Faithful case-2 body: reset the intro/menu state, then menu music.
            g.canvas.splash_image = None; // b = null
            g.shell.hud_overlay_active = false; // HG.f39l = false
            g.shell.menu_flags = 0; // HG.v = 0
            g.shell.menu_selected_index = -1; // HG.f41j = -1
            reset_key_release_state(g); // A()
            crate::shell_sound::request_sound(g, 0, clock); // HG.m(0)
        }
        5 => {
            // HG.m27g(0); l(159); — build the main-menu screen model (inc 5) then
            // load the loading-screen sprite frame 159 (the sprite atlas — pixel).
            crate::shell_menu::set_menu_state(g, 0); // HG.set_menu_state(0)
                                                     // c.l(159) — warm the loading-screen sprite (result discarded).
            crate::sprite::load_sprite_frame_default(g, 159);
        }
        _ => {} // 3, 4, 6, and the rest: no case, no-op.
    }
}

/// `c.A:()V` — `reset_key_release_state`. Reset all 20 slots of `key_up_state`
/// (`c.c: [B`, jadx `f106c = new byte[20]`) to 10. Shape `[iinc]` (the loop
/// counter only). Called on entering state 2 and at the top of `keyPressed`.
///
/// NOTE: the stored value 10 (and the `10/40/30` states `P()` compares) reads
/// more like a per-slot FSM than raw key-release state — the high-confidence
/// `key_up_state` name may be a Phase-2 misnomer (flagged in NAMING.md open
/// questions). The *owner* (`c.c: [B`) is authoritative for R4, so this reuses it.
pub fn reset_key_release_state(g: &mut Game) {
    // for (int i = 0; i < 20; i++) f106c[i] = 10;
    for i2 in 0..20 {
        g.canvas.key_up_state[i2] = 10; // f106c[i2] = 10 (constant store; no widening)
    }
}

/// `new T[len]` where `len` is `DataInputStream.readShort()` widened to `int` for
/// the array-size context. A negative size throws `NegativeArraySizeException`
/// (caught by `load_master_data`'s `catch (Exception)`); returns the length.
fn new_array_len(short_len: i16) -> Result<usize, JavaError> {
    let len = short_len as i32; // short -> int (array-size context)
    if len < 0 {
        return Err(JavaError::IllegalArgument("NegativeArraySizeException"));
    }
    Ok(len as usize)
}

/// `c.b:()Z` — `load_master_data`. Load the `/a` master-data pack: the
/// sprite-metadata shorts (`sprite_meta`, `c.b:[S`), the menu-layout table
/// (`menus`, `HG.a:[[S`), then an int lookup table (`magnitude_lut`, `c.B:[I`).
/// Returns `true` on failure — every exception is swallowed and the tables keep
/// whatever was read so far, exactly as the recovered `catch (Exception)` does.
/// Shape `[iinc×4]` (four loop counters; no data arithmetic).
///
/// D1: `HG.f55a.getClass().getResourceAsStream("/a")` is the resources map. A
/// missing "/a" leaves the stream null, so the first `readShort` NPEs — modeled
/// here as the failure path (returns true), the same observable outcome.
// Faithful index loops mirror the recovered `for (i=0; i<len; i++) arr[i]=read()`
// (the strict transliteration is not idiomatic Rust; do not rewrite as iterators).
#[allow(clippy::needless_range_loop)]
pub fn load_master_data(g: &mut Game) -> bool {
    // System.gc(); — no-op (D7).
    let mut z2 = false; // boolean z2 = false;
                        // DataInputStream dataInputStream = null; — the finally handle stays null
                        // on the success path, so its cleanup branches are dead (transliterated as
                        // the closure's error path setting z2, matching catch (Exception)).
    let result: Result<(), JavaError> = (|| {
        // new DataInputStream(getResourceAsStream("/a")): a missing resource makes
        // the wrapper's first read NPE.
        let bytes = match g.shell.resources.get("/a") {
            Some(b) => b.clone(),
            None => return Err(JavaError::NullPointer),
        };
        let mut din = ByteSource::new(bytes);

        // f175b = new short[readShort()]; for (i) f175b[i] = readShort();
        let n1 = new_array_len(din.read_short()?)?;
        g.canvas.sprite_meta = vec![0i16; n1];
        for i2 in 0..n1 {
            g.canvas.sprite_meta[i2] = din.read_short()?;
        }

        // HG.f38a = new short[readShort()][];  (null rows -> empty Vec rows)
        let n2 = new_array_len(din.read_short()?)?;
        g.shell.menus = vec![Vec::new(); n2];
        for i3 in 0..n2 {
            // HG.f38a[i3] = new short[readShort()]; for (i4) HG.f38a[i3][i4] = readShort();
            let m = new_array_len(din.read_short()?)?;
            let mut row = vec![0i16; m];
            for i4 in 0..m {
                row[i4] = din.read_short()?;
            }
            g.shell.menus[i3] = row;
        }

        // B = new int[readShort()]; for (i) B[i] = readShort();  (short -> int store)
        let n3 = new_array_len(din.read_short()?)?;
        g.canvas.magnitude_lut = vec![0i32; n3];
        for i5 in 0..n3 {
            g.canvas.magnitude_lut[i5] = din.read_short()? as i32;
        }
        // dataInputStream2.close(); — nothing to release in the byte-cursor model.
        Ok(())
    })();
    if result.is_err() {
        z2 = true; // catch (Exception unused2) { z2 = true; }
    }
    // System.gc(); — no-op.
    z2 // return z2;
}

/// `c.i:(I)V` (jadx `m136i`) — `boot_engine`. The deferred boot op `b.run` runs
/// when its op > 0: load the language descriptor, mark language table 4 wanted,
/// resolve the host locale + select the language, build two localized boot strings,
/// then (`HG.g()` onward) enter the menu/engine build. Shape `[]` (this method's
/// own body has no arithmetic; the string ids are constants).
///
/// The linear prefix and tail are transliterated:
/// `HG.g()` (`load_promo_url` — the `/mi` promo string + the `insert_menu_row` /
/// `find_menu_row_by_arg0` main-menu patch), `c.ac()` (`load_save_times`), and the
/// switch **case 1** engine build (`c.S()`/`c.s()`/`HG.l()`/`c.l(159)`).
pub fn boot_engine(g: &mut Game, i2: i32) {
    // Runtime.getRuntime(); — no-op (result discarded).
    crate::shell_localization::load_language_descriptor(g); // HG.m4b() — int discarded
    g.shell.language_table_wanted[4] = true; // HG.f5a[4] = true

    // String property = System.getProperty("microedition.locale");
    // String upperCase = property; if (property != null) upperCase = toUpperCase();
    let upper_case = g.shell.system_locale.clone().map(|s| s.to_uppercase());
    // HG.a(upperCase): a null locale is modeled as "" — select_language takes &str,
    // and in the shipped mode-0/1 paths the argument is unused (D19).
    crate::shell_localization::select_language(g, upper_case.as_deref().unwrap_or(""));

    // f130e = HG.a(396);
    g.canvas.boot_version_text = Some(crate::shell_localization::localized_text(g, 396));
    // f131g = HG.a(407); f131g += "\n" + HG.a(408); f131g += " " + HG.a(298);
    let mut about = crate::shell_localization::localized_text(g, 407);
    let l408 = crate::shell_localization::localized_text(g, 408);
    about.push('\n');
    about.push_str(&l408);
    let l298 = crate::shell_localization::localized_text(g, 298);
    about.push(' ');
    about.push_str(&l298);
    g.canvas.boot_about_text = Some(about);

    // HG.g(); ac(); switch (i2) { case 1: S(); s(); HG.l(); l(159); }
    crate::shell_menu::load_promo_url(g); // HG.g() — /mi promo + main-menu patch (inc 5)
    load_save_times(g); // ac() — read the slot-3/2 save timestamps (inc 5)
    if i2 == 1 {
        engine_build(g); // case 1: S(); s(); HG.l(); l(159); — the engine build
    }
}

/// `c.a:(III)Z` — the shared half-open range predicate: `lo <= value < hi`.
pub fn in_range(lo: i32, hi: i32, value: i32) -> bool {
    value >= lo && value < hi
}

/// `boot_engine`'s case-1 ENGINE BUILD (the four-call sequence, G-29): the sprite
/// atlas init (`c.S`, `init_sprite_atlas` — this call retires its correct-orphan
/// defect), the model-slot alloc (`c.s`, `alloc_model_slots`), `init_audio`
/// (`HG.l`), and the loading-sprite warm `l(159)` (result popped). Previously a
/// boundary whose message claimed `S()` "reaches the c simulation" — the same
/// stale-label class as G-28; every callee was already ported or collapsed.
pub fn engine_build(g: &mut Game) {
    crate::sprite::init_sprite_atlas(g); // S()
    crate::model::alloc_model_slots(g); // s()
    crate::shell_sound::init_audio(g); // HG.l()
    crate::sprite::load_sprite_frame_default(g, 159); // l(159) — result popped
}

/// `HG.f1a/f2a/f3a/f4a = null` — drop the four serialization stream handles
/// (`ByteArrayOutputStream`, `DataOutputStream`, `ByteArrayInputStream`,
/// `DataInputStream`) shared by save/load. `load_save_times` nulls them on both
/// the success tail and the catch of each slot read (R4: one owner per handle).
pub(crate) fn clear_serialization_streams(g: &mut Game) {
    g.shell.save_buffer = None; // f1a
    g.shell.save_out = None; // f2a
    g.shell.load_buffer = None; // f3a
    g.shell.load_in = None; // f4a
}

/// `c.ac:()V` — `load_save_times`. Read the 8-byte save timestamp out of slots 3
/// and 2 (the `c.d:J` / `c.a:J` longs) when the slot store opens. Each read is a
/// faithful `try { begin_load_buffer(slot); slotTime = readLong(); } catch
/// (Exception) {}` with the four stream handles nulled afterwards either way — a
/// missing slot (`o(slot)` false) is skipped, a truncated record (readLong EOF)
/// or a null load stream is swallowed and leaves the previous timestamp. Shape
/// `[]` (no arithmetic). `c.o(int)` is `save_slot_openable` (`HG.c:(I)Z`).
///
/// Reached by `boot_engine`'s tail (the engine-build op), between `HG.g()` and
/// the switch. Off the map-load path.
pub fn load_save_times(g: &mut Game) {
    // if (o(3)) { try { HG.h(3); f265d = HG.f4a.readLong(); ...=null } catch {...=null} }
    if crate::shell_serialization::save_slot_openable(g, 3) {
        let read: Result<i64, JavaError> = (|| {
            crate::shell_serialization::begin_load_buffer(g, 3); // HG.h(3)
                                                                 // f265d = HG.f4a.readLong(): a null f4a (no record) NPEs, as in Java.
            g.shell
                .load_buffer
                .as_mut()
                .ok_or(JavaError::NullPointer)?
                .read_long()
        })();
        if let Ok(v) = read {
            g.canvas.save_time_slot3 = v; // f265d
        }
        clear_serialization_streams(g);
    }
    // if (o(2)) { try { HG.h(2); f266a = HG.f4a.readLong(); ...=null } catch {...=null} }
    if crate::shell_serialization::save_slot_openable(g, 2) {
        let read: Result<i64, JavaError> = (|| {
            crate::shell_serialization::begin_load_buffer(g, 2); // HG.h(2)
            g.shell
                .load_buffer
                .as_mut()
                .ok_or(JavaError::NullPointer)?
                .read_long()
        })();
        if let Ok(v) = read {
            g.canvas.save_time_slot2 = v; // f266a
        }
        clear_serialization_streams(g);
    }
}

// ===========================================================================
// c — menu layout writers (`f107f` scroll regions, `f108g` font slots)
//
// These are pure short-array stores the menu layout (`shell_menu::menu_layout`)
// drives; no pixels. Java recomputes `i2 * width + offset` per store, so the
// transliteration does too (`wrapping_*`; the `+0` offset keeps its `iadd`, R8).
// ===========================================================================

/// `c.a:(IIIII)V` — `set_scroll_region`. Store region `i2`'s content rectangle
/// `(i3,i4,i5,i6)` into `scroll_region_table[i2*11 + 6..=9]`. Shape
/// `[imul,iadd,i2s ×4]`.
pub fn set_scroll_region(g: &mut Game, i2: i32, i3: i32, i4: i32, i5: i32, i6: i32) {
    let t = &mut g.canvas.scroll_region_table;
    t[(i2.wrapping_mul(11).wrapping_add(6)) as usize] = i3 as i16; // (short) i3
    t[(i2.wrapping_mul(11).wrapping_add(7)) as usize] = i4 as i16;
    t[(i2.wrapping_mul(11).wrapping_add(8)) as usize] = i5 as i16;
    t[(i2.wrapping_mul(11).wrapping_add(9)) as usize] = i6 as i16;
}

/// `c.c:(IZ)V` — `set_scroll_active`. Set region `i2`'s active flag
/// (`scroll_region_table[i2*11 + 5]`) to 1 (true) or 0 (false).
pub fn set_scroll_active(g: &mut Game, i2: i32, z2: bool) {
    let idx = i2.wrapping_mul(11).wrapping_add(5) as usize;
    g.canvas.scroll_region_table[idx] = i16::from(z2); // 1 / 0
}

/// `c.c:(IIIIII)V` — `set_scroll_region_bounds`. Store region `i2`'s outer
/// rectangle + style (`scroll_region_table[i2*11 + 0..=4]`) then mark it active.
/// Shape `[imul,iadd,i2s ×5]`.
pub fn set_scroll_region_bounds(
    g: &mut Game,
    i2: i32,
    i3: i32,
    i4: i32,
    i5: i32,
    i6: i32,
    i7: i32,
) {
    {
        let t = &mut g.canvas.scroll_region_table;
        t[(i2.wrapping_mul(11).wrapping_add(0)) as usize] = i3 as i16;
        t[(i2.wrapping_mul(11).wrapping_add(1)) as usize] = i4 as i16;
        t[(i2.wrapping_mul(11).wrapping_add(2)) as usize] = i5 as i16;
        t[(i2.wrapping_mul(11).wrapping_add(3)) as usize] = i6 as i16;
        t[(i2.wrapping_mul(11).wrapping_add(4)) as usize] = i7 as i16;
    }
    set_scroll_active(g, i2, true); // c(i2, true)
}

/// `c.f:(III)V` — `set_font_slot`. Store font slot `i2`'s `(dx, dy)` offset (and
/// a constant 0) into `font_offset_table[i2*3 + 0..=2]`. Shape
/// `[imul,iadd,i2s, imul,iadd,i2s, imul,iadd]` (the last store is a constant 0).
pub fn set_font_slot(g: &mut Game, i2: i32, i3: i32, i4: i32) {
    let t = &mut g.canvas.font_offset_table;
    t[(i2.wrapping_mul(3).wrapping_add(0)) as usize] = i3 as i16;
    t[(i2.wrapping_mul(3).wrapping_add(1)) as usize] = i4 as i16;
    t[(i2.wrapping_mul(3).wrapping_add(2)) as usize] = 0;
}

/// `c.a:(IIIII)V` — set scroll region `n`'s current *view* bounds (cols 6..=9 of its
/// 11-short record: x, y, w, h). The conversation paint (`c.t`/`c.s`) sets the text
/// region (9) / choice region (10) this way each frame. Shape `[imul,iadd,i2s]×4`.
pub fn set_scroll_region_view(g: &mut Game, n: i32, x: i32, y: i32, w: i32, h: i32) {
    let t = &mut g.canvas.scroll_region_table;
    t[(n.wrapping_mul(11).wrapping_add(6)) as usize] = x as i16;
    t[(n.wrapping_mul(11).wrapping_add(7)) as usize] = y as i16;
    t[(n.wrapping_mul(11).wrapping_add(8)) as usize] = w as i16;
    t[(n.wrapping_mul(11).wrapping_add(9)) as usize] = h as i16;
}

/// `c.b:(II)V` — set scroll region `n`'s col-10 short (the region's scroll-limit /
/// pad). Shape `[imul,iadd,i2s]`.
pub fn set_scroll_region_pad(g: &mut Game, n: i32, v: i32) {
    let t = &mut g.canvas.scroll_region_table;
    t[(n.wrapping_mul(11).wrapping_add(10)) as usize] = v as i16;
}

/// `c.r:()V` — `compute_conversation_region`. Derive the dialogue text region from
/// the portrait-frame corner sprites (`sprite_meta[1617/1622/1618/1623]`) and the
/// frame margins (`[1607]`/`[1387]`) inside the screen (`aC`×`l`): the origin
/// (`aj`,`au`) inset by 8/5 and the window (`r`×`z`) inside the margins; the speaker
/// name id `n` resets to -1. Numeric shape (R8): the two `idiv`s, the `>>1`, the
/// `2*aj+16` / `…+2*au+9` insets. The `r`/`z` use the pre-inset `aj`/`au`.
pub fn compute_conversation_region(g: &mut Game) {
    let b = &g.canvas.sprite_meta;
    let aj = ishr(java_div(b[1617] as i32, b[1622] as i32).unwrap(), 1); // b[1617]/b[1622] >> 1
    let au = java_div(b[1618] as i32, b[1623] as i32).unwrap(); // b[1618]/b[1623]
    let m1607 = b[1607] as i32;
    let m1387 = b[1387] as i32;
    // r = aC - (2*aj + 8 + 8);  z = l - (b[1607]+b[1387]+2*au+5+4);
    g.canvas.conversation_region_w = g
        .canvas
        .screen_width
        .wrapping_sub(aj.wrapping_mul(2).wrapping_add(8).wrapping_add(8));
    g.canvas.conversation_region_h = g.canvas.screen_height.wrapping_sub(
        m1607
            .wrapping_add(m1387)
            .wrapping_add(au.wrapping_mul(2))
            .wrapping_add(5)
            .wrapping_add(4),
    );
    g.canvas.conversation_region_x = aj.wrapping_add(8); // aj += 8
    g.canvas.conversation_region_y = au.wrapping_add(5); // au += 5
    g.canvas.conversation_name_id = -1; // n = -1
}

/// `c.a:(I)Ljava/lang/String;` — `dialogue_text`, the DIALOGUE-table text lookup.
/// Dialogue ids decode the raw per-id bytes staged by `c.o:()V`; ids outside tables
/// 1..3 fall back to [`localized_text`](crate::shell_localization::localized_text).
pub fn dialogue_text(g: &mut Game, n: i32) -> String {
    let n2 = ishr(n & 0xFF_0000, 16).wrapping_sub(1); // ((n & 0xFF0000) >> 16) - 1
    if !(0..3).contains(&n2) {
        return crate::shell_localization::localized_text(g, n);
    }
    let Some(raw) = g.canvas.text_cache.get(&n).cloned() else {
        return "lol :D".to_string();
    };
    match g.canvas.text_encoding_mode {
        0 => string_latin1(&raw).replace('\r', "\n"),
        1 => {
            let mut units = Vec::with_capacity(raw.len() / 2);
            let mut i2 = 0i32;
            while i2 < raw.len() as i32 - 1 {
                let hi = (raw[i2.wrapping_add(1) as usize] as i32) & 0xFF;
                let lo = (raw[i2 as usize] as i32) & 0xFF;
                units.push((ishl(hi, 8) | lo) as u16);
                i2 = i2.wrapping_add(2);
            }
            String::from_utf16_lossy(&units).replace('\r', "\n")
        }
        2 => {
            let len = raw.len() as i32;
            let mut framed = Vec::with_capacity(raw.len() + 2);
            framed.push(((len as u32) >> 8) as i8);
            framed.push(len as i8);
            framed.extend_from_slice(&raw);
            read_utf(&framed)
                .map(|s| s.replace('\r', "\n"))
                .expect("Java null dialogue text after caught readUTF failure")
        }
        _ => panic!("Java null dialogue text for an unknown encoding mode"),
    }
}

/// The interaction-initiated speaker-name block from `c.a:(II[I)V`: resolve the
/// target's aliased master-table row, select its descriptor, and use descriptor
/// column 0 when one exists. Direct indexing retains retail's throwing behavior for
/// a stale target or malformed descriptor.
fn resolve_interaction_conversation_speaker(g: &mut Game) {
    let name = {
        let er = g.world.entities[g.canvas.interaction_target_id as usize];
        crate::world::entity_descriptor(g, crate::world::entity_row(g, er))
            .map(|descriptor| descriptor[0])
    };
    if let Some(name) = name {
        g.canvas.conversation_name_id = name;
    }
}

/// `c.a:(II[I)V` — `start_conversation`. Open (or advance to) a scrolling dialogue
/// line: word-wrap `dialogue_text(n2)` to the region width into `conversation_text`,
/// configure the text scroll region (9), tally the choice content height (`G`), open
/// the conversation (`in_conversation`/`q`), block the owning script slot
/// (`active_scripts[slot][0] = 2` so `run_scripts` returns until the player advances),
/// set the speaker (`an = n`), and arm the auto-advance grace timer. Reused by every
/// dialogue line; the choice list (`conversation_choices`) is empty for a narration
/// line (the increment-29 headline). Shape (R8): the `by * len + 10` height tally +
/// the `15 + [1695]` / `10 + [1695]` pads.
pub fn start_conversation(g: &mut Game, n: i32, n2: i32, slot: Option<usize>, clock: &dyn Clock) {
    set_font_slot(g, 10, -2, 0); // c.f(10, -2, 0)
    if g.canvas.conversation_name_id < 0 {
        if g.canvas.interaction_mode_b == 1 && g.canvas.interaction_target_id >= 0 {
            resolve_interaction_conversation_speaker(g);
        }
        if g.canvas.conversation_name_id < 0 {
            g.canvas.conversation_name_id = 0;
        }
    }
    let font2 = g.canvas.fonts[2].expect("fonts[2] populated (HG.m2a / injected)");
    let text = dialogue_text(g, n2);
    let width = g.canvas.conversation_region_w; // r
    g.canvas.conversation_text = crate::shell_text::word_wrap(&text, font2, width, 0);
    let (aj, au, r, z) = (
        g.canvas.conversation_region_x,
        g.canvas.conversation_region_y,
        g.canvas.conversation_region_w,
        g.canvas.conversation_region_h,
    );
    set_scroll_region_bounds(g, 9, aj, au, r, z, 113); // c.c(9, aj, au, r, z, 113)
    set_font_slot(g, 9, 0, -2); // c.f(9, 0, -2)
    let m1695 = g.canvas.sprite_meta[1695] as i32;
    set_scroll_region_pad(g, 9, 15i32.wrapping_add(m1695)); // c.b(9, 15 + b[1695])
                                                            // G = 0; for each choice: G += by * choice.length + 10;
    let by = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
    let mut content = 0i32;
    for choice in &g.canvas.conversation_choices {
        content = content.wrapping_add(by.wrapping_mul(choice.len() as i32).wrapping_add(10));
    }
    g.canvas.conversation_choice_index = 0; // az = 0
    g.canvas.in_conversation = true; // q = true
    g.canvas.conversation_slot = slot; // c = nArray (None = the world-talk null)
    g.canvas.conversation_scroll_i = 0; // i = 0
    g.canvas.conversation_speaker = n; // an = n
    if let Some(slot) = slot {
        g.canvas.active_scripts[slot][0] = 2; // c.c[0] = 2 (block the slot)
    }
    content = content.wrapping_add(10i32.wrapping_add(m1695)); // G += 10 + b[1695]
    g.canvas.conversation_content_height = content;
    g.canvas.conversation_choice_mode = false; // B = false
                                               // if (c != null && o) b = now + 500 else b = -1;  (the fire-press grace timer;
                                               // a world-talk line - the null slot - never arms it)
    if slot.is_some() && g.canvas.script_gate_o {
        g.canvas.conversation_advance_after = clock.current_time_millis().wrapping_add(500);
    } else {
        g.canvas.conversation_advance_after = -1;
    }
}

/// `c.H:()V` — `conversation_advance`. Dismiss the current dialogue line: re-arm the
/// owning script slot (`active_scripts[slot][0] = 1`, so `run_scripts` runs the next
/// opcode next frame — the script decides the next line / a choice / the end), close
/// the conversation (`in_conversation`/`q` off), and clear the choices. The world-talk
/// tail `if (e) n = -1; e = false;` resets the speaker name (`conversation_name_id`)
/// when the line came from a world interaction (`dialogue_from_world_e`); the D36
/// dormant-false was retired in batch 6, so the tail runs live.
pub fn conversation_advance(g: &mut Game) {
    if let Some(slot) = g.canvas.conversation_slot {
        g.canvas.active_scripts[slot][0] = 1; // c.c[0] = 1 (re-arm)
    }
    g.canvas.in_conversation = false; // q = false
    g.canvas.conversation_choices.clear(); // a.removeAllElements()
    g.canvas.conversation_slot = None; // c = null
                                       // if (e) n = -1; e = false; — the world-talk line resets the speaker name
                                       // (the D36 dormant-false retired in batch 6: the talk interaction sets e).
    if g.canvas.dialogue_from_world_e {
        g.canvas.conversation_name_id = -1;
    }
    g.canvas.dialogue_from_world_e = false;
}

/// `c.f:(I)V` — `choice_append`. The trigger-script opcode-49 action: resolve the
/// dialogue string for id `n` ([`dialogue_text`], `c.a(n)`) and append it as a
/// selectable choice option ([`choice_append_string`], `c.a(String)`). The choices
/// accrue BEFORE the opcode-50 line that opens the conversation, so the prompt line
/// paints in reading mode with the list already built (`conversation_choices`).
pub fn choice_append(g: &mut Game, n: i32) {
    let text = dialogue_text(g, n); // c.a(n)
    choice_append_string(g, &text); // c.a(c.a(n))
}

/// `c.a:(Ljava/lang/String;)V` — `choice_append_string`. Word-wrap `string` (font 2)
/// to the choice column width `conversation_region_w - (sprite_meta[1683] + 16)` (`r`
/// less the bullet inset) into a `String[]` line block and append it to the choice
/// list ([`Game::conversation_choices`], the typed view of the Java Object-Vector
/// `c.a`/`HG.a` — D45; the `String[]` elements, one per dialogue choice). Shape (R8):
/// the `b[1683] + 16` inset.
fn choice_append_string(g: &mut Game, string: &str) {
    let font = g.canvas.fonts[2].expect("fonts[2] populated (HG.m2a / injected)"); // a[2]
    let n = (g.canvas.sprite_meta[1683] as i32).wrapping_add(16); // b[1683] + 16
    let width = g.canvas.conversation_region_w.wrapping_sub(n); // r - n
    let wrapped = crate::shell_text::word_wrap(string, font, width, 0); // HG.a(string, a[2], r - n, 0)
    g.canvas.conversation_choices.push(wrapped); // a.addElement(...)
}

/// `c.a:(Z)I` (jadx `m70a`) — `menu_header_height`. Derive the menu title-bar /
/// content-top height from the sprite metric `sprite_meta[1629]` and the font-2
/// glyph height (`(byte)((font_metrics[2] >> 16) & 255)`), optionally adding a
/// header band when `z2`. Shape `[ishr, iand, i2b, iadd, iadd, iadd]`. Low
/// confidence (the exact composition is a layout heuristic).
pub fn menu_header_height(g: &Game, z2: bool) -> i32 {
    let mut i2 = g.canvas.sprite_meta[1629] as i32; // int i2 = f175b[1629]
                                                    // byte b2 = (byte)((f[2] >> 16) & 255);
    let b2 = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32; // widen for arithmetic
    if b2 > i2 {
        i2 = b2;
    }
    if z2 {
        i2 = i2.wrapping_add(b2.wrapping_add(6)); // i2 += b2 + 6
    }
    i2.wrapping_add(6) // return i2 + 6
}

/// `c.a:(Ljava/lang/String;Ljava/lang/String;II)V` — `show_message_box`. Open the
/// modal message box: word-wrap `body` (font 2) to the panel width, keep `header`,
/// compute the panel geometry (height clamped to `[screen/4, 2*screen/3]`, top
/// vertically centred), activate the header (region 8) + body (region 7) scroll
/// regions, set the box's soft-key `menu_action` ids (`i2`/`i3`; `106` = no
/// action), and raise `in_message_box`. The `pause_key_armed` (jadx `f207A`)
/// numeric-prompt flag is cleared — this is a plain box. Reached from the
/// dialogue / inventory / menu-action screens (later increments); ported now so the
/// message box is complete. Numeric shape (R8, `just numeric-shape --show
/// c.a:(Ljava/lang/String;Ljava/lang/String;II)V`): the `(screen-5)-5` width, the
/// `>>16 & 255` `(byte)` glyph height, the `screen/4` / `(screen*2)/3` clamps.
///
/// The `@x`/`@1` placeholder-line resets (`spinner_count_line`/`spinner_price_line` =
/// -1) are the numeric-spinner state now read by `paint_message_box`'s `f207A`
/// substitution (inc-40-A); a plain box clears them so it never substitutes.
pub fn show_message_box(g: &mut Game, body: &str, header: &str, i2: i32, i3: i32) {
    g.canvas.pause_key_armed = false; // f207A = false
    g.canvas.spinner_count_line = -1; // ay = -1 (the @x quantity placeholder line)
    g.canvas.spinner_price_line = -1; // f218T = -1 (the @1 price placeholder line)
    let font2 = g.canvas.fonts[2].expect("fonts[2] populated (HG.m2a / injected)"); // f100a[2]
    let width = g.canvas.screen_width.wrapping_sub(5).wrapping_sub(5); // (aC - 5) - 5
    g.canvas.message_box_body = crate::shell_text::word_wrap(body, font2, width, 0);
    g.canvas.message_box_header = header.to_string();
    // int length = ((byte)((f[2] >> 16) & 255)) * f208c.length + 4;
    let line_h = ((ishr(g.canvas.font_metrics[2], 16) & 255) as i8) as i32;
    let length = line_h
        .wrapping_mul(g.canvas.message_box_body.len() as i32)
        .wrapping_add(4);
    let l = g.canvas.screen_height; // l
    let mut i4 = length;
    if length < ishr(l, 2) {
        i4 = ishr(l, 2); // i4 = l >> 2 (minimum height)
    } else if i4 > java_div(l.wrapping_mul(2), 3).unwrap() {
        i4 = java_div(l.wrapping_mul(2), 3).unwrap(); // i4 = (l * 2) / 3 (maximum)
    }
    let i5 = line_h.wrapping_add(3); // header band height
                                     // f213a = i4 + i5 + f175b[1486] + 3 + 2;
    g.canvas.message_box_height = i4
        .wrapping_add(i5)
        .wrapping_add(g.canvas.sprite_meta[1486] as i32)
        .wrapping_add(3)
        .wrapping_add(2);
    // f214j = (l - f213a) >> 1;
    g.canvas.message_box_top = ishr(l.wrapping_sub(g.canvas.message_box_height), 1);
    let top = g.canvas.message_box_top;
    let w5 = g.canvas.screen_width.wrapping_sub(5).wrapping_sub(5); // (aC - 5) - 5
                                                                    // c(8, 5, f214j+2, (aC-5)-5, i5+5, 532) — the header region.
    set_scroll_region_bounds(g, 8, 5, top.wrapping_add(2), w5, i5.wrapping_add(5), 532);
    // c(7, 5, f214j+i5+2, (aC-5)-5, i4+5, 33) — the body region (33 = active + wrap).
    set_scroll_region_bounds(
        g,
        7,
        5,
        top.wrapping_add(i5).wrapping_add(2),
        w5,
        i4.wrapping_add(5),
        33,
    );
    set_font_slot(g, 8, -2, 0); // f(8, -2, 0)
    g.canvas.soft_key_left_action = i2; // L = i2
    g.canvas.soft_key_right_action = i3; // aB = i3
    g.canvas.in_message_box = true; // f206t = true
}

/// `c.b:(IIII)V` — `show_message_box_localized`. The by-id variant: resolve the
/// body/header from the localized text table (`localized_text`, jadx `m9a`) then
/// open the box via [`show_message_box`]. Reached from the same screens.
pub fn show_message_box_localized(g: &mut Game, i2: i32, i3: i32, i4: i32, i5: i32) {
    let body = crate::shell_localization::localized_text(g, i2); // HG.m9a(i2)
    let header = crate::shell_localization::localized_text(g, i3); // HG.m9a(i3)
    show_message_box(g, &body, &header, i4, i5);
}

/// `c.a:(Ljava/lang/String;Ljava/lang/String;IIIII)V` — `show_quantity_box`, the
/// QUANTITY-SPINNER variant of the message box. Opens the plain box via
/// [`show_message_box`] (`body`/`header`, confirm arm `i2`, cancel arm `i3`), then arms the
/// numeric-spinner state on top: raise `pause_key_armed` (`f207A`, the `Y`/`af` numeric-
/// entry + `paint_message_box` `@1`/`@x`-substitution guard), latch the value range
/// `[i4, i5]` (`spinner_min`/`spinner_max`) with the current value seeded to the MINIMUM
/// (`spinner_value = spinner_min`), clear the digit buffer (`spinner_input_buffer`), stash
/// the per-unit base value `i6` (`spinner_base_value`), and scan the word-wrapped body
/// (`message_box_body`) for the `@1` (price) and `@x` (count) placeholder LINE indices
/// (`spinner_price_line`/`spinner_count_line`). The range/base/placeholder state is now
/// read by the ported `+`/`-` entry ([`crate::input::message_box_input`], `af`) and the
/// `paint_message_box` `f207A` substitution (inc-40-A). Numeric shape `[iinc]` (the scan
/// loop counter).
///
/// Reached by `menu_action(13)` (the stackable-DROP count prompt → confirm arm 26) and
/// `menu_action(22)` (the TRADE sell/give value+quantity prompts → arms 23/25/29).
#[allow(clippy::too_many_arguments)] // mirrors the 7-parameter Java `c.a:(String,String,IIIII)V`
pub fn show_quantity_box(
    g: &mut Game,
    body: &str,
    header: &str,
    i2: i32,
    i3: i32,
    i4: i32,
    i5: i32,
    i6: i32,
) {
    show_message_box(g, body, header, i2, i3); // c.a(str, str2, i2, i3)
    g.canvas.pause_key_armed = true; // f207A = true
    g.canvas.spinner_min = i4; // ar = i4 (range minimum)
    g.canvas.spinner_max = i5; // f215K = i5 (range maximum)
    g.canvas.spinner_value = i4; // f216O = ar (the spinner starts at the minimum)
    g.canvas.spinner_input_buffer = String::new(); // f210b = "" (empty digit buffer)
    g.canvas.spinner_base_value = i6; // f217W = i6 (per-unit price base)
                                      // for (i7 = 0; i7 < f208c.length; i7++) — scan the body lines for the @1 (price)
                                      // and @x (count) placeholders, latching their indices for paint_message_box.
    for i7 in 0..g.canvas.message_box_body.len() {
        if g.canvas.message_box_body[i7].contains("@1") {
            g.canvas.spinner_price_line = i7 as i32; // f218T = i7
        } else if g.canvas.message_box_body[i7].contains("@x") {
            g.canvas.spinner_count_line = i7 as i32; // ay = i7
        }
    }
}

/// `c.c:(III)V` — `set_dialog_context`. Stash the message-box dialogue RESUME context
/// (`dialog_resume_slot` = `M`, `dialog_resume_r` = `R`, `dialog_resume_ag` = `ag`) for
/// the soft-key `menu_action` arms to pick up after the box is dismissed. Opcode 2
/// passes the blocked script slot as `n` (and 0/0), so the 103/104/105 resume can push
/// the player's answer onto that slot and re-arm it. Shape `[]`.
pub fn set_dialog_context(g: &mut Game, n: i32, n2: i32, n3: i32) {
    g.canvas.dialog_resume_slot = n; // M = n
    g.canvas.dialog_resume_r = n2; // R = n2
    g.canvas.dialog_resume_ag = n3; // ag = n3
}

/// `c.I:()V` — `enter_pause`. Enter the paused state: while in a real screen
/// (`game_state > 3` — the menu/world states), latch `paused` (the `Y` toggle has
/// already flipped it; `hideNotify` reaches here too), then quiet the audio —
/// [`crate::shell_sound::pause_all_sounds`] (`HG.p`) when a music context is active
/// (`test_context(1)`), else [`crate::shell_sound::stop_all_sounds`] (`HG.k`).
/// Numeric shape `[]` (pure control flow). Threads a `&dyn Clock` for the pause
/// timestamp `pause_all_sounds` records (D9).
pub fn enter_pause(g: &mut Game, clock: &dyn Clock) {
    if g.canvas.game_state > 3 {
        g.canvas.paused = true; // if (I > 3) y = true;
    }
    if crate::shell_sound::test_context(g, 1) {
        crate::shell_sound::pause_all_sounds(g, clock); // HG.p()
    } else {
        crate::shell_sound::stop_all_sounds(g); // HG.k()
    }
}

/// `c.a:()V` (jadx `m135a`) — `resume`. Leave the paused state: clear `paused`,
/// resume the paused audio ([`crate::shell_sound::resume_all_sounds`], `HG.f` —
/// shifting each channel's expiry by the pause gap), and zero the paused cheat-code
/// accumulator (`e = 0`). Numeric shape `[]`. Threads a `&dyn Clock` for the resume
/// gap `resume_all_sounds` computes (D9).
pub fn resume(g: &mut Game, clock: &dyn Clock) {
    g.canvas.paused = false; // y = false
    crate::shell_sound::resume_all_sounds(g, clock); // HG.f()
    g.canvas.cheat_code_accum = 0; // e = 0L
}

/// `c.run:()V` (one iteration) — the main-loop tick body, and the single frame-drive
/// entry the native host runs each frame. In order: service the input controller
/// `process_input_actions` (`c.Y`, which sets the movement-intent flags in its world
/// case-6 arm), then, when not paused, `update_by_state` (`c.ag`, whose case 6 consumes
/// those flags via `world_step`), then the tail: the deferred-sound flush
/// (`if (HG.f22b) HG.a()`) and the owed paint (`repaint(); serviceRepaints()` ⇒ the
/// composed canvas [`crate::world_paint::paint`], serviced synchronously under the
/// single-threaded serial model, R9). After paint, the retail loop advances and wraps
/// `frame_counter`; the native shell owns only the 110 ms wall-clock pacing.
///
/// **Load-thread pump (D6).** Java spawns the level load off-thread
/// (`new Thread(c.a).start()` in the New-Game / map-change [`crate::shell_menu::menu_action`]
/// arms and the boot slide-show); while it runs the paint loop shows the loading
/// frames. The single-threaded transliteration collapses that thread: when a spawn
/// armed [`crate::game::Canvas::load_task_active`], the tick runs the whole task
/// ([`crate::level_load_task::run`]) to completion **before** the frame body, so the
/// world is constructed and `game_state` reaches 6 in one pump — the intervening
/// state-3 loading frames are not separately painted (a recorded consequence of the
/// thread collapse, the same collapse as `d.run`).
///
/// Split into a single tick (like `d.run` ⇒ `run_tick`) so the frame is testable; the
/// infinite `while (c.k)` loop wrapper is a host concern. This is the frame that
/// connects the input producer (`process_input_actions`) to the movement consumer
/// (`update_by_state` → `world_step` → `player_move_tick`) and the paint.
///
/// **Signature (D40).** The native host adopts `main_loop_tick(game, gfx, clock)`: it
/// feeds key events through `key_pressed`/`key_released` before the tick (as it does
/// today), then calls this once per frame with its framebuffer `Graphics` and a
/// [`Clock`]. The clock threads `System.currentTimeMillis()` into the deferred-sound
/// flush and the load task's music tail (D9); the paint reuses the host's `Graphics`.
pub fn main_loop_tick(g: &mut Game, gfx: &mut Graphics, clock: &dyn Clock) {
    // The host pump of the spawned level-load thread (D6). Run once, at frame top.
    if g.canvas.load_task_active {
        crate::level_load_task::run(g, clock); // new Thread(c.a).start() → run()
        g.canvas.load_task_active = false;
    }

    crate::input::process_input_actions(g, clock); // c.Y()
    if !g.canvas.paused {
        update_by_state(g, clock); // this.ag()
    }
    // if (HG.b) { HG.a(); } — flush a deferred sound (the id-route mode `f22b`).
    if g.shell.audio_defer_mode {
        crate::shell_sound::flush_deferred_sound(g, clock); // HG.a()
    }
    // this.repaint(); this.serviceRepaints(); — the owed paint, serviced synchronously
    // (R9). The 110 ms Thread.sleep remains native-shell pacing.
    crate::world_paint::paint(g, gfx);
    advance_frame_counter(g);
}

/// The observable per-frame tail of `c.run`: advance the animation/simulation counter
/// after paint and wrap 100000 to zero. The host owns the surrounding loop and sleep.
fn advance_frame_counter(g: &mut Game) {
    g.canvas.frame_counter = g.canvas.frame_counter.wrapping_add(1);
    if g.canvas.frame_counter == 100000 {
        g.canvas.frame_counter = 0;
    }
}

/// `c.ag:()V` — `update_by_state`. The run-loop state-update step. Dispatches on
/// `game_state`: states 3/5 (and any other) are no-ops (Java `case 3: case 5:
/// default: return`); the boot slide-show (1) advances the two `/s0N` slides on
/// the 3-second timer (a load failure still advances — the bytecode's shared
/// `as++` after the catch, a jadx mis-nest in the G-30 zone), spawns the deferred
/// boot op after slide 2, and hands off to state 5 / menu 17 one second after the
/// load hits 100%; the intro show (2) walks `/sNN` with the one-shot sprite-159
/// fallback then menu 0; the app exit (4) raises the host destroy flag; **state 6
/// is the in-world step** ([`world_step`]).
pub fn update_by_state(g: &mut Game, clock: &dyn Clock) {
    match g.canvas.game_state {
        1 => {
            let now = clock.current_time_millis();
            if (now >= g.canvas.slide_timer_ms + 3000 || g.canvas.slide_timer_ms == 0)
                && g.canvas.slide_index < 2
            {
                g.canvas.slide_timer_ms = now;
                // try { b = Image.createImage("/s0" + as + ".png"); } catch {}
                let path = format!("/s0{}.png", g.canvas.slide_index);
                if let Some(bytes) = g.shell.resources.get(&path).cloned() {
                    if let Ok(img) = gothic_me::create_image(&bytes) {
                        g.canvas.splash_image = Some(img);
                    }
                }
                // as++ — the bytecode advances on BOTH paths (the jadx break is
                // the G-30-zone artifact).
                g.canvas.slide_index += 1;
                if g.canvas.slide_index == 2 {
                    g.canvas.slide_timer_ms = 0;
                    // f103a = new b(); f103a.a(HG.f54a, 1); new Thread(f103a).start();
                    crate::level_load_task::configure_deferred_op(g, 1);
                    g.canvas.load_task_active = true; // the host pump runs it next tick
                    g.canvas.boot_menu_at = -1;
                }
            }
            if !g.canvas.load_task_constructed || g.level_load_task.progress_percent < 100 {
                return;
            }
            if g.canvas.boot_menu_at < 0 {
                g.canvas.boot_menu_at = clock.current_time_millis() + 1000;
            }
            if g.canvas.boot_menu_at < clock.current_time_millis() {
                set_state(g, 5, clock); // g(5)
                g.shell.hud_overlay_active = true; // HG.l = true
                crate::shell_menu::set_menu_state(g, 17); // HG.g(17)
            }
        }
        2 => {
            let now = clock.current_time_millis();
            if now >= g.canvas.slide_timer_ms + 3000 || g.canvas.slide_timer_ms == 0 {
                g.canvas.slide_timer_ms = now;
                let path = if g.canvas.slide_index < 10 {
                    format!("/s0{}.png", g.canvas.slide_index)
                } else {
                    format!("/s{}.png", g.canvas.slide_index)
                };
                let loaded = g
                    .shell
                    .resources
                    .get(&path)
                    .cloned()
                    .and_then(|b| gothic_me::create_image(&b).ok());
                match loaded {
                    Some(img) => {
                        g.canvas.splash_image = Some(img);
                        g.canvas.slide_index += 1;
                    }
                    None => {
                        // catch (Exception): the one-shot 159 fallback, then menu 0.
                        if g.canvas.slide_fallback_used {
                            g.canvas.splash_image = None;
                            set_state(g, 5, clock);
                            crate::shell_menu::set_menu_state(g, 0);
                            g.shell.hud_overlay_active = true;
                        } else {
                            crate::sprite::load_sprite_frame_default(g, 159); // l(159)
                                                                              // b = f177a[159][0] — the loading sprite as the slide.
                            g.canvas.splash_image = g
                                .canvas
                                .sprite_frames
                                .get(159)
                                .and_then(|r| r.as_ref())
                                .and_then(|r| r.first())
                                .and_then(|s| s.clone());
                            g.canvas.slide_fallback_used = true;
                            g.canvas.slide_index += 1;
                        }
                    }
                }
            }
        }
        4 => {
            // HG.f55a.destroyApp(false) — the host destroy flag (the D35 pattern).
            g.canvas.app_destroy_requested = true;
        }
        6 => world_step(g, clock),
        _ => {} // cases 3/5/default: return (no-op)
    }
}

/// `c.ag` case 6 — the in-world per-frame step, under the HUD/menu guard
/// (`!hud_overlay_active || current_menu_id > 17`). Runs, in order: `L()`
/// ([`run_scripts`], the active-trigger script driver), the AI sim `w()`
/// ([`crate::npc::update_npcs`], gated by no active message box / conversation),
/// **`Z()` = [`crate::world::player_move_tick`]**, then the per-frame world builders
/// `k()`/`x()`/`i()`/`p()` ([`update_camera`], [`update_projectiles`],
/// [`update_particles`], [`update_spells`]). On the common walk/fight path
/// none of these reach a boundary — the trigger/projectile/status drivers no-op over a
/// fresh world's inactive tables, and the camera + the particle-timer expiry run their
/// ported bodies — so a running game advances a full frame through here.
fn world_step(g: &mut Game, clock: &dyn Clock) {
    if !g.shell.hud_overlay_active || g.shell.current_menu_id > 17 {
        run_scripts(g, clock); // c.L()
        if !g.canvas.in_message_box && !g.canvas.in_conversation {
            // Java `void`; the returned per-tick stats are a test-only decomposition.
            let _ = crate::npc::update_npcs(g, clock); // c.w()
        }
        crate::world::player_move_tick(g, clock); // c.Z()
        update_camera(g); // c.k()
        update_projectiles(g, clock); // c.x()
        update_particles(g); // c.i()
        update_spells(g, clock); // c.p()
    }
}

/// `c.L:()V` — `run_scripts`. When the loaded map has triggers
/// (`triggers`/`c.t` non-empty), walk the four active script slots (`active_scripts`/
/// `c.k`) top-down (`for n = 4; --n >= 0`) and run the trigger byte-script
/// ([`run_script_action`], `c.g([I,I)`) for every armed slot (`col0 != 0`). A fresh
/// world arms no slot, so nothing runs. Shape `[]` (the driver; the interpreter's
/// arithmetic lives in [`run_script_action`]). `pub` so the conversation/script headline gate
/// can drive the true dispatch (`c.L`) directly, the way `world_step` (`c.ag`) does.
pub fn run_scripts(g: &mut Game, clock: &dyn Clock) {
    if !g.canvas.trigger_table.is_empty() {
        for n in (0..4usize).rev() {
            if g.canvas.active_scripts[n][0] != 0 {
                run_script_action(g, n as i32, clock); // c.g(k[n], n)
            }
        }
    }
}

/// Opcode 55: charge the selected LP-training step, choose the next script PC, and
/// clear the transient menu inputs. Integer arithmetic is explicitly wrapping to
/// retain JVM `int` behavior on malformed scripts/state.
fn script_training_commit(g: &mut Game, pc: &mut i32, op1: i32, op2: i32, op3: i32) {
    if g.canvas.conversation_choice_index < g.canvas.training_option_count_m
        && g.canvas.training_outcome_at == -1
    {
        let gain_scale = if g.canvas.training_stat_av == 2 || g.canvas.training_stat_av == 3 {
            2
        } else {
            1
        };
        let mut lp_cost = 1i32;
        let mut index = 0i32;
        while index < g.canvas.conversation_choice_index {
            if lp_cost == 1 {
                lp_cost = 5;
            } else {
                lp_cost = lp_cost.wrapping_add(5);
            }
            index = index.wrapping_add(1);
        }
        let lp_paid = lp_cost.wrapping_mul(g.canvas.training_tier_ac);
        let item_paid = lp_cost
            .wrapping_mul(g.canvas.training_item_factor_aq)
            .wrapping_mul(g.canvas.training_tier_ac);
        let god_mode = g.canvas.god_mode;
        crate::world::apply_stat_delta(
            g.canvas.training_stat_av,
            lp_cost.wrapping_mul(gain_scale),
            true,
            false,
            &mut g.canvas.player_state,
            god_mode,
        );
        crate::world::apply_stat_delta(
            24,
            lp_paid.wrapping_neg(),
            true,
            false,
            &mut g.canvas.player_state,
            god_mode,
        );
        if g.canvas.training_item_factor_aq > 0 {
            if g.canvas.training_cost_item_v > 0 {
                let packed = ((g.canvas.training_cost_item_v as i16 as i32) & 0xFFFF) | 0x20000;
                take_item(g, packed, item_paid);
            } else {
                let _ = add_gold(g, item_paid.wrapping_neg());
            }
        }
        g.canvas.training_just_paid_w = true;
    }

    if g.canvas.training_outcome_at == 1 {
        *pc = op2;
        g.canvas.training_just_paid_w = false;
    } else if g.canvas.training_outcome_at == 2 {
        *pc = op3;
        g.canvas.training_just_paid_w = false;
    } else if g.canvas.conversation_choice_index >= g.canvas.training_option_count_m
        || g.canvas.training_outcome_at == 0
    {
        *pc = op1;
        g.canvas.training_just_paid_w = false;
    } else {
        *pc = g.canvas.script_scratch_ah;
    }
    g.canvas.training_outcome_at = -1;
    g.canvas.training_stat_av = -1;
    g.canvas.training_cost_item_v = -1;
    g.canvas.training_item_factor_aq = 0;
}

/// Opcode 54: derive the current training tier, append every affordable 1/5/10
/// step, and open prompt 471 (or 472 after a successful purchase). `false` means
/// the no-LP/no-cost result was recorded and the interpreter should continue in
/// the same tick; `true` means a conversation now blocks the script slot.
fn script_training_menu(
    g: &mut Game,
    slot: usize,
    stat: i32,
    cost_item: i32,
    item_factor: i32,
    clock: &dyn Clock,
) -> bool {
    g.canvas.training_stat_av = stat;
    g.canvas.training_cost_item_v = cost_item;
    g.canvas.training_item_factor_aq = item_factor;
    let stat_now = player_stat(g, stat, true);
    let stat_scale = if stat == 2 || stat == 3 { 2 } else { 1 };
    let base = if stat == 2 {
        50i32.wrapping_add(g.canvas.player_state[18].wrapping_mul(10))
    } else {
        0
    };
    let delta = stat_now.wrapping_sub(base);
    let tier = if delta >= 80i32.wrapping_mul(stat_scale) {
        4
    } else if delta >= 65i32.wrapping_mul(stat_scale) {
        3
    } else if delta >= 50i32.wrapping_mul(stat_scale) {
        2
    } else {
        1
    };
    g.canvas.training_tier_ac = tier;
    if g.canvas.player_state[19] < tier {
        g.canvas.training_outcome_at = if g.canvas.training_just_paid_w { 0 } else { 1 };
        return false;
    }

    let mut held = 0i32;
    if item_factor > 0 {
        held = if cost_item > 0 {
            item_count(g, 2, cost_item)
        } else {
            g.canvas.player_state[46]
        };
        if held < item_factor {
            g.canvas.training_outcome_at = if g.canvas.training_just_paid_w { 0 } else { 2 };
            return false;
        }
    }

    let cost_name = if item_factor > 0 {
        let text_id = g.canvas.def_r[cost_item as usize][0];
        crate::shell_localization::localized_text(g, text_id)
    } else {
        String::new()
    };
    let mut step = 1i32;
    g.canvas.training_option_count_m = 0;
    for _ in 0..3 {
        let lp_cost = step.wrapping_mul(tier);
        let item_cost = step.wrapping_mul(item_factor).wrapping_mul(tier);
        if g.canvas.player_state[19] < lp_cost || held < item_cost {
            break;
        }
        let stat_name = crate::shell_localization::localized_text(g, stat.wrapping_add(29));
        let mut option = format!(
            "{} +{}\n(LP: {}",
            stat_name,
            step.wrapping_mul(stat_scale),
            lp_cost
        );
        if item_factor > 0 {
            option.push_str(&format!(" {}: {}", cost_name, item_cost));
        }
        option.push_str(" )");
        choice_append_string(g, &option);
        g.canvas.training_option_count_m = g.canvas.training_option_count_m.wrapping_add(1);
        if step == 1 {
            step = 5;
        } else {
            step = step.wrapping_add(5);
        }
    }
    choice_append(g, 83);
    let speaker = g.canvas.conversation_speaker;
    start_conversation(g, speaker, 471, Some(slot), clock);
    if g.canvas.training_just_paid_w {
        start_conversation(g, speaker, 472, Some(slot), clock);
    }
    true
}

/// `c.a:(II)I` — `item_count`. Count how many of item `item_id` the player holds in
/// inventory `category`, over the ONE inventory owner ([`Game::inventory`] = `c.a:[[[I`,
/// R4/R6). The stackable category `2` sums the per-row stack count (col 6) of the first
/// matching row and stops; every other category counts matching rows. The match key is
/// column 4 (the item id). A pure read (no mirror, no shadow count-map). Shape `[iadd]`
/// (the stack sum) or `[iinc]` (the row count).
pub(crate) fn item_count(g: &Game, category: i32, item_id: i32) -> i32 {
    let mut n3 = 0i32;
    let cat = &g.canvas.inventory[category as usize];
    for row in cat.iter() {
        if row[4] != item_id {
            continue;
        }
        if category == 2 {
            n3 = n3.wrapping_add(row[6]);
            break;
        }
        n3 = n3.wrapping_add(1);
    }
    n3
}

/// `c.b:(I[I)Z` — `inventory_has_room`. Whether inventory `category` can accept the
/// resolved item whose row col-4 id is `item_id`, over the ONE inventory owner
/// ([`Game::inventory`] = `c.a:[[[I`, R4/R6). A pure read (no mutation): the stackable
/// category `2` reports room if an existing row already holds `item_id` (the stack
/// merges); ANY category reports room at the first FREE slot (col-4 `== -1`); with no
/// free slot and no matching stack it returns false. Reached from `run_script_action`
/// opcode 67 (has-item) and the give-item opcode 66 gate. Shape `[iconst]` (the
/// early-return flags).
pub(crate) fn inventory_has_room(g: &Game, category: i32, item_id: i32) -> bool {
    for row in g.canvas.inventory[category as usize].iter() {
        if category == 2 && row[4] == item_id {
            return true;
        }
        if row[4] != -1 {
            continue;
        }
        return true;
    }
    false
}

/// `c.a:(IZ)I` — `player_stat`. Read a player attribute from the packed player record
/// ([`Game::player_state`] = `c.w:[I`, the ONE owner) selected by `selector` (0..=25). The
/// `hi` flag picks the high short of a two-value pack (the four stat pairs, current-vs-max);
/// the HP/mana selectors 2/3 return the same short in both Java branches (kept faithfully).
/// Unknown selectors return 0 (the faithful default). A pure read; all `i2s`/`iand`/`ishr`.
pub(crate) fn player_stat(g: &Game, selector: i32, hi: bool) -> i32 {
    let w = &g.canvas.player_state;
    // (short)((w[i] & 0xFFFF0000) >> 16) — high short (arithmetic shift, then i2s).
    let high = |i: usize| ishr(w[i] & (0xFFFF0000u32 as i32), 16) as i16 as i32;
    // (short)(w[i] & 0xFFFF) — low short.
    let low = |i: usize| (w[i] & 0xFFFF) as i16 as i32;
    match selector {
        0 => low(12),
        1 => low(13),
        2 => low(54),
        3 => high(54),
        4 => {
            if hi {
                high(14)
            } else {
                low(14)
            }
        }
        5 => {
            if hi {
                high(15)
            } else {
                low(15)
            }
        }
        22 => w[16],
        24 => w[19],
        6 => w[47],
        23 => w[48],
        7 => w[49],
        8 => w[50],
        9 => low(26),
        16 => w[51],
        12 => {
            if hi {
                high(20)
            } else {
                low(20)
            }
        }
        13 => {
            if hi {
                high(21)
            } else {
                low(21)
            }
        }
        14 => {
            if hi {
                high(22)
            } else {
                low(22)
            }
        }
        15 => {
            if hi {
                high(23)
            } else {
                low(23)
            }
        }
        18 => low(24),
        17 => {
            if hi {
                high(25)
            } else {
                low(25)
            }
        }
        10 => w[27],
        11 => w[28],
        19 => w[29],
        21 => w[46],
        25 => w[17],
        _ => 0,
    }
}

/// `c.c:(I[I)Z` — `add_inventory_item` (batch 6): move the world item row
/// `iarr` into inventory category `i2`. Clears the row's 0x100000 flag; gold
/// (category 2, def 0) routes through [`add_gold`]; a category-2 stackable
/// merges into the matching def's count; otherwise the first free slot takes a
/// full copy (cols 2/1/0 reset). Every success unlinks a placed row, fires
/// trigger 3 (the master index) else trigger 11 (the def id), maintains the
/// `w[53]` potion counters (defs 1/2), re-binds any unbound quickslot stored
/// for this (category, def), voids the source (`col4 = -1`), and plays sound
/// 10. A full inventory returns false untouched.
#[allow(clippy::manual_memcpy)] // the Java-shaped per-column copy loop pairs node for node
pub(crate) fn add_inventory_item(
    g: &mut Game,
    i2: i32,
    er: crate::game::EntityRef,
    clock: &dyn gothic_jvm::Clock,
) -> bool {
    use crate::world::{entity_row, entity_row_mut, unlink_entity};
    entity_row_mut(g, er)[3] &= !0x100000;
    let iarr = entity_row(g, er).clone();
    let cat = i2 as usize;
    if i2 == 2 && iarr[4] == 0 {
        // Gold.
        crate::canvas::add_gold(g, iarr[6]); // k(iArr[6])
        if (iarr[3] & 2) != 0 {
            unlink_entity(g, er); // a.m34b(iArr)
        }
        let hi2 = ((iarr[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        if !dispatch_trigger(g, 3, i2, hi2, 0, 0, false, clock) {
            let _ = dispatch_trigger(g, 11, i2, iarr[4], 0, 0, false, clock);
        }
        entity_row_mut(g, er)[4] = -1;
        crate::shell_sound::request_sound(g, 10, clock); // HG.m(10)
        return true;
    }
    if i2 == 2 {
        // The stack merge on a matching def.
        let len = g.canvas.inventory[cat].len();
        for i3 in 0..len {
            if g.canvas.inventory[cat][i3][4] == iarr[4] {
                if iarr[6] > 0 {
                    g.canvas.inventory[cat][i3][6] += iarr[6];
                } else {
                    g.canvas.inventory[cat][i3][6] += 1;
                }
                if (iarr[3] & 2) != 0 {
                    unlink_entity(g, er);
                }
                let hi2 = ((iarr[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                if !dispatch_trigger(g, 3, i2, hi2, 0, 0, false, clock) {
                    let _ = dispatch_trigger(g, 11, i2, iarr[4], 0, 0, false, clock);
                }
                if iarr[4] == 1 {
                    let v = ((g.canvas.player_state[53] & 0xFFFF) as i16 as i32) + iarr[6];
                    g.canvas.player_state[53] &= 0xFFFF0000u32 as i32;
                    g.canvas.player_state[53] |= (v as i16 as i32) & 0xFFFF;
                } else if iarr[4] == 2 {
                    let v = (((g.canvas.player_state[53] & (0xFFFF0000u32 as i32)) >> 16) as i16
                        as i32)
                        + iarr[6];
                    g.canvas.player_state[53] &= 0xFFFF;
                    g.canvas.player_state[53] |= ((v as i16 as i32) << 16) & (0xFFFF0000u32 as i32);
                }
                entity_row_mut(g, er)[4] = -1;
                crate::shell_sound::request_sound(g, 10, clock);
                return true;
            }
        }
    }
    // The free-slot copy.
    let len = g.canvas.inventory[cat].len();
    for i6 in 0..len {
        if g.canvas.inventory[cat][i6][4] == -1 {
            if (iarr[3] & 2) != 0 {
                unlink_entity(g, er);
            }
            // G-24: the copy reads the LIVE row — the unlink above already
            // cleared its col-3 link bit (0x2), and the inventory copy keeps
            // that cleared state (a pre-unlink snapshot would not).
            let live = entity_row(g, er).clone();
            let cols = g.canvas.inventory[cat][i6].len();
            for i7 in 0..cols {
                g.canvas.inventory[cat][i6][i7] = live[i7];
            }
            g.canvas.inventory[cat][i6][2] = -1;
            g.canvas.inventory[cat][i6][1] = -1;
            g.canvas.inventory[cat][i6][0] = -1;
            let hi2 = ((iarr[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
            if !dispatch_trigger(g, 3, i2, hi2, 0, 0, false, clock) {
                let _ = dispatch_trigger(g, 11, i2, iarr[4], 0, 0, false, clock);
            }
            if i2 == 2 {
                if iarr[4] == 1 {
                    let v = ((g.canvas.player_state[53] & 0xFFFF) as i16 as i32) + iarr[6];
                    g.canvas.player_state[53] &= 0xFFFF0000u32 as i32;
                    g.canvas.player_state[53] |= (v as i16 as i32) & 0xFFFF;
                } else if iarr[4] == 2 {
                    let v = (((g.canvas.player_state[53] & (0xFFFF0000u32 as i32)) >> 16) as i16
                        as i32)
                        + iarr[6];
                    g.canvas.player_state[53] &= 0xFFFF;
                    g.canvas.player_state[53] |= ((v as i16 as i32) << 16) & (0xFFFF0000u32 as i32);
                }
            }
            // The unbound-quickslot re-bind for this (category, def).
            for i10 in 0..8i32 {
                let slot = g.canvas.player_state[(31 + i10) as usize];
                let s2 = (slot & 0xFFFF) as i16 as i32;
                let s3 = ((slot & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
                if (g.canvas.player_state[39] & (1i32 << i10)) == 0 && s2 == i2 && s3 == iarr[4] {
                    g.canvas.player_state[(31 + i10) as usize] &= 0xFFFF;
                    g.canvas.player_state[(31 + i10) as usize] |=
                        ((i6 as i16 as i32) << 16) & (0xFFFF0000u32 as i32);
                    g.canvas.player_state[39] |= 1i32 << i10;
                }
            }
            entity_row_mut(g, er)[4] = -1;
            crate::shell_sound::request_sound(g, 10, clock);
            return true;
        }
    }
    false
}

/// `c.i:(I)Z` — `pick_up_object` (batch 6): route the world entity into its
/// inventory category by its col-3 flag (0x40 -> 0, 0x80 -> 1, 0x100 -> 2,
/// 0x2000 -> 3, 0x200 -> 5, 0x400 -> 4), and on success set its persistent
/// per-level pickup bit in the matching level bitmask. A full inventory shows
/// the 241 message box and returns false.
pub(crate) fn pick_up_object(g: &mut Game, i2: i32, clock: &dyn gothic_jvm::Clock) -> bool {
    use crate::world::entity_row;
    let er = g.world.entities[i2 as usize];
    if (entity_row(g, er)[3] & 0x40) != 0 && add_inventory_item(g, 0, er, clock) {
        let bit = ((entity_row(g, er)[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        if g.canvas.player_state[11] < 0 {
            return true;
        }
        let map = g.canvas.player_state[11] as usize;
        g.canvas.level_bitmask_t[map] |= 1i32.wrapping_shl(bit as u32);
        return true;
    }
    if (entity_row(g, er)[3] & 0x80) != 0 && add_inventory_item(g, 1, er, clock) {
        let bit = ((entity_row(g, er)[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        if g.canvas.player_state[11] < 0 {
            return true;
        }
        let map = g.canvas.player_state[11] as usize;
        g.canvas.level_bitmask_m[map] |= 1i32.wrapping_shl(bit as u32);
        return true;
    }
    if (entity_row(g, er)[3] & 0x100) != 0 && add_inventory_item(g, 2, er, clock) {
        let bit = ((entity_row(g, er)[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        if g.canvas.player_state[11] < 0 {
            return true;
        }
        let map = g.canvas.player_state[11] as usize;
        g.canvas.level_bitmask_o[map] |= 1i32.wrapping_shl(bit as u32);
        return true;
    }
    if (entity_row(g, er)[3] & 0x2000) != 0 && add_inventory_item(g, 3, er, clock) {
        let bit = ((entity_row(g, er)[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        if g.canvas.player_state[11] < 0 {
            return true;
        }
        let map = g.canvas.player_state[11] as usize;
        g.canvas.level_bitmask_j[map] |= 1i32.wrapping_shl(bit as u32);
        return true;
    }
    if (entity_row(g, er)[3] & 0x200) != 0 && add_inventory_item(g, 5, er, clock) {
        let bit = ((entity_row(g, er)[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        if g.canvas.player_state[11] < 0 {
            return true;
        }
        let map = g.canvas.player_state[11] as usize;
        g.canvas.level_bitmask_k[map] |= 1i32.wrapping_shl(bit as u32);
        return true;
    }
    if (entity_row(g, er)[3] & 0x400) == 0 || !add_inventory_item(g, 4, er, clock) {
        show_message_box_localized(g, 241, 230, 101, 106); // b(241, 230, 101, 106)
        return false;
    }
    let bit = ((entity_row(g, er)[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    if g.canvas.player_state[11] < 0 {
        return true;
    }
    let map = g.canvas.player_state[11] as usize;
    g.canvas.level_bitmask_p[map] |= 1i32.wrapping_shl(bit as u32);
    true
}

/// `c.f:()V` — `build_quickslot_name` (batch 6): build the quickslot overlay
/// text (`c.f145a` = `quickslot_info_text`). An unassigned quickslot
/// (`w[39]` bit `w[40]` clear) shows the localized 429 line; otherwise the
/// slot's packed (category, index) from `w[31 + slot]` picks
/// `inventory[cat][idx]`, the affix prefix/suffix names come from the `def_g`
/// rows the item's col-6/7 HIGH shorts key (category 0 only; `def_g` col-1
/// picks prefix vs suffix, col-0 is the text id), and the base name is the
/// category def table's col-0 text (0 def_e, 1 def_p, 2 def_r, 3 def_h,
/// 4 def_u).
pub fn build_quickslot_name(g: &mut Game) {
    let i2 = g.canvas.player_state[40];
    if (g.canvas.player_state[39] & 1i32.wrapping_shl(i2 as u32)) == 0 {
        g.canvas.quickslot_info_text = Some(crate::shell_localization::localized_text(g, 429));
        return;
    }
    let packed = g.canvas.player_state[(31i32.wrapping_add(i2)) as usize];
    let s2 = (packed & 0xFFFF) as i16 as i32;
    let s3 = ((packed & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    let mut i3 = -1i32;
    let mut i4 = -1i32;
    if s2 == 0 {
        // The two affix slots (cols 6/7): def_g[hi][1] == 0 -> prefix, else suffix.
        for i5 in 6..=7usize {
            let v = g.canvas.inventory[s2 as usize][s3 as usize][i5];
            if v > 0 {
                let gi = ((v & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 as usize;
                if g.canvas.def_g[gi][1] == 0 {
                    i3 = g.canvas.def_g[gi][0];
                } else {
                    i4 = g.canvas.def_g[gi][0];
                }
            }
        }
    }
    let def4 = g.canvas.inventory[s2 as usize][s3 as usize][4] as usize;
    let base_id = match s2 {
        0 => g.canvas.def_e[def4][0],
        1 => g.canvas.def_p[def4][0],
        2 => g.canvas.def_r[def4][0],
        3 => g.canvas.def_h[def4][0],
        4 => g.canvas.def_u[def4][0],
        _ => panic!(
            "build_quickslot_name: category {s2} not in the c.f switch (Java NPE on the null def table)"
        ),
    };
    let mut t = String::new();
    if i3 >= 0 {
        t.push_str(&crate::shell_localization::localized_text(g, i3));
        t.push(' ');
    }
    t.push_str(&crate::shell_localization::localized_text(g, base_id));
    if i4 >= 0 {
        t.push(' ');
        t.push_str(&crate::shell_localization::localized_text(g, i4));
    }
    g.canvas.quickslot_info_text = Some(t);
}

/// `c.a:([[I)I` (jadx `a(int[][])`) — `free_instance_row`. The first row of a runtime
/// instance table whose key col-4 is free (`< 0`), else `-1`. Under R4 the placement
/// tables ARE the instance tables (the `+15` spare rows [`crate::world::read_placement_category`]
/// appends carry `col-4 == -1` from [`crate::world::clear_placement_table`]).
pub(crate) fn free_instance_row(table: &[Vec<i32>]) -> i32 {
    for (i, row) in table.iter().enumerate() {
        if row[4] < 0 {
            return i as i32;
        }
    }
    -1
}

/// `c.e:(I)I` (jadx `e(int)`) — `alloc_master_slot`. Allocate a free master-table (`a.d` =
/// [`crate::game::WorldState::entities`]) slot for a materialized item. The def-flag `flags`
/// selects the partition base (the START of that category's block in the master list, in the
/// fixed [`crate::world::build_entity_table`] append order — player, npc, exit, cat0, cat1,
/// object, item, cat2, marker); the scan returns the first slot from there whose owning row's
/// col-4 is free (`< 0`), else `-1`. R8: the `1 + Σ table.length` bases are `wrapping_add`.
fn alloc_master_slot(g: &Game, flags: i32) -> i32 {
    let q = g.canvas.npc_entities.len() as i32; // c.q  (Npc)
    let x = g.canvas.placement_exits.len() as i32; // c.f118x (Exit)
    let i = g.canvas.placement_category_0.len() as i32; // c.i (Cat0)
    let cn = g.canvas.placement_category_1.len() as i32; // c.n (Cat1)
    let l = g.canvas.placement_objects.len() as i32; // c.f115l (Object)
    let d = g.canvas.placement_items.len() as i32; // c.f116d (Item)
    let y = g.canvas.placement_category_2.len() as i32; // c.f121y (Cat2)
    let n2 = if flags & 0x20 != 0 {
        1
    } else if flags & 0x1000 != 0 {
        1i32.wrapping_add(q)
    } else if flags & 0x40 != 0 {
        1i32.wrapping_add(q).wrapping_add(x)
    } else if flags & 0x80 != 0 {
        1i32.wrapping_add(q).wrapping_add(x).wrapping_add(i)
    } else if flags & 0x100 != 0 {
        1i32.wrapping_add(q)
            .wrapping_add(x)
            .wrapping_add(i)
            .wrapping_add(cn)
    } else if flags & 0x200 != 0 {
        1i32.wrapping_add(q)
            .wrapping_add(x)
            .wrapping_add(i)
            .wrapping_add(cn)
            .wrapping_add(l)
    } else if flags & 0x2000 != 0 {
        1i32.wrapping_add(q)
            .wrapping_add(x)
            .wrapping_add(i)
            .wrapping_add(cn)
            .wrapping_add(l)
            .wrapping_add(d)
    } else if flags & 0x400 != 0 {
        1i32.wrapping_add(q)
            .wrapping_add(x)
            .wrapping_add(i)
            .wrapping_add(cn)
            .wrapping_add(l)
            .wrapping_add(d)
            .wrapping_add(y)
    } else {
        1
    };
    let len = g.world.entities.len() as i32;
    let mut j = n2;
    while j < len {
        if crate::world::entity_row(g, g.world.entities[j as usize])[4] >= 0 {
            j += 1;
            continue;
        }
        return j;
    }
    -1
}

/// `System.arraycopy(a[n][n2], 0, tbl[n6], 0, len)` + the `a.d[n7] = tbl[n6]` rebind and its
/// col-2/col-1/flag stamps: copy inventory slot `(cat, n2)` into the free instance row
/// `(src, n6)`, point master slot `n7` at it, and stamp the running/source index (col 2), the
/// reset link (col 1 = -1) and the category `flag`. Returns the materialized [`EntityRef`].
/// The caller places it at the player and (case 2) writes the stack count afterwards.
fn materialize_into(
    g: &mut Game,
    src: EntitySource,
    n6: i32,
    cat: i32,
    n2: i32,
    n7: i32,
    flag: i32,
) -> EntityRef {
    let item = g.canvas.inventory[cat as usize][n2 as usize].clone(); // arraycopy source
    let er = EntityRef {
        src,
        row: n6 as usize,
    };
    {
        let dst = crate::world::entity_row_mut(g, er);
        dst[..item.len()].copy_from_slice(&item); // System.arraycopy(a[n][n2], 0, tbl[n6], 0, len)
    }
    // Java rebinds a.d[n7] immediately after arraycopy, before any of the row stamps. Keep
    // that partial-state order as well as the normal one-owner alias.
    g.world.entities[n7 as usize] = er; // a.d[n7] = tbl[n6]
    {
        let dst = crate::world::entity_row_mut(g, er);
        // col-2 = (short)n7 low | (short)n6 high — the Java clear-low/set-low/clear-high/
        // set-high sequence overwrites the field wholesale, netting to this pack.
        dst[2] =
            ((n7 as i16 as i32) & 0xFFFF) | (ishl(n6 as i16 as i32, 16) & (0xFFFF0000u32 as i32));
        dst[1] = -1;
        dst[3] |= flag;
    }
    er
}

/// `a.a(tbl[n6], (short)(w[0]&0xFFFF), (short)((w[0]&0xFFFF0000)>>16))` — place the
/// materialized entity at the player's tile ([`crate::world::place_entity`]).
fn place_at_player(g: &mut Game, er: EntityRef) {
    let px = (g.canvas.player_state[0] & 0xFFFF) as i16 as i32;
    let py = ishr(g.canvas.player_state[0] & (0xFFFF0000u32 as i32), 16) as i16 as i32;
    crate::world::place_entity(g, er, px, py);
}

/// `c.a:(IIIZZ)I` — `remove_item_slot`, the deep item-drop / unequip. Removes item slot `n2`
/// of inventory category `n` from the ONE inventory owner ([`Game::inventory`], `c.a:[[[I`,
/// R4/R6) and — unless `bl` suppresses it — MATERIALIZES it as a world entity: a free row of
/// the matching runtime instance table (under R4 the placement tables ARE the instance
/// tables — `c.i`=`Cat0`, `c.n`=`Cat1`, `c.f115l`=`Object`, `c.f121y`=`Cat2`, found by
/// [`free_instance_row`], `c.a:([[I)I`), a free master-list slot ([`alloc_master_slot`],
/// `c.e:(I)I`), the item's columns copied across ([`materialize_into`]), the category flag
/// stamped, and (when `bl2`) the entity placed at the player ([`place_at_player`] →
/// [`crate::world::place_entity`], `a.a:([III)V`). An equipped drop is unequipped first
/// ([`apply_equip_effect`], `c.a:(IIZ)V`) and its slot (`w[41]`/`w[42]`/`w[43]`/`w[44]`)
/// cleared (except category 3 on the `bl = true` path, where retail skips that case's entire
/// body); a STACKABLE drop (category 2) moves `n3` units into the world row and keeps the
/// remainder in the source. Finally any quickslot bound to the vacated `(n | n2<<16)` is
/// retagged with the item id and the inventory slot cleared (`col-4 = -1`). The trailing 3×3
/// interaction re-probe (`c.c:(II)V`) refreshes the live HUD target after a placed drop.
///
/// `bl = true` (from [`take_item`]) is the pure-removal path: the whole materialize block is
/// skipped, only the unequip + quickslot-clear + slot-vacate run. Returns the Java int (`n7`,
/// the materialized entity's master-list (`a.d`) slot, or `-1` on the pure-removal / no-free-
/// slot paths): [`give_transfer`] (`c.a:(Z)V`) links that slot into the target's container
/// list; [`take_item`] and the `menu_action` DROP arms ignore it.
#[allow(clippy::collapsible_match)] // Preserve retail's case-3-only `!bl` scope (G-199).
pub(crate) fn remove_item_slot(g: &mut Game, n: i32, n2: i32, n3: i32, bl: bool, bl2: bool) -> i32 {
    let mut n7 = -1i32; // the allocated master-list (a.d) slot
    let mut n8 = -1i32; // stackable: remaining count sentinel (<= 0 ⇒ vacate the slot)
    match n {
        0 => {
            if !bl {
                let n6 = free_instance_row(&g.canvas.placement_category_0); // c.a(i)
                n7 = alloc_master_slot(g, g.canvas.inventory[0][n2 as usize][3]); // c.e(a[n][n2][3])
                if n6 >= 0 && n7 >= 0 {
                    let er = materialize_into(g, EntitySource::Cat0, n6, 0, n2, n7, 0x40);
                    if bl2 {
                        place_at_player(g, er);
                    }
                }
            }
            if g.canvas.player_state[42] == n2 {
                apply_equip_effect(g, n, g.canvas.player_state[42], false); // c.a(n, w[42], false)
                g.canvas.player_state[42] = -1;
            }
        }
        1 => {
            if !bl {
                let n6 = free_instance_row(&g.canvas.placement_category_1); // c.a(c.n)
                n7 = alloc_master_slot(g, g.canvas.inventory[1][n2 as usize][3]);
                if n6 >= 0 && n7 >= 0 {
                    let er = materialize_into(g, EntitySource::Cat1, n6, 1, n2, n7, 0x80);
                    if bl2 {
                        place_at_player(g, er);
                    }
                }
            }
            if g.canvas.player_state[41] == n2 {
                apply_equip_effect(g, n, g.canvas.player_state[41], false); // c.a(n, w[41], false)
                g.canvas.player_state[41] = -1;
            }
        }
        2 => {
            if !bl {
                let n6 = free_instance_row(&g.canvas.placement_objects); // c.a(l)
                n7 = alloc_master_slot(g, g.canvas.inventory[2][n2 as usize][3]);
                if n6 >= 0 && n7 >= 0 {
                    let er = materialize_into(g, EntitySource::Object, n6, 2, n2, n7, 0x100);
                    g.canvas.placement_objects[n6 as usize][6] = n3; // c.l[n6][6] = n3
                    n8 = g.canvas.inventory[2][n2 as usize][6].wrapping_sub(n3);
                    g.canvas.inventory[2][n2 as usize][6] = n8; // a[n][n2][6] = n8 = a[n][n2][6] - n3
                    if bl2 {
                        place_at_player(g, er);
                    }
                }
            }
        }
        3 => {
            if !bl {
                let n6 = free_instance_row(&g.canvas.placement_category_2); // c.a(y)
                n7 = alloc_master_slot(g, g.canvas.inventory[3][n2 as usize][3]);
                if n6 >= 0 && n7 >= 0 {
                    let er = materialize_into(g, EntitySource::Cat2, n6, 3, n2, n7, 0x2000);
                    if bl2 {
                        place_at_player(g, er);
                    }
                }
                // Unlike cases 0/1, retail nests the category-3 equip cleanup inside
                // `!bl`: a pure take/vacate does not touch either w[43] half or w[44].
                let w43lo = (g.canvas.player_state[43] & 0xFFFF) as i16 as i32;
                let w43hi =
                    ishr(g.canvas.player_state[43] & (0xFFFF0000u32 as i32), 16) as i16 as i32;
                if w43lo == n2 {
                    apply_equip_effect(g, n, w43lo, false);
                    g.canvas.player_state[43] &= 0xFFFF0000u32 as i32;
                    g.canvas.player_state[43] |= 0xFFFF;
                } else if w43hi == n2 {
                    apply_equip_effect(g, n, w43hi, false);
                    g.canvas.player_state[43] &= 0xFFFF;
                    g.canvas.player_state[43] |= 0xFFFF0000u32 as i32;
                } else if g.canvas.player_state[44] == n2 {
                    apply_equip_effect(g, n, g.canvas.player_state[44], false);
                    g.canvas.player_state[44] = -1;
                }
            }
        }
        _ => {}
    }
    // if (n8 <= 0): clear any quickslot bound to (n | n2<<16), retag it with the item id, and
    // vacate the inventory slot (col 4 = -1). n8 stays -1 for the non-stackable cases.
    if n8 <= 0 {
        let n5 =
            ((n as i16 as i32) & 0xFFFF) | (ishl(n2 as i16 as i32, 16) & (0xFFFF0000u32 as i32));
        for n4 in 0..8usize {
            if n5 != g.canvas.player_state[31 + n4] {
                continue;
            }
            g.canvas.player_state[39] &= !(1i32 << n4); // w[39] &= ~(1<<n4)
            g.canvas.player_state[31 + n4] &= 0xFFFF;
            let id = g.canvas.inventory[n as usize][n2 as usize][4] as i16 as i32;
            g.canvas.player_state[31 + n4] |= ishl(id, 16) & (0xFFFF0000u32 as i32);
        }
        g.canvas.inventory[n as usize][n2 as usize][4] = -1; // a[n][n2][4] = -1
    }
    // if (bl2): flag the drop hidden when it lands under an existing pickup, then re-probe.
    if bl2 {
        let px = (g.canvas.player_state[0] & 0xFFFF) as i16 as i32;
        let py = ishr(g.canvas.player_state[0] & (0xFFFF0000u32 as i32), 16) as i16 as i32;
        let mut n11 = g.world.entity_spatial_grid[py as usize][px as usize]; // a.a[y][x]
        let mut bl3 = false;
        while n11 != -1 {
            let er = g.world.entities[n11 as usize];
            let n12 = crate::world::entity_row(g, er)[3];
            if (n12 & 0x27C0) > 0 && n11 != n7 {
                crate::world::entity_row_mut(g, er)[3] |= 0x80000;
                bl3 = true;
                break;
            }
            n11 = (crate::world::entity_row(g, er)[1] & 0xFFFF) as i16 as i32;
        }
        if bl3 {
            let er = g.world.entities[n7 as usize];
            let r = crate::world::entity_row_mut(g, er);
            r[3] |= 0x80000;
            r[3] |= 0x100000;
        }
        crate::world::probe_interaction(g, px, py);
    }
    n7 // the materialized master-list slot (give_transfer links it; take_item/DROP ignore it)
}

/// `c.k:(I)Z` — `add_gold`. Add `n` gold to the player over the ONE `player_state` owner
/// (`w[46]`), CLAMPING at zero: if the result would go negative it is REJECTED (return
/// `false`, no change); otherwise `w[46] += n` and return `true`. Reached from the sell arm
/// of [`give_transfer`] (positive `n`, always accepted). Shape `[iadd]`.
pub(crate) fn add_gold(g: &mut Game, n: i32) -> bool {
    if g.canvas.player_state[46].wrapping_add(n) < 0 {
        return false; // w[46] + n < 0
    }
    g.canvas.player_state[46] = g.canvas.player_state[46].wrapping_add(n); // w[46] += n
    true
}

/// `a.a:(I[I)I` — `resolve_container_slot_base`. Resolve the interaction target entity `n`
/// (index into the master list `a.d`) to the base index of its inventory list in the shared
/// `container_contents` table (`c.Q`), plus a per-category offset when `item` is given. Reads
/// the entity's source-table row via its col-2 high short `s` (`(d[n][2] & 0xFFFF0000) >> 16`
/// — the placement/instance row the entity aliases, R4 one owner): a DOOR (`d[n][3] & 0x1000`)
/// takes its base from `placement_exits[s][9]` (`c.x`); a CREATURE/merchant (`d[n][3] & 0x20`)
/// from `npc_entities[s][17]` (`c.q`) and, when `item != None`, bumps it by the item's
/// category (`0x80` → +1, `0x100` → +2, `0x2000` → +3; category `0x40` → +0), so each of the
/// four inventory categories occupies its own container sub-slot. Any other target ⇒ `-1`. The
/// `s`-indexed table deref is unguarded exactly as the Java `c.x[s]` / `c.q[s]` (AIOOBE on a
/// stale index). Reached by [`give_transfer`] (the sell/give target resolve). Numeric shape
/// `[i2s, ishr, iand, iadd]`.
pub(crate) fn resolve_container_slot_base(g: &Game, n: i32, item: Option<&[i32]>) -> i32 {
    let dn = crate::world::entity_row(g, g.world.entities[n as usize]);
    let s = ishr(dn[2] & (0xFFFF0000u32 as i32), 16) as i16 as i32; // (short)((d[n][2] & 0xFFFF0000) >> 16)
    if (dn[3] & 0x1000) != 0 {
        // door: base = (short)(c.x[s][9] & 0xFFFF)
        return (g.canvas.placement_exits[s as usize][9] & 0xFFFF) as i16 as i32;
    }
    if (dn[3] & 0x20) != 0 {
        // creature/merchant: base = c.q[s][17] & 0xFFFF, then the item-category offset.
        let mut n2 = g.canvas.npc_entities[s as usize][17] & 0xFFFF;
        if let Some(arr) = item {
            if (arr[3] & 0x80) != 0 {
                n2 += 1;
            } else if (arr[3] & 0x100) != 0 {
                n2 += 2;
            } else if (arr[3] & 0x2000) != 0 {
                n2 += 3;
            }
        }
        return n2;
    }
    -1
}

/// `c.a:(Z)V` — `give_transfer`. TRANSFER the currently-selected inventory item to the
/// interaction target's container list (`c.Q`), over the ONE inventory owner and the ONE
/// `container_contents` owner (R4/R5). `z2 = true` SELLS (pay the player), `false` GIVES (no
/// payment).
///
/// The count is `1` unless the item is a STACKABLE (`0x100`), in which case it is the spinner
/// value (`spinner_value`, `c.O`). [`remove_item_slot`] materializes that many units as a
/// world entity `n3` (`bl2 = false`: NOT placed at the player — it is linked into the
/// container instead), and [`resolve_container_slot_base`] resolves the target's list base
/// `n4` into `container_contents` (`a.a(ai, a.d[n3])` for a sell so the item category picks
/// its sub-slot; `a.a(ai, null)` for a give). A stackable whose def id already heads the
/// container list is MERGED (its stack col 6 += count); otherwise the entity is spliced to the
/// FRONT of the list at `Q[n4]` (low = the entity's master index, high = the incremented item
/// count) and its own next link (`a.d[n3][1]` low) points at the old head. On a sell, the
/// player is paid 40% of the item value ([`crate::world::entity_value`] × count, rounded UP to
/// even) via [`add_gold`]. Finally the current menu list is rebuilt
/// ([`crate::shell_menu::build_menu_strings`], `HG.a(HG.a)`).
///
/// R8: the `× 40 / 100` sale uses [`java_div`]; the pack-splice uses the exact
/// clear-low/set-low / clear-high/set-high `(short)` masks. Reached by the TRADE confirm arms
/// `menu_action(23|24|25)`.
pub(crate) fn give_transfer(g: &mut Game, z2: bool) {
    let cat = g.shell.inventory_category as usize; // HG.a
    let iref = g.shell.selected_item_ref as usize; // HG.c
    let mut n2 = 1;
    if (g.canvas.inventory[cat][iref][3] & 0x100) != 0 {
        n2 = g.canvas.spinner_value; // stackable: the spinner count (c.O)
    }
    // Materialize n2 units as a world entity, NOT at the player (bl2 = false).
    let n3 = remove_item_slot(g, cat as i32, iref as i32, n2, false, false);
    let ai = g.canvas.interaction_target_id; // c.ai
    let n4 = if z2 {
        let item = crate::world::entity_row(g, g.world.entities[n3 as usize]).to_vec();
        resolve_container_slot_base(g, ai, Some(item.as_slice())) // a.a(ai, a.d[n3])
    } else {
        resolve_container_slot_base(g, ai, None) // a.a(ai, null)
    };
    let n5 = (g.canvas.container_contents[n4 as usize] & 0xFFFF) as i16 as i32; // (short)(Q[n4] & 0xFFFF) — old list head
    let mut z3 = true;
    if (crate::world::entity_row(g, g.world.entities[n3 as usize])[3] & 0x100) != 0 {
        // stackable: walk the list, merge into a matching def-id stack.
        let mut n = n5;
        let key = crate::world::entity_row(g, g.world.entities[n3 as usize])[4];
        while n != -1 {
            let er = g.world.entities[n as usize];
            if crate::world::entity_row(g, er)[4] == key {
                crate::world::entity_row_mut(g, er)[6] =
                    crate::world::entity_row(g, er)[6].wrapping_add(n2); // stack += n2
                z3 = false;
                break;
            }
            n = (crate::world::entity_row(g, er)[1] & 0xFFFF) as i16 as i32; // next
        }
    }
    if z3 {
        // Splice the new entity to the front of the container list at Q[n4].
        g.canvas.container_contents[n4 as usize] &= 0xFFFF0000u32 as i32; // Q[n4] &= 0xFFFF0000
        g.canvas.container_contents[n4 as usize] |= (n3 as i16 as i32) & 0xFFFF; // Q[n4] |= (short)n3 & 0xFFFF
        let er3 = g.world.entities[n3 as usize];
        crate::world::entity_row_mut(g, er3)[1] &= 0xFFFF0000u32 as i32; // a.d[n3][1] &= 0xFFFF0000
        crate::world::entity_row_mut(g, er3)[1] |= (n5 as i16 as i32) & 0xFFFF; // a.d[n3][1] |= (short)n5 & 0xFFFF
        let count = ((ishr(
            g.canvas.container_contents[n4 as usize] & (0xFFFF0000u32 as i32),
            16,
        ) as i16 as i32)
            .wrapping_add(1)) as i16 as i32; // (short)((Q[n4] & 0xFFFF0000) >> 16) + 1
        g.canvas.container_contents[n4 as usize] &= 0xFFFF; // Q[n4] &= 0xFFFF
        g.canvas.container_contents[n4 as usize] |= ishl(count, 16) & (0xFFFF0000u32 as i32);
        // Q[n4] |= (short)count << 16 & 0xFFFF0000
    }
    if z2 {
        let item = crate::world::entity_row(g, g.world.entities[n3 as usize]).to_vec();
        let mut v = crate::world::entity_value(g, &item).wrapping_mul(n2); // a.a(a.d[n3]) * n2
        if v % 2 != 0 {
            v = v.wrapping_add(1); // round UP to even
        }
        v = java_div(v.wrapping_mul(40), 100).unwrap(); // v * 40 / 100
        add_gold(g, v); // c.k(v)
    }
    crate::shell_menu::build_menu_strings(g, g.shell.current_menu_id); // HG.a(HG.a)
}

/// `c.a:(Z)Z` — `take_or_buy_container_item` (batch 6): the container/shop
/// TAKE-or-BUY commit — NOT the `(Z)V` overload [`give_transfer`] (finding
/// G-17). Walks the holder's `container_contents` chain at
/// `resolve_container_slot_base + container_tab` to the `shop_row_b`-th row
/// (predecessor tracked for the unlink), then:
/// - BUY (`z2`): price = [`crate::world::entity_value`], × `spinner_value`
///   for a stackable whose col 6 is pre-stamped with the bought count (col
///   4/6 saved for the remainder restore); a failed [`add_gold`] shows the
///   240 box, restores the stackable count, and returns `true`.
/// - the intake: [`pick_up_object`]; on success a stackable BUY with a
///   remainder re-stamps the shop row's def/count and stays linked, else the
///   row is unlinked from the chain (head or predecessor), the slot count
///   decrements, and an emptied area-less (`w[11] == -1`) holder clears its
///   col 8; the list rebuilds via
///   [`crate::shell_menu::build_dialogue_menu`]`(21)`.
/// - a missing row (`s4 < 0`) on a BUY runs the no-op `add_gold(0)`.
///
/// Returns `z2 || the tab still holds items`. Reached by `menu_action(24)`
/// (the BUY confirm) and twice by `menu_action(19)`.
pub(crate) fn take_or_buy_container_item(
    g: &mut Game,
    z2: bool,
    clock: &dyn gothic_jvm::Clock,
) -> bool {
    use crate::world::{entity_row, entity_row_mut};
    let ia = (resolve_container_slot_base(g, g.canvas.interaction_target_id, None)
        + g.shell.container_tab) as usize;
    let mut s2 = (g.canvas.container_contents[ia] & 0xFFFF) as i16 as i32;
    let mut s3 = -1i32;
    let mut i2 = 0i32;
    let mut s4 = -1i32;
    while s2 != -1 {
        if g.shell.shop_row_b == i2 {
            s4 = (entity_row(g, g.world.entities[s2 as usize])[2] & 0xFFFF) as i16 as i32;
            break;
        }
        i2 += 1;
        s3 = s2;
        s2 = (entity_row(g, g.world.entities[s2 as usize])[1] & 0xFFFF) as i16 as i32;
    }
    if s4 >= 0 {
        let er4 = g.world.entities[s4 as usize];
        let mut i3 = 0i32;
        let mut i4 = -1i32;
        let z3 = (entity_row(g, er4)[3] & 0x100) != 0;
        if z2 {
            let row = entity_row(g, er4).clone();
            let mut price = crate::world::entity_value(g, &row);
            if z3 {
                price = price.wrapping_mul(g.canvas.spinner_value);
                i3 = entity_row(g, er4)[6];
                i4 = entity_row(g, er4)[4];
                entity_row_mut(g, er4)[6] = g.canvas.spinner_value;
            }
            if !add_gold(g, price.wrapping_neg()) {
                show_message_box_localized(g, 240, 230, 101, 106);
                if !z3 {
                    return true;
                }
                entity_row_mut(g, er4)[6] = i3;
                return true;
            }
        }
        if pick_up_object(g, s4, clock) {
            if z2 && z3 {
                i3 -= g.canvas.spinner_value;
                if i3 > 0 {
                    entity_row_mut(g, er4)[4] = i4;
                    entity_row_mut(g, er4)[6] = i3;
                }
            }
            if i3 == 0 {
                // Unlink the taken row from the container chain.
                let s5 = (entity_row(g, g.world.entities[s2 as usize])[1] & 0xFFFF) as i16 as i32;
                if s3 == -1 {
                    g.canvas.container_contents[ia] &= 0xFFFF0000u32 as i32;
                    g.canvas.container_contents[ia] |= s5 & 0xFFFF;
                } else {
                    let er3 = g.world.entities[s3 as usize];
                    entity_row_mut(g, er3)[1] &= 0xFFFF0000u32 as i32;
                    entity_row_mut(g, er3)[1] |= s5 & 0xFFFF;
                }
                let i6 =
                    ((ishr(g.canvas.container_contents[ia] & (0xFFFF0000u32 as i32), 16) as i16
                        as i32)
                        .wrapping_sub(1)) as i16 as i32;
                g.canvas.container_contents[ia] &= 0xFFFF;
                g.canvas.container_contents[ia] |= ishl(i6, 16) & (0xFFFF0000u32 as i32);
                if i6 == 0 && g.canvas.player_state[11] == -1 {
                    let erh = g.world.entities[g.canvas.interaction_target_id as usize];
                    entity_row_mut(g, erh)[8] = 0;
                }
            }
            let _ = crate::shell_menu::build_dialogue_menu(g, 21); // HG.f(21)
        }
    } else if z2 {
        let _ = add_gold(g, 0); // k(0) — the retail no-op debit
    }
    z2 || (ishr(g.canvas.container_contents[ia] & (0xFFFF0000u32 as i32), 16) as i16 as i32) > 0
}

/// `c.a:(II)V` — `take_item`. Remove `amount` units of the packed item `n`
/// (`(category << 16) | item_id`) from the inventory owner ([`Game::inventory`], R4/R6).
/// A STACKABLE category (`2`) with more held than taken (`count > amount`) decrements the
/// stack count (col 6) IN PLACE — the fully-ported path, one owner, no mirror. An exact
/// take (`count == amount`) drops the whole slot via the deep [`remove_item_slot`]
/// (`c.a:(IIIZZ)`) on its pure-removal path (`bl = true`: no world materialize; categories
/// 0/1 still unequip, while retail's category-3 arm skips equip cleanup; all categories run
/// quickslot-clear + slot-vacate). A non-stackable category removes each matching row via the
/// same deep path. Shape `[i2s,iand,ishr,isub]`.
pub(crate) fn take_item(g: &mut Game, n: i32, amount: i32) {
    let s = ishr(n & (0xFFFF0000u32 as i32), 16) as i16 as i32; // (short)((n & 0xFFFF0000) >> 16)
    let s2 = (n & 0xFFFF) as i16 as i32; // (short)(n & 0xFFFF)
    let mut n3 = item_count(g, s, s2); // c.a((int)s, (int)s2)
    let cat_len = g.canvas.inventory[s as usize].len();
    if s == 2 {
        for i in 0..cat_len {
            if g.canvas.inventory[s as usize][i][4] != s2 {
                continue;
            }
            if n3 > amount {
                // Partial take: decrement the stack in place over the one owner.
                let c6 = &mut g.canvas.inventory[s as usize][i][6];
                *c6 = c6.wrapping_sub(amount);
                return;
            }
            if n3 == amount {
                remove_item_slot(g, s, i as i32, n3, true, false);
            }
            return;
        }
    } else {
        for i in 0..cat_len {
            if g.canvas.inventory[s as usize][i][4] != s2 {
                continue;
            }
            remove_item_slot(g, s, i as i32, 1, true, false);
            n3 = n3.wrapping_sub(1);
            if n3 == 0 {
                return;
            }
        }
    }
}

/// `c.a:([I)Z` (jadx `a(int[])`) — `item_requirement_met`. Whether the player
/// meets an item slot's use/equip requirement: the slot's col-8 packs the required
/// attribute KIND in its low short (`0` → attribute 4, `1` → attribute 5; any
/// other kind means "no requirement", returns true) and the required VALUE in its
/// high short. The player's current attribute ([`player_stat`], `c.a:(IZ)I`, over
/// the one `player_state` owner) must be `>=` the required value. The inventory
/// row builder marks a slot the player cannot yet use (categories 0/1) with the
/// `0x8000` bit. Shape `[i2s, iand, ishr, i2s]`.
pub(crate) fn item_requirement_met(g: &Game, slot: &[i32]) -> bool {
    let i1 = (slot[8] & 0xFFFF) as i16 as i32; // (short)(slot[8] & 65535) — required attr kind
    let i2 = ishr(slot[8] & (0xFFFF0000u32 as i32), 16) as i16 as i32; // (short)((slot[8] & -65536) >> 16)
    let i3 = match i1 {
        0 => player_stat(g, 4, false), // a(4, false)
        1 => player_stat(g, 5, false), // a(5, false)
        _ => return true,              // default: no requirement
    };
    // if (i3 < i2) return false; else return true;
    i3 >= i2
}

/// `c.t:()V` (jadx `t`) — `reconcile_category2_stacks`. Clamp the category-2
/// (consumable/ammo) stacks in the ONE inventory owner ([`Game::inventory`],
/// R4/R6) against the two-half ammo budget packed in `player_state[53]` (`c.w[53]`,
/// low short = the type-26 budget, high short = the type-27 budget). For each
/// occupied category-2 slot whose def col-6 is 26 (or 27), the held stack (col 6)
/// beyond the remaining budget is removed by [`take_item`]; the budget half is
/// drawn down and, on underflow, clamped and marked touched. Any untouched budget
/// half is reset to 0 at the end. Called by [`crate::shell_menu::build_inventory_menu`]
/// before it reads the category-2 def table. Shape `[i2s, iand, ishr, i2s, isub,
/// iadd, i2s, iand, ior, ishl, iand, ior]`.
pub(crate) fn reconcile_category2_stacks(g: &mut Game) {
    // short i1 = (short)(w[53] & 65535); short i2 = (short)((w[53] & -65536) >> 16);
    let mut i1 = (g.canvas.player_state[53] & 0xFFFF) as i16 as i32;
    let mut i2 = ishr(g.canvas.player_state[53] & (0xFFFF0000u32 as i32), 16) as i16 as i32;
    let mut z3 = false; // the high (type-27) budget was touched
    let mut z4 = false; // the low (type-26) budget was touched
    let mut i5 = 0i32;
    while i5 < 15 {
        // if (a[2][i5][4] >= 0)
        if g.canvas.inventory[2][i5 as usize][4] >= 0 {
            // int[] iArr = c.a(a[2][i5]);  (entity_descriptor — Java NPEs on null)
            let def6 = {
                let slot = &g.canvas.inventory[2][i5 as usize];
                crate::world::entity_descriptor(g, slot)
                    .expect("c.t: category-2 slot has no def row (Java NPE)")[6]
            };
            let mut i7 = 0i32;
            if def6 == 26 {
                i7 = g.canvas.inventory[2][i5 as usize][6].wrapping_sub(i1); // a[2][i5][6] - i1
                if i7 < 0 {
                    i1 = i1.wrapping_add(i7); // i1 += i7
                                              // w[53] = (w[53] & -65536) | ((short)i1 & 65535);
                    g.canvas.player_state[53] &= 0xFFFF0000u32 as i32;
                    g.canvas.player_state[53] |= (i1 as i16 as i32) & 0xFFFF;
                }
                // G-34: bytecode 132-135 — the fall-through target of `ifge 132`:
                // the budget zero + touched flag run on BOTH paths, not only on
                // underflow. The first 26-slot always consumes the whole budget.
                i1 = 0;
                z4 = true;
            } else if def6 == 27 {
                i7 = g.canvas.inventory[2][i5 as usize][6].wrapping_sub(i2); // a[2][i5][6] - i2
                if i7 < 0 {
                    i2 = i2.wrapping_add(i7);
                    // w[53] = (w[53] & 65535) | (((short)i2 << 16) & -65536);
                    g.canvas.player_state[53] &= 0xFFFF;
                    g.canvas.player_state[53] |=
                        ishl(i2 as i16 as i32, 16) & (0xFFFF0000u32 as i32);
                }
                // G-34: the same both-paths tail for the 27 half.
                i2 = 0;
                z3 = true;
            }
            if i7 > 0 {
                // int i8 = ((short)a[2][i5][4] & 65535) | 131072; a(i8, i7);
                let i8 = ((g.canvas.inventory[2][i5 as usize][4] as i16 as i32) & 0xFFFF) | 131072;
                take_item(g, i8, i7);
            }
        }
        i5 = i5.wrapping_add(1);
    }
    if !z3 {
        // w[53] = (w[53] & 65535) | 0;
        g.canvas.player_state[53] &= 0xFFFF;
    }
    if !z4 {
        // w[53] = (w[53] & -65536) | 0;
        g.canvas.player_state[53] &= 0xFFFF0000u32 as i32;
    }
}

/// `c.d:([I)V` (jadx `d(int[])`) — `apply_consumable_effect`. Apply a consumable
/// item slot's effect over the ONE `player_state` owner: the item's `def_r` row
/// (`c.r[slot[4]]`) carries the stat column (col 3) and signed magnitude (col 6),
/// applied by the ported [`crate::world::apply_stat_delta`] (`c.a:(IIZZ[I)V`), then
/// the use sound `request_sound(33)`. Reached by [`use_inventory_item`] case 2. Shape `[]`.
fn apply_consumable_effect(g: &mut Game, slot: &[i32], clock: &dyn Clock) {
    // int[] iArr = c.r[slot[4]];  (def_r indexed by the slot's def column)
    let def = g.canvas.def_r[slot[4] as usize].clone();
    // a(iArr[6], iArr[3], true, false, w);  (apply_stat_delta over player_state)
    let god = g.canvas.god_mode;
    crate::world::apply_stat_delta(def[6], def[3], true, false, &mut g.canvas.player_state, god);
    crate::shell_sound::request_sound(g, 33, clock); // HG.m(33)
}

/// `c.a:(IIZ)Z` (CFR `a(int, int, boolean)`) — `can_equip`. Whether the player meets the
/// equip requirement of the item at slot `i3` of inventory category `i2` (only 0/1 reach
/// here): the slot's col-8 low short is the required attribute KIND (`0` → attribute 4,
/// `1` → attribute 5; any other → no requirement, always ok), its high short the required
/// VALUE, compared against [`player_stat`] over the ONE `player_state` owner. On failure,
/// when `z2` (show), it raises the R9 requirement message box ([`show_message_box`],
/// `c.a:(Ljava/lang/String;Ljava/lang/String;II)V`) — line 80 ("needs strength") for
/// attribute 4, 79 ("needs dexterity") for attribute 5. The silent (`!z2`) form is the
/// post-equip re-validation check. Shape `[i2s, iand, i2s, ishr]`.
fn can_equip(g: &mut Game, i2: i32, i3: i32, z2: bool) -> bool {
    let packed = g.canvas.inventory[i2 as usize][i3 as usize][8];
    let kind = (packed & 0xFFFF) as i16 as i32; // (short)(slot[8] & 65535)
    let req = ishr(packed & (0xFFFF_0000u32 as i32), 16) as i16 as i32; // (short)((slot[8] & -65536) >> 16)
    if kind == 0 {
        if player_stat(g, 4, false) >= req {
            return true;
        }
        if !z2 {
            return false;
        }
        let body = crate::shell_localization::localized_text(g, 80);
        let header = crate::shell_localization::localized_text(g, 230);
        show_message_box(g, &body, &header, 101, 106); // c.a(m9a(80), m9a(230), 101, 106)
        return false;
    }
    if kind != 1 || player_stat(g, 5, false) >= req {
        return true;
    }
    if !z2 {
        return false;
    }
    let body = crate::shell_localization::localized_text(g, 79);
    let header = crate::shell_localization::localized_text(g, 230);
    show_message_box(g, &body, &header, 101, 106); // c.a(m9a(79), m9a(230), 101, 106)
    false
}

/// `c.c:([IZ)V` (CFR `c(int[], boolean)`) — `apply_item_stat_effect`. Apply (`z2`) or
/// remove (`!z2`) the worn item `slot`'s stat contributions over the ONE `player_state`
/// owner (`c.w`, R4): the flat armour bonus (def cols 11..=13 → `w[27..=29]`, when flag
/// `0x80`) and the item's socketed-rune (slot cols 6/7 resolved through `def_g`) plus
/// inherent (def cols 5..=9) stat effects, each applied through the ported
/// [`crate::world::apply_stat_delta`] (`c.a:(IIZZ[I)V`) with the magnitude negated on
/// removal. The seven-entry effect scratch (the `c` static `int[7]`, cleared before every
/// use — modelled call-local here because it carries no cross-call state, R4) packs each
/// entry as `stat | (magnitude << 16)`.
pub(crate) fn apply_item_stat_effect(g: &mut Game, slot: &[i32], z2: bool) {
    // int[] iArrA = c.a(iArr);  (entity_descriptor — Java NPEs on a null def).
    let def = crate::world::entity_descriptor(g, slot)
        .cloned()
        .expect("apply_item_stat_effect: worn item slot has no def row");
    // flag 0x80 (armour): w[27..=29] += def[11..=13]  (-= on removal).
    if (slot[3] & 128) != 0 {
        for (k, col) in (11..=13usize).enumerate() {
            let d = def[col];
            let w = &mut g.canvas.player_state[27 + k];
            *w = if z2 {
                w.wrapping_add(d)
            } else {
                w.wrapping_sub(d)
            };
        }
    }
    // the effect scratch (the `c` static int[7], cleared before use).
    let mut scratch = [-1i32; 7];
    if (slot[3] & 64) != 0 || (slot[3] & 128) != 0 || (slot[3] & 8192) != 0 {
        // socketed runes: slot cols 6, 7 -> def_g rune stat (low) | packed magnitude (high).
        for i3 in 0..2usize {
            if slot[6 + i3] != -1 {
                let rune = ishr(slot[6 + i3] & (0xFFFF_0000u32 as i32), 16) as i16 as i32;
                let stat = (g.canvas.def_g[rune as usize][3] as i16 as i32) & 0xFFFF;
                let mag = ishl((slot[6 + i3] & 0xFFFF) as i16 as i32, 16) & (0xFFFF_0000u32 as i32);
                scratch[i3] = stat | mag;
            }
        }
        // inherent effects: def cols 5..=9.
        for i4 in 0..5usize {
            if def[5 + i4] != -1 {
                scratch[2 + i4] = def[5 + i4];
            }
        }
    }
    let god = g.canvas.god_mode;
    for entry in scratch {
        if entry != -1 {
            let stat = (entry & 0xFFFF) as i16 as i32; // low short — the stat selector
            let mut mag = ishr(entry & (0xFFFF_0000u32 as i32), 16) as i16 as i32; // high short — magnitude
            if !z2 {
                mag = mag.wrapping_mul(-1); // i6 *= -1 on removal
            }
            crate::world::apply_stat_delta(stat, mag, true, true, &mut g.canvas.player_state, god);
        }
    }
}

/// `c.a:(IIZ)V` (CFR `a(int, int, boolean)`, jadx `m69a`) — `apply_equip_effect`. Guard
/// (a `-1` category/ref, or a slot vacated to `col-4 == -1`, does nothing), then apply
/// (`z2`) / remove the item's stat effect over the one owner via [`apply_item_stat_effect`]
/// (`c.c:([IZ)V`). Distinct from the same-shaped requirement query [`can_equip`]
/// (`c.a:(IIZ)Z`), which the bytecode keeps apart by return descriptor.
pub(crate) fn apply_equip_effect(g: &mut Game, i2: i32, i3: i32, z2: bool) {
    if i2 == -1 || i3 == -1 || g.canvas.inventory[i2 as usize][i3 as usize][4] == -1 {
        return;
    }
    let slot = g.canvas.inventory[i2 as usize][i3 as usize].clone();
    apply_item_stat_effect(g, &slot, z2);
}

/// `c.d:(II)V` (jadx `d(int, int)`) — `use_inventory_item`. Use the item at slot `i4` of
/// inventory `category` over the ONE owner ([`Game::inventory`], R4/R6). Category 2 (a
/// CONSUMABLE) applies its effect then adjusts the stack: [`apply_consumable_effect`],
/// then the stack (col 6) is DECREMENTED in place when `> 1`, else the whole slot is
/// dropped (`col 4 = -1`) and any quickslot assignment (`player_state[31..=38]` keyed to
/// the packed `(category | ref<<16)`) is cleared/remapped.
///
/// **Increment 35-A — the EQUIP (wear/wield) categories.** Categories 0 (weapon → equip
/// slot `w[42]`), 1 (off-hand → `w[41]`), 3 (spell → the two-half `w[43]` / the toggle
/// `w[44]`, chosen by `def_h[..][10]`), and 4 (ammo → `w[45]`, which first unequips any
/// weapon) TOGGLE the equipped state over the ONE owner: an already-equipped ref clears
/// the slot, otherwise (gated by [`can_equip`], `c.a:(IIZ)Z`) the previous item's effect
/// is removed and the new item is worn, its stat effect applied via [`apply_equip_effect`]
/// (`c.a:(IIZ)V` → [`apply_item_stat_effect`]). Weapon/off-hand play the equip sound
/// (`HG.m(12)`/`HG.m(11)`). After the switch, a re-validation loop (which runs for every
/// category) removes any worn weapon/off-hand that the stat change left below its
/// requirement and warns once through the R9 message box.
///
/// Reached by the `c.Y` inventory USE action (`HG.q(14)` = `menu_action`). Shape
/// `[i2s, iand, i2s, ishl, iand, ior, isub, ior]`.
pub fn use_inventory_item(g: &mut Game, category: i32, i4: i32, clock: &dyn Clock) {
    match category {
        // case 0 — weapon. Toggle the equip slot w[42]; clear the ammo slot on equip.
        0 => {
            if g.canvas.player_state[42] != i4 {
                if can_equip(g, 0, i4, true) {
                    if g.canvas.player_state[42] != -1 {
                        apply_equip_effect(g, 0, g.canvas.player_state[42], false);
                        g.canvas.player_state[42] = -1;
                    }
                    g.canvas.player_state[42] = i4;
                    g.canvas.player_state[45] = -1;
                    apply_equip_effect(g, 0, g.canvas.player_state[42], true);
                }
            } else {
                apply_equip_effect(g, 0, g.canvas.player_state[42], false);
                g.canvas.player_state[42] = -1;
            }
            crate::shell_sound::request_sound(g, 12, clock); // HG.m(12)
        }
        // case 1 — off-hand. Toggle the equip slot w[41].
        1 => {
            if g.canvas.player_state[41] != i4 {
                if can_equip(g, 1, i4, true) {
                    if g.canvas.player_state[41] != -1 {
                        apply_equip_effect(g, 1, g.canvas.player_state[41], false);
                        g.canvas.player_state[41] = -1;
                    }
                    g.canvas.player_state[41] = i4;
                    apply_equip_effect(g, 1, g.canvas.player_state[41], true);
                }
            } else {
                apply_equip_effect(g, 1, g.canvas.player_state[41], false);
                g.canvas.player_state[41] = -1;
            }
            crate::shell_sound::request_sound(g, 11, clock); // HG.m(11)
        }
        2 => {
            // consumable: apply the effect, then adjust the stack.
            let slot = g.canvas.inventory[2][i4 as usize].clone(); // a[2][i4]
            apply_consumable_effect(g, &slot, clock); // d(a[2][i4])
            if g.canvas.inventory[2][i4 as usize][6] <= 1 {
                // The last one: drop the slot + fix any quickslot pointing at it.
                // int i2 = ((short)category & 65535) | (((short)i4 << 16) & -65536);
                let i2 = ((category as i16 as i32) & 0xFFFF)
                    | (ishl(i4 as i16 as i32, 16) & (0xFFFF0000u32 as i32));
                let mut i3 = 0i32;
                while i3 < 8 {
                    if i2 == g.canvas.player_state[(31 + i3) as usize] {
                        // w[39] &= ~(1 << i3);
                        g.canvas.player_state[39] &= !ishl(1, i3);
                        // w[31+i3] = (w[31+i3] & 65535) | (((short)a[2][i4][4] << 16) & -65536);
                        g.canvas.player_state[(31 + i3) as usize] &= 0xFFFF;
                        let def_hi = ishl(g.canvas.inventory[2][i4 as usize][4] as i16 as i32, 16)
                            & (0xFFFF0000u32 as i32);
                        g.canvas.player_state[(31 + i3) as usize] |= def_hi;
                    }
                    i3 = i3.wrapping_add(1);
                }
                g.canvas.inventory[2][i4 as usize][4] = -1; // a[2][i4][4] = -1
            } else {
                // decrement the stack in place — the one owner.
                g.canvas.inventory[2][i4 as usize][6] =
                    g.canvas.inventory[2][i4 as usize][6].wrapping_sub(1);
            }
        }
        // case 3 — spell. `def_h[slot[4]][10] == 1` is a single toggle slot (w[44]);
        // `== 0` is the two-half w[43] pack (fill the first free short, or clear a match).
        3 => {
            let slot4 = g.canvas.inventory[3][i4 as usize][4];
            let n4 = g.canvas.def_h[slot4 as usize][10];
            if n4 == 1 {
                if g.canvas.player_state[44] != -1 {
                    apply_equip_effect(g, 3, g.canvas.player_state[44], false);
                }
                if g.canvas.player_state[44] != i4 {
                    g.canvas.player_state[44] = i4;
                    apply_equip_effect(g, 3, g.canvas.player_state[44], true);
                } else {
                    g.canvas.player_state[44] = -1;
                }
            } else if n4 == 0 {
                let n3 = g.canvas.player_state[43];
                let lo = (n3 & 0xFFFF) as i16 as i32; // (short)(w[43] & 65535)
                let hi = ishr(n3 & (0xFFFF_0000u32 as i32), 16) as i16 as i32; // (short)((w[43] & -65536) >> 16)
                if lo == i4 {
                    apply_equip_effect(g, 3, lo, false);
                    g.canvas.player_state[43] &= 0xFFFF_0000u32 as i32;
                    g.canvas.player_state[43] |= 0xFFFF;
                } else if hi == i4 {
                    apply_equip_effect(g, 3, hi, false);
                    g.canvas.player_state[43] &= 0xFFFF;
                    g.canvas.player_state[43] |= 0xFFFF_0000u32 as i32;
                } else if lo == -1 {
                    g.canvas.player_state[43] &= 0xFFFF_0000u32 as i32;
                    g.canvas.player_state[43] |= (i4 as i16 as i32) & 0xFFFF;
                    let v = (g.canvas.player_state[43] & 0xFFFF) as i16 as i32;
                    apply_equip_effect(g, 3, v, true);
                } else if hi == -1 {
                    g.canvas.player_state[43] &= 0xFFFF;
                    g.canvas.player_state[43] |=
                        ishl(i4 as i16 as i32, 16) & (0xFFFF_0000u32 as i32);
                    let v =
                        ishr(g.canvas.player_state[43] & (0xFFFF_0000u32 as i32), 16) as i16 as i32;
                    apply_equip_effect(g, 3, v, true);
                }
            }
        }
        // case 4 — ammo. Unequip any weapon first, then toggle the ammo slot w[45].
        4 => {
            if g.canvas.player_state[42] != -1 {
                apply_equip_effect(g, 0, g.canvas.player_state[42], false);
                g.canvas.player_state[42] = -1;
            }
            if g.canvas.player_state[45] != i4 {
                g.canvas.player_state[45] = i4;
            } else {
                g.canvas.player_state[45] = -1;
            }
        }
        _ => {} // category 5 (and any other): no per-category action.
    }

    // The post-equip re-validation loop (the `c.d` tail, run after EVERY category):
    // equipping changes stats, which can leave an already-worn weapon/off-hand below its
    // requirement; remove any such item over the one owner and warn once. Faithful to the
    // bytecode, the off-hand removal calls `apply_equip_effect` with category 0.
    let mut weapon_dropped = false; // CFR n4
    let mut offhand_dropped = false; // CFR n3
    loop {
        if g.canvas.player_state[42] != -1 && !can_equip(g, 0, g.canvas.player_state[42], false) {
            apply_equip_effect(g, 0, g.canvas.player_state[42], false);
            g.canvas.player_state[42] = -1;
            weapon_dropped = true;
            continue;
        }
        if g.canvas.player_state[41] == -1 || can_equip(g, 1, g.canvas.player_state[41], false) {
            break;
        }
        apply_equip_effect(g, 0, g.canvas.player_state[41], false);
        g.canvas.player_state[41] = -1;
        offhand_dropped = true;
    }
    if weapon_dropped || offhand_dropped {
        let mut body = String::new();
        if weapon_dropped {
            body.push_str(&crate::shell_localization::localized_text(g, 88));
            body.push('\n');
        }
        if offhand_dropped {
            body.push_str(&crate::shell_localization::localized_text(g, 87));
        }
        let header = crate::shell_localization::localized_text(g, 230);
        show_message_box(g, &body, &header, 101, 106); // c.a(String, m9a(230), 101, 106)
    }
}

// --- the trigger-script byte reader (baload sign-extends to int, then the shifts).
#[inline]
fn script_rd_byte(b: &[i8], pc: &mut i32) -> i32 {
    let v = b[*pc as usize] as i32; // byte -> int (sign extend)
    *pc = pc.wrapping_add(1);
    v
}
#[inline]
fn script_rd_short(b: &[i8], pc: &mut i32) -> i32 {
    // (short)(byArray[pc++] << 8 & 0xFF00 | byArray[pc++] & 0xFF)
    let hi = script_rd_byte(b, pc);
    let lo = script_rd_byte(b, pc);
    ((ishl(hi, 8) & 0xFF00) | (lo & 0xFF)) as i16 as i32
}
#[inline]
fn script_rd_i24(b: &[i8], pc: &mut i32) -> i32 {
    // byArray[pc++] << 16 & 0xFF0000 | (short)(byArray[pc++] << 8 & 0xFF00 | byArray[pc++] & 0xFF)
    let b0 = script_rd_byte(b, pc);
    let hi = script_rd_byte(b, pc);
    let lo = script_rd_byte(b, pc);
    (ishl(b0, 16) & 0xFF_0000) | (((ishl(hi, 8) & 0xFF00) | (lo & 0xFF)) as i16 as i32)
}

/// `c.g:([II)V` — `run_script_action`, the per-trigger byte-script interpreter: a
/// tiny stack machine that drives the story beats. It executes the byte-script
/// `placement_blobs[slot[2]]` (`c.b[k[n][2]]`) for an armed active-script slot
/// (`active_scripts[n]`, `c.k[n]`), stepping opcodes until it yields (a wait / a
/// dialogue / a conversation blocks the slot for the player) or runs off the end.
///
/// The slot's own cells are its registers: `[3]` PC, `[4]` the pending opcode, `[5..8]`
/// the decoded operands, `[9]` the evaluation-stack pointer (`n8`, base 16 — the stack
/// lives in `[16..20]`). Each step first DECODES the opcode's operands (a fully-visible
/// pure byte read, ported in full below), then EXECUTES it. `[0] == 2` at the top means
/// the slot is blocked on a modal the player must dismiss (the dialogue re-arms it),
/// so the interpreter returns immediately.
///
/// **Opcodes ported (increment 29):** the control flow (1 wait, 17–23 jumps, 26/27
/// compare), the five script globals (33 read / 34 set / 35 add, over
/// [`Game::script_global_h`] …), the story/quest FLAGS (36 test / 37 set / 38 clear,
/// over [`Game::progress_mask_d`] = `c.D`), the trigger enable/disable (3 disarm self, 4
/// disable, 5 enable, over [`Game::trigger_table`] = `c.t`), and the dialogue start (53
/// speaker name, 50 conversation line).
///
/// **Inventory opcodes ported (increment 30):** the pure item-table QUERIES over the one
/// inventory owner ([`Game::inventory`] = `c.a:[[[I`, R4/R6) — 68 (count ≥ threshold via
/// [`item_count`]), 72 (player stat via [`player_stat`]), 70/71 (weapon/off-hand equip
/// checks over `player_state`) — and the TAKE 69 ([`take_item`]): a stackable partial take
/// decrements the count in place; the full-stack / non-stackable drop runs the deep
/// [`remove_item_slot`] (ported inc-38-A, the pure-removal `bl = true` path). The
/// reward/debit 64/65 and give/has-room 66/67 arms operate over those same owners.
///
/// **Dialogue-choice + message-box opcodes ported (increment 32):** 49 appends a choice
/// option ([`choice_append`]); 51 branches on the selection (`if az == n4 goto n5`, over
/// the one [`Game::conversation_choice_index`] owner); 2 pops a message-box dialogue line
/// and blocks the slot ([`set_dialog_context`] + [`show_message_box_localized`]) — the
/// `menu_action` soft-key arms (103/104/105) resume it. The LP-training 54/55 pair
/// builds the affordable 1/5/10 menu, charges the chosen tier, and loops through
/// prompts 471/472 over the shared conversation screen.
///
/// **Travel-confirm ported (increment 34):** 41 opens the TRAVEL-CONFIRM box — stash the
/// teleport target into the one M/R/ag owner ([`set_dialog_context`]), build the confirm
/// prompt from the localized destination name, open the STRING message box
/// ([`show_message_box`]) with the OK/Cancel soft keys 100/101, block the slot, and record
/// it as the pending [`Game::travel_resume_slot`]; the `menu_action` 100 (OK) arm resumes
/// the slot and fires the same map-teleport as opcode 45, 101 (Cancel) frees it.
///
/// **Campaign opcodes ported (increment 33):** 45 the MAP TELEPORT — fire the type-10
/// leave triggers ([`dispatch_trigger`] bl=true, now threading the clock), configure the
/// destination map load ([`crate::level_load_task::configure_map_load`]) and arm the load
/// task (`load_task_active`), ending the script; 46 the player FACING (`w[30]` + the
/// `a.e` door-facing override [`teleport_player`] consumes on the next map's spawn); 48 the
/// entity col-12 low-short reset over `npc_entities`; 64/65 the REWARD/debit stat grants
/// over the one `player_state` owner ([`crate::world::apply_stat_delta`]); 80/81 the QUEST
/// objective start/advance/complete over the one [`Game::quest_table`] owner (R6).
///
/// **Sound / has-item / quest-marker ported (increment 41-A):** 73 PLAYS a sound over
/// the one sound owner ([`crate::shell_sound::request_sound`], `HG.m(n4)`); 67 the
/// HAS-ITEM query resolves the item instance ([`crate::world::resolve_instance`]) and
/// pushes whether inventory category `n4` has room ([`inventory_has_room`],
/// `c.b:(I[I)Z`, a pure read over the one inventory owner); 75 the QUEST-OBJECTIVE
/// MARKER sets the destination area (`Q` = [`Game::hud_action_id`]), icon (`ax`), and
/// teleport spawn (`Y`/`aw`) over their one owners, resetting text-region 10's scroll
/// ([`set_font_slot`], `c.f(10, -2, 0)`) when the destination area changes.
///
/// Every opcode present in retail's dispatch table is implemented. As in retail, an
/// unknown opcode is consumed as a one-byte silent no-op by the `_` arm.
pub(crate) fn run_script_action(g: &mut Game, n: i32, clock: &dyn Clock) {
    let slot = n as usize;
    // int[] nArray2 = t[nArray[1]];  byte[] byArray = b[nArray[2]];
    let trigger_idx = g.canvas.active_scripts[slot][1] as usize;
    let script_id = g.canvas.active_scripts[slot][2] as usize;
    let by_array: Vec<i8> = g.canvas.placement_blobs[script_id].clone();
    let mut n2 = g.canvas.active_scripts[slot][3]; // PC
    let mut n3 = g.canvas.active_scripts[slot][4]; // pending opcode
    let mut n4 = g.canvas.active_scripts[slot][5]; // operand registers
    let mut n5 = g.canvas.active_scripts[slot][6];
    let mut n6 = g.canvas.active_scripts[slot][7];
    let mut n7 = g.canvas.active_scripts[slot][8];
    let mut n8 = g.canvas.active_scripts[slot][9]; // evaluation-stack pointer
    let mut bl = false; // ran off the end of the byte-script
    let mut bl2 = false; // yield this frame (a wait / dialogue blocked the slot)
    loop {
        if g.canvas.active_scripts[slot][0] == 2 {
            return; // blocked on a modal the player must dismiss
        }
        if n3 == 0 {
            if n2 >= by_array.len() as i32 {
                bl = true;
                break;
            }
            n3 = script_rd_byte(&by_array, &mut n2); // n3 = byArray[n2++]
                                                     // --- operand decode (fully visible; ported in full) ---
            match n3 {
                1 | 4 | 5 | 33 | 46 | 48 | 72 | 73 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                }
                17 | 18 | 19 | 27 => {
                    n4 = script_rd_short(&by_array, &mut n2);
                }
                20..=22 => {
                    // Java `case 20: case 21: case 22:` — pop; compare; branch.
                    n4 = script_rd_short(&by_array, &mut n2);
                    n5 = script_rd_short(&by_array, &mut n2);
                }
                2 => {
                    n4 = script_rd_i24(&by_array, &mut n2);
                    n5 = script_rd_i24(&by_array, &mut n2);
                    n6 = script_rd_byte(&by_array, &mut n2);
                }
                34 | 35 | 39 | 40 | 47 | 66 | 67 | 36 | 37 | 38 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_byte(&by_array, &mut n2);
                }
                54 => {
                    g.canvas.script_scratch_ah = n2.wrapping_sub(1); // ah = n2 - 1
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_short(&by_array, &mut n2);
                    n6 = script_rd_short(&by_array, &mut n2);
                }
                51 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_short(&by_array, &mut n2);
                }
                41 | 45 => {
                    n4 = script_rd_short(&by_array, &mut n2);
                    n5 = script_rd_byte(&by_array, &mut n2);
                    n6 = script_rd_byte(&by_array, &mut n2);
                }
                49 | 53 => {
                    n4 = script_rd_i24(&by_array, &mut n2);
                }
                50 => {
                    n4 = script_rd_short(&by_array, &mut n2);
                    n5 = script_rd_i24(&by_array, &mut n2);
                }
                81 => {
                    // ONE byte then an i24 (crosswalk finding G-4): the bytecode's
                    // case-81 decode is `baload; istore 6` then the 3-byte read —
                    // grouping 81 with 50's short+i24 desynced the script PC by one
                    // byte for every script that completes a quest objective.
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_i24(&by_array, &mut n2);
                }
                44 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_byte(&by_array, &mut n2);
                    n6 = script_rd_byte(&by_array, &mut n2);
                    n7 = script_rd_byte(&by_array, &mut n2);
                }
                42 | 43 | 74 | 68 | 69 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_byte(&by_array, &mut n2);
                    n6 = script_rd_byte(&by_array, &mut n2);
                }
                64 | 65 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_short(&by_array, &mut n2);
                }
                80 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_i24(&by_array, &mut n2);
                    n6 = script_rd_i24(&by_array, &mut n2);
                    n7 = script_rd_byte(&by_array, &mut n2);
                }
                75 => {
                    n4 = script_rd_byte(&by_array, &mut n2);
                    n5 = script_rd_short(&by_array, &mut n2);
                    n6 = script_rd_byte(&by_array, &mut n2);
                    n7 = script_rd_byte(&by_array, &mut n2);
                }
                55 => {
                    n4 = script_rd_short(&by_array, &mut n2);
                    n5 = script_rd_short(&by_array, &mut n2);
                    n6 = script_rd_short(&by_array, &mut n2);
                }
                _ => {} // opcodes that read no operands
            }
        }
        let mut bl3 = true;
        match n3 {
            1 => {
                // wait one frame per remaining count; raise the input gate while waiting.
                n4 = n4.wrapping_sub(1);
                if n4 >= 0 {
                    bl3 = false;
                    bl2 = true;
                    g.canvas.script_gate_o = true; // o = true
                }
            }
            17 => n2 = n4, // unconditional jump
            18 => {
                // pop; jump if nonzero
                n8 = n8.wrapping_sub(1);
                if g.canvas.active_scripts[slot][n8 as usize] != 0 {
                    n2 = n4;
                }
            }
            19 => {
                n8 = n8.wrapping_sub(1);
                if g.canvas.active_scripts[slot][n8 as usize] == 0 {
                    n2 = n4;
                }
            }
            20 => {
                n8 = n8.wrapping_sub(1);
                if g.canvas.active_scripts[slot][n8 as usize] < n4 {
                    n2 = n5;
                }
            }
            21 => {
                n8 = n8.wrapping_sub(1);
                if g.canvas.active_scripts[slot][n8 as usize] > n4 {
                    n2 = n5;
                }
            }
            22 => {
                n8 = n8.wrapping_sub(1);
                if g.canvas.active_scripts[slot][n8 as usize] == n4 {
                    n2 = n5;
                }
            }
            23 => {
                n8 = n8.wrapping_sub(1);
                if g.canvas.active_scripts[slot][n8 as usize] != n4 {
                    n2 = n5;
                }
            }
            26 | 27 => {
                // 26 falls through into 27: pop into n4, then pop into n5 and push sign.
                if n3 == 26 {
                    n8 = n8.wrapping_sub(1);
                    n4 = g.canvas.active_scripts[slot][n8 as usize];
                }
                n8 = n8.wrapping_sub(1);
                n5 = g.canvas.active_scripts[slot][n8 as usize];
                let n9 = if n5 > n4 {
                    1
                } else if n5 < n4 {
                    -1
                } else {
                    0
                };
                g.canvas.active_scripts[slot][n8 as usize] = n9;
                n8 = n8.wrapping_add(1);
            }
            33 => {
                // push a script global variable selected by n4 (0..4).
                let pushed = match n4 {
                    0 => Some(g.canvas.script_global_h),
                    1 => Some(g.canvas.script_global_b),
                    2 => Some(g.canvas.script_global_n),
                    3 => Some(g.canvas.script_global_ak),
                    4 => Some(g.canvas.script_global_a),
                    _ => None,
                };
                if let Some(v) = pushed {
                    g.canvas.active_scripts[slot][n8 as usize] = v;
                    n8 = n8.wrapping_add(1);
                }
            }
            34 => match n4 {
                0 => g.canvas.script_global_h = n5,
                1 => g.canvas.script_global_b = n5,
                2 => g.canvas.script_global_n = n5,
                3 => g.canvas.script_global_ak = n5,
                4 => g.canvas.script_global_a = n5,
                _ => {}
            },
            35 => match n4 {
                0 => g.canvas.script_global_h = g.canvas.script_global_h.wrapping_add(n5),
                1 => g.canvas.script_global_b = g.canvas.script_global_b.wrapping_add(n5),
                2 => g.canvas.script_global_n = g.canvas.script_global_n.wrapping_add(n5),
                3 => g.canvas.script_global_ak = g.canvas.script_global_ak.wrapping_add(n5),
                4 => g.canvas.script_global_a = g.canvas.script_global_a.wrapping_add(n5),
                _ => {}
            },
            36 => {
                // push whether flag bit (D[n4] & 1<<n5) is set.
                let v = if (g.canvas.progress_mask_d[n4 as usize] & ishl(1, n5)) != 0 {
                    1
                } else {
                    0
                };
                g.canvas.active_scripts[slot][n8 as usize] = v;
                n8 = n8.wrapping_add(1);
            }
            37 => g.canvas.progress_mask_d[n4 as usize] |= ishl(1, n5),
            38 => g.canvas.progress_mask_d[n4 as usize] &= !ishl(1, n5),
            3 => g.canvas.trigger_table[trigger_idx][1] = 0, // disarm this trigger
            4 => g.canvas.trigger_table[n4 as usize][1] = 0, // disable trigger n4
            5 => g.canvas.trigger_table[n4 as usize][1] = 1, // enable trigger n4
            53 => g.canvas.conversation_name_id = n4,        // set the speaker name text id
            2 => {
                // pop a message-box dialogue line: stash the resume slot (M = this
                // slot), block the slot ([0]=2), and open the box by id — a yes/no box
                // (soft keys 103/104) when n6==1, else a plain acknowledge (105/105).
                // The soft-key arms of `menu_action` re-arm the slot on dismissal.
                set_dialog_context(g, n, 0, 0); // c.c(n, 0, 0)
                g.canvas.active_scripts[slot][0] = 2; // nArray[0] = 2 (block)
                if n6 == 1 {
                    show_message_box_localized(g, n4, n5, 103, 104); // c.b(n4, n5, 103, 104)
                } else {
                    show_message_box_localized(g, n4, n5, 105, 105); // c.b(n4, n5, 105, 105)
                }
                bl2 = true;
            }
            49 => choice_append(g, n4), // append a dialogue choice option
            51 => {
                // choice branch: if the selected choice (az) == n4, jump to PC n5.
                // `conversation_choice_index` (`az`) is the ONE owner the choice nav
                // (c.U) writes, the choice paint (c.s) highlights, and this compare
                // reads — R4. Opcode 55's LP-training commit reads the same owner.
                if g.canvas.conversation_choice_index == n4 {
                    n2 = n5;
                }
            }
            50 => {
                // start (or advance to) a scrolling conversation line; block the slot.
                start_conversation(g, n4, n5, Some(slot), clock); // c.a(n4, n5, nArray)
                g.canvas.script_gate_o = false; // o = false
                bl2 = true;
            }
            68 => {
                // push whether the held count of item n5 (category n4) meets threshold n6.
                let n17 = item_count(g, n4, n5); // c.a(n4, n5)
                g.canvas.active_scripts[slot][n8 as usize] = if n17 >= n6 { 1 } else { 0 };
                n8 = n8.wrapping_add(1);
            }
            69 => {
                // take n6 of the packed item (category n4 high short, id n5 low short).
                let packed = ((n5 as i16 as i32) & 0xFFFF)
                    | (ishl(n4 as i16 as i32, 16) & (0xFFFF0000u32 as i32));
                take_item(g, packed, n6); // c.a((short)n5&0xFFFF | (short)n4<<16&0xFFFF0000, n6)
            }
            70 => {
                // push whether a weapon is equipped (w[42] >= 0).
                g.canvas.active_scripts[slot][n8 as usize] =
                    if g.canvas.player_state[42] >= 0 { 1 } else { 0 };
                n8 = n8.wrapping_add(1);
            }
            71 => {
                // push whether the off-hand slot is equipped (w[41] >= 0).
                g.canvas.active_scripts[slot][n8 as usize] =
                    if g.canvas.player_state[41] >= 0 { 1 } else { 0 };
                n8 = n8.wrapping_add(1);
            }
            72 => {
                // push the player stat selected by n4 (the low-short reading).
                let v = player_stat(g, n4, false); // c.a(n4, false)
                g.canvas.active_scripts[slot][n8 as usize] = v;
                n8 = n8.wrapping_add(1);
            }
            45 => {
                // MAP TELEPORT — the campaign's level change. Fire the type-10
                // map-leave triggers with the immediate inline run (`c.a(10,…,true)`),
                // configure the destination map load (`a.a(HG.a, map, spawnX, spawnY,
                // false)` — the canvas handle is collapsed into `Game`, R4), arm the
                // load task (`new Thread(a).start()`), and end this script (`bl`). The
                // pumped load task then loads the new map through the ported load path.
                dispatch_trigger(g, 10, 0, 0, 0, 0, true, clock); // c.a(10,0,0,0,0,true)
                crate::level_load_task::configure_map_load(g, n4, n5, n6, false); // a.a(HG.a, n4,n5,n6,false)
                g.canvas.load_task_active = true; // new Thread(a).start()
                bl = true;
            }
            41 => {
                // TRAVEL-CONFIRM box — the door/travel flow's confirm gate. Stash the
                // teleport target (dest map `n4`, spawn `(n5, n6)`) into the ONE M/R/ag
                // resume-context owner (`set_dialog_context`), build the confirm prompt
                // from the localized destination name (chosen by the player's current
                // area `w[11]`), open the STRING message box with the OK/Cancel soft
                // keys (100/101), BLOCK this slot (`[0]=2`), record it as the pending
                // travel-confirm resume slot (Java `z = nArray; g = n;` — the one
                // `travel_resume_slot` owner, R4), and yield. `menu_action` 100 (OK)
                // resumes this slot and fires the same map-teleport as opcode 45; 101
                // (Cancel) frees the slot with no teleport. The box soft keys are
                // 100/101 — NOT 102 (case 102 is a distinct sibling confirm's OK arm).
                set_dialog_context(g, n4, n5, n6); // c.c(n4, n5, n6): M=n4, R=n5, ag=n6
                let w11 = g.canvas.player_state[11]; // w[11]
                let (body, header_id) = if w11 == -1 {
                    // no destination area known: name both waypoints; the header id
                    // depends on the map currently loading (`a.s`).
                    let a85 = crate::shell_localization::localized_text(g, 85); // HG.a(85)
                    let a86 = crate::shell_localization::localized_text(g, 86); // HG.a(86)
                    let hid = if g.world.gen_terrain_kind == 2 {
                        435
                    } else {
                        436
                    }; // a.s == 2 ? 435 : 436
                    (format!("{a85} {a86}"), hid)
                } else if w11 <= n4 {
                    let a84 = crate::shell_localization::localized_text(g, 84); // HG.a(84)
                    (a84, 315i32.wrapping_add(n4)) // 315 + n4
                } else {
                    let a85 = crate::shell_localization::localized_text(g, 85); // HG.a(85)
                    (a85, 315i32.wrapping_add(w11)) // 315 + w[11]
                };
                let header = crate::shell_localization::localized_text(g, header_id); // HG.a(n10)
                show_message_box(g, &body, &header, 100, 101); // c.a(string, HG.a(n10), 100, 101)
                g.canvas.active_scripts[slot][0] = 2; // nArray[0] = 2 (block)
                g.canvas.travel_resume_slot = n; // z = nArray; g = n
                bl2 = true;
            }
            46 => {
                // set the player facing NOW (`w[30]`) and stash the door-facing
                // override (`a.e`) the NEXT map's spawn (`teleport_player`) consumes.
                g.canvas.player_state[30] = n4; // c.w[30] = n4
                g.world.door_facing = n4; // a.e = n4
            }
            48 => {
                // clear an entity's col-12 low short to 0xFFFF (-1): reset the run-time
                // combat/HP-scratch short of `npc_entities[n4]` (`q[n4]`).
                g.canvas.npc_entities[n4 as usize][12] &= 0xFFFF_0000u32 as i32;
                g.canvas.npc_entities[n4 as usize][12] |= 0xFFFF;
            }
            64 => {
                // REWARD / stat grant: apply a positive stat delta over the ONE
                // `player_state` owner (`c.a(n4, n5, true, false, w)` = the ported
                // `apply_stat_delta`; the `bl` sign arg is true here).
                let god = g.canvas.god_mode;
                crate::world::apply_stat_delta(
                    n4,
                    n5,
                    true,
                    false,
                    &mut g.canvas.player_state,
                    god,
                ); // c.a(n4, n5, true, false, w)
            }
            65 => {
                // stat DEBIT: the same over-one-owner apply with the sign arg false.
                let god = g.canvas.god_mode;
                crate::world::apply_stat_delta(
                    n4,
                    n5,
                    false,
                    false,
                    &mut g.canvas.player_state,
                    god,
                ); // c.a(n4, n5, false, false, w)
            }
            80 => {
                // QUEST objective start/advance over the ONE quest-table owner
                // (`c.s[n4]`, R6): set the current value (col 1), grow the span (col 2)
                // to n6-n5 when larger, flag the row active (low short 1) if it had no
                // status, and stamp the objective id (n7) into the high short of col 0.
                g.canvas.quest_table[n4 as usize][1] = n5; // s[n4][1] = n5
                let n18 = n6.wrapping_sub(n5);
                if n18 > g.canvas.quest_table[n4 as usize][2] {
                    g.canvas.quest_table[n4 as usize][2] = n18; // s[n4][2] = n6 - n5
                }
                if (g.canvas.quest_table[n4 as usize][0] & 0xFFFF) as i16 as i32 == 0 {
                    g.canvas.quest_table[n4 as usize][0] &= 0xFFFF_0000u32 as i32;
                    g.canvas.quest_table[n4 as usize][0] |= 1; // status = active
                }
                g.canvas.quest_table[n4 as usize][0] &= 0xFFFF; // clear the high short
                g.canvas.quest_table[n4 as usize][0] |=
                    ishl(n7 as i16 as i32, 16) & (0xFFFF_0000u32 as i32); // objective id
            }
            81 => {
                // QUEST objective COMPLETE over the ONE owner: set the status short to
                // 2 (done) and, when n5 exceeds the recorded span, snap col 2 to the
                // remaining distance (`n5 - s[n4][1]`).
                g.canvas.quest_table[n4 as usize][0] &= 0xFFFF_0000u32 as i32;
                g.canvas.quest_table[n4 as usize][0] |= 2; // status = done
                if n5 > g.canvas.quest_table[n4 as usize][2] {
                    g.canvas.quest_table[n4 as usize][2] =
                        n5.wrapping_sub(g.canvas.quest_table[n4 as usize][1]); // s[n4][2] = n5 - s[n4][1]
                }
            }
            39 => {
                // ENTITY SPAWN — resolve the instance (`c.b(n4,n5)`), then un-hide
                // and link it into the world (`a.a(nArray8)`) UNLESS a story-progress
                // mask says it was already consumed. The seven flag→mask pairs are
                // resolved by descriptor against the 1-D `int[]` statics (R10): 0x80→M
                // (`level_bitmask_m`), 0x40→t (`level_bitmask_t`), 0x20→s
                // (`enemies_killed_mask`), 0x100→O (`level_bitmask_o`), 0x200→K
                // (`level_bitmask_k`), 0x400→p (`level_bitmask_p`), 0x2000→J
                // (`level_bitmask_j`). Polarity from the bytecode (jadx's empty-body
                // decode is wrong): suppress iff any `(flags & bit) != 0 && (mask[w11]
                // & 1<<n11) != 0`. The sound tail (`e++` + region sound) fires only for
                // a counted, non-hostile `0x20` actor.
                let er = crate::world::resolve_instance(n4, n5)
                    .expect("opcode 39 spawn: category 0..7 resolves");
                // c.a(nArray8): the def descriptor; null ⇒ skip the story-mask gate.
                let has_desc =
                    crate::world::entity_descriptor(g, crate::world::entity_row(g, er)).is_some();
                let mut n14 = 1; // z3 — spawn unless a mask suppresses it
                if has_desc && g.canvas.player_state[11] >= 0 {
                    let row = crate::world::entity_row(g, er);
                    let n13 = row[3]; // flags
                    let bit = ishl(1, ((row[2] & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32); // 1<<n11
                    let n12 = g.canvas.player_state[11] as usize; // area = w[11]
                    let suppressed = ((n13 & 0x80) != 0
                        && (g.canvas.level_bitmask_m[n12] & bit) != 0)
                        || ((n13 & 0x40) != 0 && (g.canvas.level_bitmask_t[n12] & bit) != 0)
                        || ((n13 & 0x20) != 0 && (g.canvas.enemies_killed_mask[n12] & bit) != 0)
                        || ((n13 & 0x100) != 0 && (g.canvas.level_bitmask_o[n12] & bit) != 0)
                        || ((n13 & 0x200) != 0 && (g.canvas.level_bitmask_k[n12] & bit) != 0)
                        || ((n13 & 0x400) != 0 && (g.canvas.level_bitmask_p[n12] & bit) != 0)
                        || ((n13 & 0x2000) != 0 && (g.canvas.level_bitmask_j[n12] & bit) != 0);
                    if suppressed {
                        n14 = 0;
                    }
                }
                if n14 != 0 {
                    crate::world::entity_row_mut(g, er)[3] &= 0xFFFE_FFFFu32 as i32; // clear hidden 0x10000
                    if crate::world::entity_row(g, er)[3] & 2 == 0 {
                        crate::world::link_entity(g, er); // a.a(nArray8)
                    }
                }
                let (f3, hi) = {
                    let row = crate::world::entity_row(g, er);
                    (
                        row[3],
                        ((row[2] & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32,
                    )
                };
                if f3 & 0x20 != 0 && !crate::npc::entity_def_type_is_hostile(g, hi as usize) {
                    g.canvas.active_enemy_count = g.canvas.active_enemy_count.wrapping_add(1); // ++e
                    if crate::shell_sound::sound_state(g, 2) != 0 {
                        crate::shell_sound::stop_all_sounds(g); // HG.k()
                        crate::shell_sound::request_sound(g, 2, clock); // HG.m(2)
                    }
                }
            }
            40 => {
                // ENTITY DESPAWN — set the hidden bit (`0x10000`) and, if the instance
                // is linked (`0x2`), unlink it from the world (`a.b(nArray7)`). The
                // sound tail decrements the live-enemy tally for a counted non-hostile
                // `0x20` actor and, when it hits zero, restarts the region music.
                let er = crate::world::resolve_instance(n4, n5)
                    .expect("opcode 40 despawn: category 0..7 resolves");
                crate::world::entity_row_mut(g, er)[3] |= 0x10000;
                if crate::world::entity_row(g, er)[3] & 2 != 0 {
                    crate::world::unlink_entity(g, er); // a.b(nArray7)
                }
                let (f3, hi) = {
                    let row = crate::world::entity_row(g, er);
                    (
                        row[3],
                        ((row[2] & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32,
                    )
                };
                if f3 & 0x20 != 0 && !crate::npc::entity_def_type_is_hostile(g, hi as usize) {
                    g.canvas.active_enemy_count = g.canvas.active_enemy_count.wrapping_sub(1); // --e
                    let ad = g.canvas.region_music_track;
                    if g.canvas.active_enemy_count <= 0
                        && crate::shell_sound::sound_state(g, ad) != 0
                    {
                        crate::shell_sound::stop_all_sounds(g); // HG.k()
                        crate::shell_sound::request_sound(g, ad, clock); // HG.m(ad)
                    }
                }
            }
            42 => script_move_entity(g, n4, n5, n6, clock),
            43 => crate::world::reposition_npc(g, n4, n5, n6), // c.b(n4,n5,n6)
            74 => {
                // The Java `case 74:` runs its own block then FALLS THROUGH into
                // `case 42:` (no `break` — confirmed in the bytecode: the `S != null`
                // block `goto`s to the start of case 42's body at offset 3349, and the
                // `S == null` block drops straight into it). With the occupancy grid
                // allocated it sets the col-13 `0x20000` order bit + clears the col-20
                // low short to -1; off-map it is the reposition + type-14 trigger scan.
                if !g.canvas.tile_render.is_empty() {
                    let r = &mut g.canvas.npc_entities[n4 as usize];
                    r[13] |= 0x20000;
                    r[20] &= 0xFFFF_0000u32 as i32;
                    r[20] |= 0xFFFF;
                } else {
                    crate::world::reposition_npc(g, n4, n5, n6);
                    let _ = dispatch_trigger(g, 14, n4, n5, n6, 0, false, clock);
                }
                script_move_entity(g, n4, n5, n6, clock); // the case-42 fall-through
            }
            44 => {
                // MOVE entity `(n4,n5)` to the packed position (col 0) of the target
                // entity `(n6,n7)`. A linked mover (`0x2`) is re-placed through the
                // world (`a.a(nArray15, x, y)` = [`crate::world::place_entity`]); an
                // unlinked mover just copies the `(short)`-narrowed packed tile.
                let target = crate::world::resolve_instance(n6, n7)
                    .expect("opcode 44 target: category 0..7 resolves");
                let mover = crate::world::resolve_instance(n4, n5)
                    .expect("opcode 44 mover: category 0..7 resolves");
                let tpos = crate::world::entity_row(g, target)[0];
                let px = (tpos & 0xFFFF) as i16 as i32;
                let py = ((tpos & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32;
                if crate::world::entity_row(g, mover)[3] & 2 != 0 {
                    crate::world::place_entity(g, mover, px, py); // a.a(nArray15, x, y)
                } else {
                    crate::world::entity_row_mut(g, mover)[0] =
                        (px & 0xFFFF) | (ishl(py, 16) & (0xFFFF_0000u32 as i32));
                }
            }
            47 => {
                // ENTITY CULL/consume. Guarded to a type-5 consumable "door" (the
                // resolved instance carries the door flag `col3 & 0x1000` AND its
                // col-8 low byte == 5). Records the door + its neighbour bit in the
                // area door-consumed mask (`a.b`/`a.a`), marks the entity's anim dirty
                // (`c.a([IZ)V`, z=false) BEFORE flagging it consumed (`col3 |= 0x8000`),
                // re-stamps its occupancy (`c.b([IZ)V` register, z=true), raises the
                // world redraw flag (`c.n`), writes the two-bit mask, and re-runs the
                // interaction probe at the player tile `w[0]` (`c.c(II)` =
                // `probe_interaction`). Increment 38-B.
                let er = crate::world::resolve_instance(n4, n5)
                    .expect("opcode 47 cull: category 0..7 resolves");
                let (col3, col8) = {
                    let row = crate::world::entity_row(g, er);
                    (row[3], row[8])
                };
                if col3 & 0x1000 != 0 && (col8 & 0xFF) as i8 as i32 == 5 {
                    let by = ((col8 >> 8) & 0xFF) as i8 as i32; // (byte)((col8>>8)&0xFF)
                    let mut n10 = crate::world::door_mask_read(g); // a.b()
                    n10 |= ishl(1, by);
                    n10 |= ishl(1, by.wrapping_add(1));
                    crate::world::mark_entity_anim_dirty(g, er, false); // c.a(row, false)
                    crate::world::entity_row_mut(g, er)[3] |= 0x8000; // col3 |= 0x8000
                    crate::world::register_in_occupancy_grid(g, er, true); // c.b(row, true)
                    g.canvas.world_flag_n = true; // c.n = true
                    crate::world::door_mask_write(g, n10); // a.a(n10)
                    let w0 = g.canvas.player_state[0];
                    let px = (w0 & 0xFFFF) as i16 as i32;
                    let py = ((w0 & (0xFFFF_0000u32 as i32)) >> 16) as i16 as i32;
                    crate::world::probe_interaction(g, px, py); // c.c(px, py)
                }
            }
            73 => {
                // PLAY SOUND `n4` over the ONE sound owner (`HG.m(n4)` =
                // [`request_sound`](crate::shell_sound::request_sound)). Unlike the
                // entity spawn/despawn music tails there is no `HG.k()` stop-all first
                // — a bare enqueue/play, context- and flag-gated inside `request_sound`.
                crate::shell_sound::request_sound(g, n4, clock); // HG.m(n4)
            }
            67 => {
                // HAS-ITEM / has-room query: resolve the item instance (`c.b(n4,n5)` =
                // [`crate::world::resolve_instance`]) and push whether inventory
                // category `n4` can accept it — a free slot, or (category 2) an existing
                // stack — over the ONE inventory owner ([`inventory_has_room`],
                // `c.b:(I[I)Z`, a pure read). No mutation. (The GIVE arm 66 that COMMITS
                // the pickup is ported below — batch 6, finding G-25.)
                let er = crate::world::resolve_instance(n4, n5)
                    .expect("opcode 67 has-item: category 0..7 resolves");
                let col4 = crate::world::entity_row(g, er)[4];
                let has_room = inventory_has_room(g, n4, col4); // c.b(n4, c.b(n4,n5))
                g.canvas.active_scripts[slot][n8 as usize] = if has_room { 1 } else { 0 };
                n8 = n8.wrapping_add(1);
            }
            75 => {
                // QUEST-OBJECTIVE HUD MARKER: set the destination area (`Q` =
                // [`Game::hud_action_id`], the obf-collided scalar the `Q >= 0` action
                // bar and the `HG.a(315 + Q)` area-name render also read), the marker
                // icon (`ax`), and the objective teleport spawn (`Y`, `aw`) — each over
                // its ONE owner. When the destination area CHANGES, reset text-region
                // 10's scroll (`c.f(10, -2, 0)` = [`set_font_slot`]) so the new label
                // re-scrolls from the start.
                if g.canvas.hud_action_id != n4 {
                    set_font_slot(g, 10, -2, 0); // if (Q != n4) c.f(10, -2, 0)
                }
                g.canvas.hud_action_id = n4; // Q = n4
                g.canvas.quest_marker_icon = n5; // ax = n5
                g.canvas.quest_marker_spawn_x = n6; // Y = n6
                g.canvas.quest_marker_spawn_y = n7; // aw = n7
            }
            76 => {
                // INFO-OVERLAY CLOSE (the finale/despawn epilogue's screen dismiss):
                // raise the scripted input lock, clear the info lines, and drop the
                // menu overlay — every member is a ported owner (the batch-3 menu
                // recovery), so the batch-1 "unported menu subsystem" boundary is
                // retired. On the ENDING path this is the opcode right after the
                // 73→81→64 chain — the last loud arm between the finale script and
                // its run-off-end retire.
                g.canvas.scripted_input_lock = true; // p = true
                g.shell.info_lines.clear(); // HG.a.removeAllElements()
                g.shell.hud_overlay_active = false; // HG.l = false
                g.shell.menu_flags = 0; // HG.v = 0
                g.shell.menu_selected_index = -1; // HG.j = -1
            }
            52 => {
                // PARTY/CONTAINER MENU OPEN (batch 6): seed the container tab from the
                // interaction target's first stocked Q slot and raise the menu-21 list
                // — the same open shape as the case-7 shop arm.
                g.shell.container_tab = crate::world::first_occupied_q_slot(g); // HG.G = a.a()
                g.shell.info_lines.clear(); // HG.a.removeAllElements()
                crate::shell_menu::set_menu_state(g, 21);
                g.shell.hud_overlay_active = true; // HG.l = true
            }
            66 => {
                // GIVE ITEM (batch 6): collect into inventory category `n4` when it has
                // room (clear the row's HIDDEN bit 0x10000, then the add_inventory_item
                // intake — retail calls `c.c:(I[I)Z` and POPS the result; the CFR/jadx
                // `c(i2, iArr)` render collides with the direction helper `c.c:(I[I)V`,
                // finding G-25); a full category shows the 227/230 box and drops the
                // entity into the world at the player tile instead.
                let er = crate::world::resolve_instance(n4, n5)
                    .expect("opcode 66 give-item: category 0..7 resolves");
                let col4 = crate::world::entity_row(g, er)[4];
                if inventory_has_room(g, n4, col4) {
                    crate::world::entity_row_mut(g, er)[3] &= 0xFFFEFFFFu32 as i32;
                    let _ = add_inventory_item(g, n4, er, clock); // c.c:(I[I)Z, popped
                } else {
                    let body = crate::shell_localization::localized_text(g, 227);
                    let header = crate::shell_localization::localized_text(g, 230);
                    show_message_box(g, &body, &header, 101, 106);
                    crate::world::entity_row_mut(g, er)[3] &= 0xFFFEFFFFu32 as i32;
                    let p0 = g.canvas.player_state[0];
                    crate::world::place_entity(
                        g,
                        er,
                        (p0 & 0xFFFF) as i16 as i32,
                        ((p0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                    );
                }
            }
            54 => {
                bl2 = script_training_menu(g, slot, n4, n5, n6, clock);
            }
            55 => script_training_commit(g, &mut n2, n4, n5, n6),
            // Any OTHER opcode has no arm in the original dispatch tableswitch
            // (default -> the loop tail): retail consumes the byte and does nothing
            // (crosswalk finding G-5 — a panicking catch-all here had conflated
            // earlier incomplete arms with this real retail no-op).
            _ => {}
        }
        if bl3 {
            n3 = 0;
        }
        if bl2 || bl {
            break;
        }
    }
    if bl {
        // ran off the end: retire the slot and reset the per-conversation statics.
        g.canvas.active_scripts[slot][0] = 0;
        g.canvas.conversation_name_id = -1; // c.n = -1
        g.canvas.script_gate_o = true; // o = true
        g.canvas.scripted_input_lock = false; // p = false
        return;
    }
    // yielded: save the registers back for the next frame.
    g.canvas.active_scripts[slot][3] = n2;
    g.canvas.active_scripts[slot][4] = n3;
    g.canvas.active_scripts[slot][5] = n4;
    g.canvas.active_scripts[slot][6] = n5;
    // n6/n7/n8 are not persisted (Java saves only [3..6]); the stack rebalances
    // within a frame and n8 re-reads from [9] on the next entry.
    let _ = (n6, n7, n8);
}

/// The body of trigger-script opcode 42 (`c.g:([II)V` case 42), shared with opcode 74
/// (whose Java `case 74:` has no `break` and falls through into `case 42:`). With the
/// occupancy grid allocated (`c.S != null` — [`Game`]'s `tile_render`) the move is a
/// pending waypoint ORDER over `npc_entities[n4]` (`q[n4]`): the col-22
/// double-resolution target tile (`(short)(n5*2) | (short)(n6*2)<<16`) plus the col-13
/// `0x10000` move-order bit. Off-map (`S == null`) it is the immediate
/// [`crate::world::reposition_npc`] (`c.b(III)`) plus a type-14 [`dispatch_trigger`]
/// scan (Java `c.a(14,…,false)`). Increment 37-B.
fn script_move_entity(g: &mut Game, n4: i32, n5: i32, n6: i32, clock: &dyn Clock) {
    if !g.canvas.tile_render.is_empty() {
        let r = &mut g.canvas.npc_entities[n4 as usize];
        r[22] = ((n5.wrapping_mul(2) as i16 as i32) & 0xFFFF)
            | (ishl(n6.wrapping_mul(2) as i16 as i32, 16) & (0xFFFF_0000u32 as i32));
        r[13] |= 0x10000;
    } else {
        crate::world::reposition_npc(g, n4, n5, n6); // c.b(n4,n5,n6)
        let _ = dispatch_trigger(g, 14, n4, n5, n6, 0, false, clock); // c.a(14,…,false)
    }
}

/// `c.a:(IIIIIZ)Z` — `dispatch_trigger`. Scan the trigger table (`triggers`, `c.t`) for a
/// trigger of type `n` whose region the entity's move (from tile `(n4, n5)` to
/// `(n2, n3)`) crosses, and ARM a free active-script slot (`active_scripts`, `c.k`) for
/// each match: the enter (`8`), leave (`13`), region (`18`), and exact-cell (default)
/// predicates. When `bl` is set (only the menu/script-driven callers), the armed slot's
/// script is run immediately ([`run_script_action`], the deep interpreter — wired in
/// increment 33, threading the injected `clock`); the movement post-move scan passes
/// `bl = false`, so it only arms and never
/// reaches the interpreter (the armed slot runs on a later frame through
/// [`run_scripts`]). Early-returns false for a dead / no-trigger entity
/// (`w[3] & 0x800000` or `(short)w[12] <= 0`). Returns whether any trigger armed. Shape
/// all `iand/ishr/i2s`.
// Faithful arity: the Java `c.a:(IIIIIZ)Z` takes six operands; the injected `clock`
// (the immediate-run path's time source) makes eight — a strict-transliteration shape,
// not a design choice.
#[allow(clippy::too_many_arguments)]
pub(crate) fn dispatch_trigger(
    g: &mut Game,
    n: i32,
    n2: i32,
    n3: i32,
    n4: i32,
    n5: i32,
    bl: bool,
    clock: &dyn Clock,
) -> bool {
    // if ((w[3] & 0x800000) != 0 || (short)(w[12] & 0xFFFF) <= 0) return false;
    if (g.canvas.player_state[3] & 0x800000) != 0
        || (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 <= 0
    {
        return false;
    }
    let mut bl2 = false;
    for n6 in (0..g.canvas.trigger_table.len()).rev() {
        let (t0, t1, t2, t3, t4, t5, t6) = {
            let r = &g.canvas.trigger_table[n6];
            (r[0], r[1], r[2], r[3], r[4], r[5], r[6])
        };
        let bl3 = if t0 == 13 {
            t0 == n
                && (n2 < t2 || n2 > t3 || n3 < t4 || n3 > t5)
                && n4 >= t2
                && n4 <= t3
                && n5 >= t4
                && n5 <= t5
                && t1 == 1
        } else if t0 == 8 {
            t0 == n
                && n2 >= t2
                && n2 <= t3
                && n3 >= t4
                && n3 <= t5
                && (n4 < t2 || n4 > t3 || n5 < t4 || n5 > t5)
                && t1 == 1
        } else if t0 == 18 {
            t0 == n && n2 >= t2 && n2 <= t3 && n3 >= t4 && n3 <= t5 && t1 == 1
        } else {
            t0 == n && t2 == n2 && t3 == n3 && t4 == n4 && t1 == 1
        };
        if !bl3 {
            continue;
        }
        // Find a free active-script slot (col0 == 0) among the four.
        let mut n7 = -1i32;
        for n8 in (0..4usize).rev() {
            if g.canvas.active_scripts[n8][0] != 0 {
                continue;
            }
            n7 = n8 as i32;
            break;
        }
        if n7 < 0 {
            return bl2; // nArray2 == null: no free slot
        }
        let slot = n7 as usize;
        g.canvas.active_scripts[slot][0] = 1; // nArray2[0] = 1 (armed)
        g.canvas.active_scripts[slot][1] = n6 as i32; // the trigger index
        g.canvas.active_scripts[slot][2] = t6; // the script byte-stream id
        g.canvas.active_scripts[slot][3] = 0;
        g.canvas.active_scripts[slot][4] = 0;
        g.canvas.active_scripts[slot][9] = 16;
        if bl {
            // The immediate-run of a just-armed trigger (only the menu/script-driven
            // callers pass `bl = true`). It runs the interpreter inline; the injected
            // `clock` feeds the conversation grace timer. Wired in increment 33: the
            // map-teleport opcode 45 (`run_script_action`) fires the type-10 leave
            // triggers this way (`c.g(nArray2, n7)`). The movement post-move scan still
            // passes `bl = false` and only arms the slot for the next `run_scripts`.
            run_script_action(g, n7, clock); // c.g(nArray2, n7)
        }
        bl2 = true;
    }
    bl2
}

/// `c.T:[I` — the flavor-1 terrain ids (with `c.f163l`); `c.f162C:[I` — the
/// flavor-2 ids; `c.f164o:[I` — the class-1 encounter terrains; `c.f165I:[I` —
/// the class-2 terrains (a coin flip upgrades); `c.A:[I` — the SAFE terrains
/// whose 5×5 neighbourhood suppresses encounters. Verbatim `c.<clinit>` literals.
pub(crate) const TERRAIN_FLAVOR1_T: [i32; 3] = [2, 3, 4];
pub(crate) const TERRAIN_FLAVOR2_C: [i32; 1] = [5];
pub(crate) const TERRAIN_FLAVOR1_L: [i32; 2] = [6, 7];
pub(crate) const ENCOUNTER_CLASS1_TERRAIN: [i32; 5] = [0, 1, 31, 32, 33];
pub(crate) const ENCOUNTER_CLASS2_TERRAIN: [i32; 2] = [34, 35];
pub(crate) const ENCOUNTER_SAFE_TERRAIN: [i32; 14] =
    [9, 10, 13, 14, 17, 18, 22, 23, 24, 25, 26, 28, 29, 30];

/// `c.e:()Z` (jadx `e()`) — `overworld_random_encounter` (batch 8: the ported
/// body; the old doc's `()V` was a typo — the ledger row is `c.e:()Z`). On the
/// OVERWORLD only (`w[11] == 0`), from the level-origin `(1, 2)` gate, a 1-in-10
/// roll starts a wilderness encounter: the 5×5 neighbourhood suppresses near any
/// SAFE terrain; the standing tile's terrain byte classifies the encounter
/// (class 1 / a coin-flipped class 2) and the flavor (2 / 1); the facing maps to
/// the RETURN direction; `roll_wilderness_party` (`a.m`) builds the party
/// tables; the party message (text 432 + the per-kind 175-180 names + 433/434)
/// opens through `show_message_box` (header 314) wired to the travel-confirm
/// pair 102/101 with `set_dialog_context(class, flavor, return_facing)`. Returns
/// whether an encounter was offered.
pub(crate) fn overworld_random_encounter(g: &mut Game) -> bool {
    // if (w[11] != 0 || a.N lo != 1 || a.N hi != 2 || HG.e(10) != 0) return false;
    let hi = 0xFFFF0000u32 as i32;
    if g.canvas.player_state[11] != 0
        || (g.world.level_origin & 0xFFFF) as i16 as i32 != 1
        || ((g.world.level_origin & hi) >> 16) as i16 as i32 != 2
        || crate::shell_random::random_below(g, 10) != 0
    {
        return false;
    }
    let s2 = (g.canvas.player_state[0] & 0xFFFF) as i16 as i32; // tile x
    let s3 = ((g.canvas.player_state[0] & hi) >> 16) as i16 as i32; // tile y
                                                                    // i2 = the standing tile's terrain byte (the tile word's HIGH short low byte).
    let i2 = (((g.world.tile_map[s3 as usize][s2 as usize] & hi) >> 16) as i16 as i32) & 255;
    // The 5×5 SAFE-terrain suppression scan.
    for i3 in -2i32..=2 {
        for i4 in -2i32..=2 {
            if s2 + i3 >= 0 && s2 + i3 < g.world.dim0 && s3 + i4 >= 0 && s3 + i4 < g.world.dim1 {
                let t = (((g.world.tile_map[(s3 + i4) as usize][(s2 + i3) as usize] & hi) >> 16)
                    as i16 as i32)
                    & 255;
                for a in ENCOUNTER_SAFE_TERRAIN {
                    if t == a {
                        return false;
                    }
                }
            }
        }
    }
    // The class/flavor classify over the standing terrain.
    let mut i7 = 0i32;
    let mut i8 = 0i32;
    let mut i9 = 4i32;
    for o in ENCOUNTER_CLASS1_TERRAIN {
        if i2 == o {
            i7 = 1;
        }
    }
    if crate::shell_random::random_below(g, 2) == 0 {
        for c in ENCOUNTER_CLASS2_TERRAIN {
            if i2 == c {
                i7 = 2;
            }
        }
    }
    for c in TERRAIN_FLAVOR2_C {
        if i2 == c {
            i8 = 2;
        }
    }
    for t in TERRAIN_FLAVOR1_T {
        if i2 == t {
            i8 = 1;
        }
    }
    for l in TERRAIN_FLAVOR1_L {
        if i2 == l {
            i8 = 1;
        }
    }
    // The RETURN facing from the walk direction w[30].
    match g.canvas.player_state[30] {
        0 => i9 = 2,
        1 => i9 = 3,
        2 => i9 = 0,
        3 => i9 = 1,
        _ => {}
    }
    crate::world::roll_wilderness_party(g); // a.m()
                                            // The party message: 432 + the per-kind names (175-180) + 433 separators + 434.
    let mut msg = crate::shell_localization::localized_text(g, 432);
    for i15 in 0..g.world.party_kind_count {
        let name_id = match g.world.party_kinds[i15 as usize] {
            0 => 175,
            1 => 176,
            2 => 177,
            3 => 178,
            4 => 180,
            5 => 179,
            _ => -1,
        };
        let name = if name_id >= 0 {
            crate::shell_localization::localized_text(g, name_id)
        } else {
            String::new() // an unmatched kind leaves "" exactly as the Java switch default
        };
        msg.push(' ');
        msg.push_str(&name);
        msg.push(' ');
        if i15 + 1 < g.world.party_kind_count {
            msg.push_str(&crate::shell_localization::localized_text(g, 433));
        }
    }
    msg.push_str(&crate::shell_localization::localized_text(g, 434));
    set_dialog_context(g, i7, i8, i9); // m110c(i7, i8, i9)
    let header = crate::shell_localization::localized_text(g, 314);
    show_message_box(g, &msg, &header, 102, 101); // a(string, m9a(314), 102, 101)
    true
}

/// `c.W: [I` — the two 7-col PROJECTILE-KIND rows (0 = the crossbow bolt, 1 = the
/// arrow): `[color, color, color, color, headOffset?@4, arcHeight@5, arcCurve@6]`.
/// Cols 0-3/7-10 are the two renderers' line colors; col 4 feeds the arrowhead
/// lead, col 5 the launch arc height (`j[8]`), col 6 the per-tick arc curvature.
/// Verbatim from the recovered `c.<clinit>` literal.
pub(crate) const PROJECTILE_KINDS: [i32; 14] = [
    9133598, 0, 11908783, 4474695, 2048, 4096, 256, 9133598, 0, 4474695, 11908783, 1024, 4096, 128,
];

/// `c.a:([I[IIIII)V` — `launch_projectile`: arm the shooter's own `table_j` row
/// (`j[shooter.col2 lo]` — every potential shooter owns the row at its `a.d`
/// index) toward `target`: the tile/position/origin triple, the shooter|target
/// id pack (`[11]`), the damage in `[12]` HIGH, the flight-tick pair `[13]`
/// (`10·sqrt(dist²)/(range+1) + 1`, clamped to 10 on a >±32767 axis), the
/// kind's arc height (`[8]`, `projectile_kinds` col 5 both halves), the
/// kind|effects pack (`[14]`), the spent-flag clear, and the grid link
/// (`a.a(j[s2])`). A PLAYER shooter then decrements the matching `w[53]` ammo
/// pool half (bolts LOW for class 2, arrows HIGH for class 3) via the equipped
/// weapon's class. R8: `wrapping_*`, [`java_div`] (`range + 1 >= 1` on every
/// live path — a -1 range would throw exactly as retail), the `as i16` narrows.
pub(crate) fn launch_projectile(
    g: &mut Game,
    attacker: &[i32],
    target: &[i32],
    i2: i32,
    i3: i32,
    i4: i32,
    i5: i32,
) {
    let s2 = (attacker[2] & 0xFFFF) as i16 as i32; // the shooter's a.d index = its j slot
    let hi = 0xFFFF0000u32 as i32;
    {
        let j = &mut g.canvas.table_j[s2 as usize];
        j[0] = attacker[0];
        j[4] = attacker[4];
        j[5] = attacker[5];
        j[6] = attacker[4];
        j[7] = attacker[5];
        j[9] = attacker[4];
        j[10] = attacker[5];
        j[11] = (((attacker[2] & 0xFFFF) as i16 as i32) & 0xFFFF)
            | (((target[2] & 0xFFFF) as i16 as i32).wrapping_shl(16) & hi);
        j[12] = (i4 as i16 as i32).wrapping_shl(16) & hi; // 0 | (damage << 16)
    }
    let i6 = attacker[4].wrapping_sub(target[4]);
    let i7 = attacker[5].wrapping_sub(target[5]);
    // if (i6 > 32767 || i6 < -32768 || i7 > 32767 || i7 < -32768) — the retail
    // four-compare short-overflow guard, rendered through contains (clippy).
    let ticks = if !(-32768..=32767).contains(&i6) || !(-32768..=32767).contains(&i7) {
        10
    } else {
        let d = crate::world::msqrt(g, i6.wrapping_mul(i6).wrapping_add(i7.wrapping_mul(i7)));
        gothic_jvm::java_div(10i32.wrapping_mul(d), i2.wrapping_add(1))
            .unwrap()
            .wrapping_add(1)
    };
    let w5 = PROJECTILE_KINDS[(i3.wrapping_mul(7).wrapping_add(5)) as usize];
    {
        let j = &mut g.canvas.table_j[s2 as usize];
        j[13] = ((ticks as i16 as i32) & 0xFFFF) | ((ticks as i16 as i32).wrapping_shl(16) & hi);
        j[8] = ((w5 as i16 as i32) & 0xFFFF) | ((w5 as i16 as i32).wrapping_shl(16) & hi);
        j[14] = ((i3 as i16 as i32) & 0xFFFF) | ((i5 as i16 as i32).wrapping_shl(16) & hi);
        j[3] &= !0x10000; // go live
    }
    crate::world::link_entity(
        g,
        crate::game::EntityRef {
            src: crate::game::EntitySource::TableJ,
            row: s2 as usize,
        },
    ); // a.a(j[s2])
       // The player ammo decrement: l(a()) — the equipped weapon's class picks the pool.
    if (attacker[3] & 16) != 0 {
        let weapon = crate::npc::equipped_weapon(g);
        let il = crate::npc::weapon_class(g, weapon.as_deref());
        if il == 2 {
            let i8 = ((g.canvas.player_state[53] & 0xFFFF) as i16 as i32).wrapping_sub(1);
            g.canvas.player_state[53] &= hi;
            g.canvas.player_state[53] |= (i8 as i16 as i32) & 0xFFFF;
        } else if il == 3 {
            let i9 = (((g.canvas.player_state[53] & hi) >> 16) as i16 as i32).wrapping_sub(1);
            g.canvas.player_state[53] &= 0xFFFF;
            g.canvas.player_state[53] |= (i9 as i16 as i32).wrapping_shl(16) & hi;
        }
    }
}

/// `c.h:([II)V` — `projectile_impact` (private `h`): resolve a projectile row
/// that finished its flight (`i2` = the hit entity's running index, `-1` for a
/// wall/expiry miss). The miss plays sound 21; a player shooter plays 20 (a
/// carrying hit) or 21, and a projectile hitting the PLAYER plays 22. A hit
/// creature aggro-backs (col20 lo = the shooter id, the shooter's combat tile
/// as its waypoint, col26 = 10, and — for a def-0x80 pack creature — the
/// `aggro_pack(true)` alarm). The impact then snaps the projectile to the hit
/// entity's bbox center (preserving the in-flight offset), applies the `[12]`-HIGH
/// damage through [`crate::npc::apply_hp_damage`] (shooter credited), refreshes
/// the player shooter's target plate (`c.d(ae)`), computes the arrow-stick
/// residue on `[8]` (kept when the hit landed or the damage was zero), flags the
/// row spent, and unlinks it (`a.b`). R8 verbatim narrows; the `G` snap scratch
/// is a call-scoped local (D6).
fn projectile_impact(g: &mut Game, ji: usize, i2: i32, clock: &dyn Clock) {
    let hi = 0xFFFF0000u32 as i32;
    let row = g.canvas.table_j[ji].clone();
    let shooter_idx = (row[11] & 0xFFFF) as i16 as i32; // (short)(iArr[11] & 0xFFFF)
    let shooter_ref = g.world.entities[shooter_idx as usize];
    let shooter = crate::world::entity_row(g, shooter_ref).clone(); // iArr2 = a.d[..]
    let dmg = ((row[12] & hi) >> 16) as i16 as i32;
    let mut hit_flags = false;
    if i2 == -1 {
        crate::shell_sound::request_sound(g, 21, clock); // HG.m(21)
    } else {
        let hit_ref = g.world.entities[i2 as usize];
        let hit = crate::world::entity_row(g, hit_ref).clone();
        if (shooter[3] & 16) != 0 {
            if dmg > 0 {
                crate::shell_sound::request_sound(g, 20, clock);
            } else {
                crate::shell_sound::request_sound(g, 21, clock);
            }
        } else if (hit[3] & 16) != 0 && dmg > 0 {
            crate::shell_sound::request_sound(g, 22, clock);
        }
        // The hit-creature aggro-back (free or stale link only).
        if (hit[3] & 32) != 0
            && ((hit[20] & 0xFFFF) as i16 as i32 == -1 || ((hit[26] & 0xFFFF) as i16 as i32) < 3)
        {
            let s2 = (shooter[2] & 0xFFFF) as i16 as i32;
            let tile = crate::world::entity_combat_tile(g, &shooter);
            {
                let t = crate::world::entity_row_mut(g, hit_ref);
                t[20] &= hi;
                t[20] |= s2 & 0xFFFF;
                t[22] = tile; // b(iArr2)
                t[26] = 10;
            }
            if (g.canvas.npc_defs[crate::world::entity_row(g, hit_ref)[11] as usize][13] & 128) != 0
            {
                let q_idx = ((crate::world::entity_row(g, hit_ref)[2] & hi) >> 16) as i16 as i32;
                crate::npc::aggro_pack(g, q_idx, true); // m83a(.., true)
            }
        }
        hit_flags = (crate::world::entity_row(g, hit_ref)[3] & (16 | 32)) != 0;
    }
    // The impact snap + the damage apply (only a player/creature hit).
    let mut za = false;
    if i2 != -1 && hit_flags {
        let hit_ref = g.world.entities[i2 as usize];
        let hit = crate::world::entity_row(g, hit_ref).clone();
        let gsnap = crate::world::bbox_center(g, &hit); // a.b(iArr6, G) — D6 local
        let dx = row[4].wrapping_sub(row[6]);
        let dy = row[5].wrapping_sub(row[7]);
        {
            let j = &mut g.canvas.table_j[ji];
            j[6] = gsnap[0];
            j[7] = gsnap[1];
            j[4] = j[6].wrapping_add(dx);
            j[5] = j[7].wrapping_add(dy);
        }
        za = crate::npc::apply_hp_damage(g, dmg, hit_ref, &shooter); // a(dmg, hit, shooter)
    }
    if (shooter[3] & 16) != 0 {
        let ae = g.canvas.combat_target;
        crate::world::set_target_plate(g, ae); // m63d(ae)
    }
    // The arrow-stick residue: i5 = [8] lo - [8] hi; kept on a landed hit or zero damage.
    let j8 = g.canvas.table_j[ji][8];
    let i5 = ((j8 & 0xFFFF) as i16 as i32).wrapping_sub(((j8 & hi) >> 16) as i16 as i32);
    if za || dmg == 0 {
        g.canvas.table_j[ji][8] = (i5 as i16 as i32) & 0xFFFF; // | 0 — the HIGH half clears
    }
    g.canvas.table_j[ji][3] |= 0x10000; // spent
    crate::world::unlink_entity(
        g,
        crate::game::EntityRef {
            src: crate::game::EntitySource::TableJ,
            row: ji,
        },
    ); // a.m34b(iArr)
}

/// `c.x:()V` — `update_projectiles`. Advance every live homing row of `table_j`
/// (`c.j`, the spent `col3 & 0x10000` rows skip): tick the flight counter
/// (`[13]` low) — zero resolves the impact at the tracked target
/// ([`projectile_impact`]); otherwise HOME on the target's live position (the
/// interpolation `origin→target` by `remaining/total`), raycast the step
/// ([`crate::world::los_clear`], mask 4144) and either advance (the arrowhead
/// lead `kinds[·][4]/dist`, the arc-height update `[8]` HIGH via
/// `kinds[·][6]·(remaining - total/2)`, the unlink/relink at the new tile) or
/// impact at the wall (-1) / the blocking entity. A zero remaining distance
/// (`msqrt == 0`) just flags the row spent + unlinks. R8: `wrapping_*`,
/// [`java_div`] on the interpolation quotients, the `as i16` narrows.
pub(crate) fn update_projectiles(g: &mut Game, clock: &dyn Clock) {
    let hi = 0xFFFF0000u32 as i32;
    for i in 0..g.canvas.table_j.len() {
        if g.canvas.table_j[i][3] & 0x10000 != 0 {
            continue;
        }
        let row = g.canvas.table_j[i].clone();
        let s2 = (row[14] & 0xFFFF) as i16 as i32; // the kind
        let tgt_idx = ((row[11] & hi) >> 16) as i16 as i32;
        let tgt = crate::world::entity_row(g, g.world.entities[tgt_idx as usize]).clone();
        let s3 = ((row[13] & hi) >> 16) as i16 as i32; // the total ticks
        let i3 = ((row[13] & 0xFFFF) as i16 as i32).wrapping_sub(1); // remaining - 1
        if i3 == 0 {
            projectile_impact(g, i, tgt_idx, clock); // h(j[i], target)
            continue;
        }
        {
            let j = &mut g.canvas.table_j[i];
            j[13] &= hi;
            j[13] |= (i3 as i16 as i32) & 0xFFFF;
        }
        let i4 = row[9].wrapping_sub(tgt[4]);
        let i5 = row[10].wrapping_sub(tgt[5]);
        let dist = crate::world::msqrt(g, i4.wrapping_mul(i4).wrapping_add(i5.wrapping_mul(i5)));
        if dist == 0 {
            g.canvas.table_j[i][3] |= 0x10000;
            crate::world::unlink_entity(
                g,
                crate::game::EntityRef {
                    src: crate::game::EntitySource::TableJ,
                    row: i,
                },
            );
            continue;
        }
        let i6 = row[6];
        let i7 = row[7];
        let new6 = gothic_jvm::java_div(i4.wrapping_mul(i3), s3)
            .unwrap()
            .wrapping_add(tgt[4]);
        let new7 = gothic_jvm::java_div(i5.wrapping_mul(i3), s3)
            .unwrap()
            .wrapping_add(tgt[5]);
        {
            let j = &mut g.canvas.table_j[i];
            j[6] = new6;
            j[7] = new7;
        }
        let mut scratch = [0i32; 2]; // f205g — a call-scoped local (D6)
        let ia = crate::world::los_clear(g, i6, i7, new6, new7, 4144, &mut scratch, true);
        if ia == -2 || ia == (row[11] & 0xFFFF) as i16 as i32 {
            let lead = PROJECTILE_KINDS[(s2.wrapping_mul(7).wrapping_add(4)) as usize];
            let curve = PROJECTILE_KINDS[(s2.wrapping_mul(7).wrapping_add(6)) as usize];
            let s4 = ((g.canvas.table_j[i][8] & hi) >> 16) as i16 as i32;
            {
                let j = &mut g.canvas.table_j[i];
                j[4] =
                    j[6].wrapping_add(gothic_jvm::java_div(i4.wrapping_mul(lead), dist).unwrap());
                j[5] =
                    j[7].wrapping_add(gothic_jvm::java_div(i5.wrapping_mul(lead), dist).unwrap());
                // [8] = s4lo | ((short)(s4 + curve*(i3 - (s3 >> 1)))) << 16
                let arc = (s4.wrapping_add(curve.wrapping_mul(i3.wrapping_sub(s3 >> 1))) as i16
                    as i32)
                    .wrapping_shl(16)
                    & hi;
                j[8] = ((s4 as i16 as i32) & 0xFFFF) | arc;
            }
            crate::world::unlink_entity(
                g,
                crate::game::EntityRef {
                    src: crate::game::EntitySource::TableJ,
                    row: i,
                },
            ); // a.m34b
            {
                let j = &mut g.canvas.table_j[i];
                j[0] = (((j[4] >> 12) as i16 as i32) & 0xFFFF)
                    | (((j[5] >> 12) as i16 as i32).wrapping_shl(16) & hi);
            }
            crate::world::link_entity(
                g,
                crate::game::EntityRef {
                    src: crate::game::EntitySource::TableJ,
                    row: i,
                },
            ); // a.a
        } else if ia == -1 {
            projectile_impact(g, i, -1, clock); // the wall
        } else {
            projectile_impact(g, i, ia, clock); // the blocking entity
        }
    }
}

/// `c.i:()V` — `update_particles`. Tick every active particle row of `table_o`
/// (`c.o`), skipping the spent (`col3 & 0x10000`) rows: decrement the dwell timer
/// (`col10`) and, when it expires (`<= 0`), flag the row spent (`|= 0x10000`) and
/// unplace it ([`crate::world::place_entity`] `(row, -1, -1)` — unlink if linked, pack
/// `(-1,-1)` into `col0`, no relink out of bounds). A fresh world builds `table_o` with
/// an expired (-1) timer per row, so the first frame flags and unplaces them all. The
/// per-kind effect switch (`col11`, the active `c.f`/`c.a` bodies) is a recorded
/// boundary reached only while a timer is still positive. Shape `[isub]`.
fn update_particles(g: &mut Game) {
    for i in 0..g.canvas.table_o.len() {
        if g.canvas.table_o[i][3] & 0x10000 != 0 {
            continue;
        }
        g.canvas.table_o[i][10] = g.canvas.table_o[i][10].wrapping_sub(1);
        if g.canvas.table_o[i][10] <= 0 {
            g.canvas.table_o[i][3] |= 0x10000;
            crate::world::place_entity(
                g,
                EntityRef {
                    src: EntitySource::TableO,
                    row: i,
                },
                -1,
                -1,
            ); // a.a(o[i], -1, -1)
            continue;
        }
        update_temp_effect_row(g, i);
    }
}

/// The live per-kind effect step (batch 7): the `col11` switch over the six
/// stepped kinds — 8 glow-follow, 9 heal particles, 10 falling (bursting on
/// landing), 11 rising wobble, 13 level-up particles, 14 ring-follow. The
/// un-stepped kinds (4/6, the fixed bursts) have no arm — the Java switch
/// falls through for them.
fn update_temp_effect_row(g: &mut Game, i: usize) {
    match g.canvas.table_o[i][11] {
        8 => step_glow_effect(g, i),     // m127f
        9 => step_heal_effect(g, i),     // m128i
        10 => step_falling_effect(g, i), // m130c
        11 => step_rising_effect(g, i),  // m131b
        13 => step_levelup_effect(g, i), // m132h
        14 => step_ring_effect(g, i),    // m125a
        _ => {}
    }
}

/// The shared entity-follow move: re-anchor the effect row on its `col12`
/// entity (`a.c(a.d[ref], s); s[1] = a.c(a.d[ref]) + 1; row[4] = s[0];
/// row[5] = s[1] + 1` — the point x and the depth key + 2). The Java threads a
/// per-stepper 2-int scratch (`c.i/V/a/u:[I`, D6 — call-scoped here).
fn effect_follow(g: &mut Game, i: usize) {
    let r = g.canvas.table_o[i][12];
    if r != -1 {
        let target = crate::world::entity_row(g, g.world.entities[r as usize]).clone();
        let p = crate::world::entity_point(&target);
        let s1 = crate::world::entity_depth_key(g, &target).wrapping_add(1);
        g.canvas.table_o[i][4] = p[0];
        g.canvas.table_o[i][5] = s1.wrapping_add(1);
    }
}

/// `c.f:([I)V` (jadx `m127f`) — `step_glow_effect` (kind 8): the entity follow.
fn step_glow_effect(g: &mut Game, i: usize) {
    effect_follow(g, i); // the ref guard is inside (iArr[12] != -1)
}

/// `c.i:([I)V` (jadx `m128i`) — `step_heal_effect` (kind 9): every particle's
/// height rises 256, wrapping past 8192 to a fresh `random_below(256)`; then
/// the entity follow.
fn step_heal_effect(g: &mut Game, i: usize) {
    let s2 = ((g.canvas.table_o[i][2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    for i2 in (0..60).step_by(6) {
        let v = g.canvas.effect_particles[s2 as usize][i2 + 2].wrapping_add(256);
        g.canvas.effect_particles[s2 as usize][i2 + 2] = v;
        if g.canvas.effect_particles[s2 as usize][i2 + 2] > 8192 {
            let r = crate::shell_random::random_below(g, 256);
            g.canvas.effect_particles[s2 as usize][i2 + 2] = r as i16;
        }
    }
    effect_follow(g, i);
}

/// `c.c:([I)V` (jadx `m130c`) — `step_falling_effect` (kind 10): while the
/// height (`col6`) is non-negative, fall 2048; crossing zero spawns the
/// directed kind-6 burst at the pre-fall point with the fall delta.
fn step_falling_effect(g: &mut Game, i: usize) {
    if g.canvas.table_o[i][6] < 0 {
        return;
    }
    let i2 = g.canvas.table_o[i][4].wrapping_add(g.canvas.table_o[i][6] >> 1);
    let i3 = g.canvas.table_o[i][5];
    let i4 = g.canvas.table_o[i][6];
    g.canvas.table_o[i][6] = g.canvas.table_o[i][6].wrapping_sub(2048);
    if g.canvas.table_o[i][6] < 0 {
        let dx = g.canvas.table_o[i][4].wrapping_sub(i2);
        let dy = g.canvas.table_o[i][5].wrapping_sub(i3);
        let dz = g.canvas.table_o[i][6].wrapping_sub(i4);
        spawn_burst_effect(g, i2, i3, i4, dx, dy, dz); // a(...)
    }
}

/// `c.b:([I)V` (jadx `m131b`) — `step_rising_effect` (kind 11): rise 512 with
/// the col-7/8 horizontal wobble (the acceleration flips sign around zero).
fn step_rising_effect(g: &mut Game, i: usize) {
    g.canvas.table_o[i][6] = g.canvas.table_o[i][6].wrapping_add(512);
    let d7 = g.canvas.table_o[i][7].wrapping_add(g.canvas.table_o[i][8]);
    g.canvas.table_o[i][7] = d7;
    if g.canvas.table_o[i][7] < 0 {
        g.canvas.table_o[i][8] = g.canvas.table_o[i][8].wrapping_add(128);
    } else {
        g.canvas.table_o[i][8] = g.canvas.table_o[i][8].wrapping_sub(128);
    }
}

/// `c.h:([I)V` (jadx `m132h`) — `step_levelup_effect` (kind 13): the heal
/// stepper's twin with the 1024 rise and the 12288 wrap.
fn step_levelup_effect(g: &mut Game, i: usize) {
    let s2 = ((g.canvas.table_o[i][2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    for i2 in (0..60).step_by(6) {
        let v = g.canvas.effect_particles[s2 as usize][i2 + 2].wrapping_add(1024);
        g.canvas.effect_particles[s2 as usize][i2 + 2] = v;
        if g.canvas.effect_particles[s2 as usize][i2 + 2] > 12288 {
            let r = crate::shell_random::random_below(g, 256);
            g.canvas.effect_particles[s2 as usize][i2 + 2] = r as i16;
        }
    }
    effect_follow(g, i);
}

/// `c.a:([I)V` (jadx `m125a`) — `step_ring_effect` (kind 14): the entity
/// follow, then the height (`col6`): 8192, or a MODEL target's Mascot frame
/// anchor (`-(m96a(row, true)[1] << 12) / a.i` — live since batch 8; a null
/// anchor NPEs in retail, the `.expect` is the faithful panic).
fn step_ring_effect(g: &mut Game, i: usize) {
    let r = g.canvas.table_o[i][12];
    if r != -1 {
        let target = crate::world::entity_row(g, g.world.entities[r as usize]).clone();
        let p = crate::world::entity_point(&target);
        let s1 = crate::world::entity_depth_key(g, &target).wrapping_add(1);
        g.canvas.table_o[i][4] = p[0];
        g.canvas.table_o[i][5] = s1.wrapping_add(1);
        let h = if (target[3] & 4) != 0 {
            let a = crate::model::mascot_frame_anchor(g, &target, true)
                .expect("m96a on a flag-4 model row (retail NPEs on null)");
            gothic_jvm::java_div(-((a[1] as i32).wrapping_shl(12)), g.world.tile_w).unwrap()
        } else {
            8192
        };
        g.canvas.table_o[i][6] = h;
    }
}

/// The shared effect-row seed: clear the spent bit, stamp the position/values,
/// place into the world grid, and advance the round-robin cursor.
#[allow(clippy::too_many_arguments)]
fn seed_effect_row(
    g: &mut Game,
    x: i32,
    y: i32,
    c6: i32,
    c8: i32,
    dwell: i32,
    kind: i32,
    c12: i32,
) -> usize {
    let w = g.canvas.effect_cursor as usize;
    g.canvas.table_o[w][3] &= !0x10000;
    g.canvas.table_o[w][4] = x;
    g.canvas.table_o[w][5] = y;
    g.canvas.table_o[w][6] = c6;
    g.canvas.table_o[w][7] = 0;
    g.canvas.table_o[w][8] = c8;
    g.canvas.table_o[w][9] = 0;
    g.canvas.table_o[w][10] = dwell;
    g.canvas.table_o[w][11] = kind;
    g.canvas.table_o[w][12] = c12;
    crate::world::place_entity(
        g,
        crate::game::EntityRef {
            src: crate::game::EntitySource::TableO,
            row: w,
        },
        x >> 12,
        y >> 12,
    );
    g.canvas.effect_cursor = (g.canvas.effect_cursor + 1) % 8;
    w
}

/// `c.b:(IIIIII)V` — `spawn_flash_effect` (kind 4, batch 7; a behavioral name
/// from its painter — the aging sprite-182 flash): a 15-frame burst; `col12`
/// takes a `random_nonnegative` phase; the `(i5,i6,i7)` direction triple is
/// dead-stored into the never-read `c.r:[I` scratch (a one-sided write).
pub(crate) fn spawn_flash_effect(
    g: &mut Game,
    x: i32,
    y: i32,
    z: i32,
    _d0: i32,
    _d1: i32,
    _d2: i32,
) {
    let phase = crate::shell_random::random_nonnegative(g);
    seed_effect_row(g, x, y, z, 0, 15, 4, phase);
}

/// `c.a:(IIIIII)V` — `spawn_burst_effect` (kind 6; the aging sprite-174
/// burst): a 24-frame burst; the direction triple dead-stores into `c.U:[I`.
pub(crate) fn spawn_burst_effect(
    g: &mut Game,
    x: i32,
    y: i32,
    z: i32,
    _d0: i32,
    _d1: i32,
    _d2: i32,
) {
    seed_effect_row(g, x, y, z, 0, 24, 6, 0);
}

/// `c.a:(IIII)V` (jadx `m126a`) — `spawn_glow_effect` (kind 8; the aging
/// sprite-183 glow following entity `r`).
pub(crate) fn spawn_glow_effect(g: &mut Game, x: i32, y: i32, z: i32, r: i32) {
    seed_effect_row(g, x, y, z, 0, 16, 8, r);
}

/// `c.h:(III)V` — `spawn_heal_effect` (kind 9): the ten-particle teal column
/// (x/y in ±2048, height `random_below(8192)`) following entity `r`.
pub(crate) fn spawn_heal_effect(g: &mut Game, x: i32, y: i32, r: i32) {
    let w = seed_effect_row(g, x, y, 0, 0, 24, 9, r);
    for i5 in (0..60).step_by(6) {
        g.canvas.effect_particles[w][i5] =
            (crate::shell_random::random_below(g, 4096) - 2048) as i16;
        g.canvas.effect_particles[w][i5 + 1] =
            (crate::shell_random::random_below(g, 4096) - 2048) as i16;
        g.canvas.effect_particles[w][i5 + 2] = crate::shell_random::random_below(g, 8192) as i16;
        g.canvas.effect_particles[w][i5 + 3] = 0;
        g.canvas.effect_particles[w][i5 + 4] = 0;
        g.canvas.effect_particles[w][i5 + 5] = 0;
    }
}

/// `c.e:(II)V` (jadx `m129e`) — `spawn_falling_effect` (kind 10): a 40-frame
/// faller seeded ±4096 around `(x, y)` at height 16384 — but PLACED into the
/// grid at the UNSHIFTED `(x, y)` tile (the retail arg-vs-stored split; the
/// dedicated body keeps it exact).
pub(crate) fn spawn_falling_effect(g: &mut Game, x: i32, y: i32) {
    let w = g.canvas.effect_cursor as usize;
    g.canvas.table_o[w][3] &= !0x10000;
    let sx = x
        .wrapping_add(crate::shell_random::random_below(g, 8192))
        .wrapping_sub(4096);
    let sy = y
        .wrapping_add(crate::shell_random::random_below(g, 8192))
        .wrapping_sub(4096);
    g.canvas.table_o[w][4] = sx;
    g.canvas.table_o[w][5] = sy;
    g.canvas.table_o[w][6] = 16384;
    g.canvas.table_o[w][7] = 0;
    g.canvas.table_o[w][8] = 0;
    g.canvas.table_o[w][9] = 0;
    g.canvas.table_o[w][10] = 40;
    g.canvas.table_o[w][11] = 10;
    g.canvas.table_o[w][12] = 0;
    crate::world::place_entity(
        g,
        crate::game::EntityRef {
            src: crate::game::EntitySource::TableO,
            row: w,
        },
        x >> 12,
        y >> 12,
    );
    g.canvas.effect_cursor = (g.canvas.effect_cursor + 1) % 8;
}

/// `c.d:(III)V` — `spawn_rising_effect` (kind 11; the wobbling sprite-178
/// riser): the height starts at 8192 or a MODEL target's Mascot anchor
/// (`-(m96a(row, true)[1] << 12) / a.i` — live since batch 8).
pub(crate) fn spawn_rising_effect(g: &mut Game, x: i32, y: i32, r: i32) {
    let h = if r != -1 {
        let target = crate::world::entity_row(g, g.world.entities[r as usize]).clone();
        if (target[3] & 4) != 0 {
            let a = crate::model::mascot_frame_anchor(g, &target, true)
                .expect("m96a on a flag-4 model row (retail NPEs on null)");
            gothic_jvm::java_div(-((a[1] as i32).wrapping_shl(12)), g.world.tile_w).unwrap()
        } else {
            8192
        }
    } else {
        8192
    };
    seed_effect_row(g, x, y, h, 512, 20, 11, r);
}

/// `c.g:(III)V` — `spawn_levelup_effect` (kind 13): the heal spawner's twin
/// with the 12288 height range.
pub(crate) fn spawn_levelup_effect(g: &mut Game, x: i32, y: i32, r: i32) {
    let w = seed_effect_row(g, x, y, 0, 0, 20, 13, r);
    for i5 in (0..60).step_by(6) {
        g.canvas.effect_particles[w][i5] =
            (crate::shell_random::random_below(g, 4096) - 2048) as i16;
        g.canvas.effect_particles[w][i5 + 1] =
            (crate::shell_random::random_below(g, 4096) - 2048) as i16;
        g.canvas.effect_particles[w][i5 + 2] = crate::shell_random::random_below(g, 12288) as i16;
        g.canvas.effect_particles[w][i5 + 3] = 0;
        g.canvas.effect_particles[w][i5 + 4] = 0;
        g.canvas.effect_particles[w][i5 + 5] = 0;
    }
}

/// `c.a:(III)V` (jadx `m124a`) — `spawn_ring_effect` (kind 14): a 20-frame
/// ring following entity `r`; the height resolves immediately via the ring
/// stepper.
pub(crate) fn spawn_ring_effect(g: &mut Game, x: i32, y: i32, r: i32) {
    let w = seed_effect_row(g, x, y, 0, 0, 20, 14, r);
    step_ring_effect(g, w); // m125a(o[w])
}

/// `c.p:()V` — `update_spells`. Advance every active spell row of
/// `table_v` (`c.f244v`), skipping the inactive rows (`col6 == -1`). A fresh world
/// builds `table_v` with every row inactive, so nothing advances until a cast arms
/// a row; live rows run the complete per-slot spell machine in
/// [`update_status_effect_row`]. Shape `[]` (the driver). (`table_v` is the
/// `c.f244v` build table `build_table_v` seeds `col6 == -1`; distinct from the
/// `c.v` active-spell table, same obfuscated letter.)
fn update_spells(g: &mut Game, clock: &dyn Clock) {
    for i in 0..g.canvas.table_v.len() {
        if g.canvas.table_v[i][6] == -1 {
            continue;
        }
        update_status_effect_row(g, i, clock);
    }
}

/// `c.a:()I` (jadx `m118a`) — `find_free_spell_slot`: the first inactive
/// (`col6 == -1`) table_v slot, else -1.
fn find_free_spell_slot(g: &Game) -> i32 {
    for i2 in 0..g.canvas.table_v.len() as i32 {
        if g.canvas.table_v[i2 as usize][6] == -1 {
            return i2;
        }
    }
    -1
}

/// `c.j:(I)V` (jadx `m115j`) — `cast_spell` (batch 7): a mid-cast fire CANCELS
/// (the sim unfreezes, the key edges reset); else a free slot arms the cast —
/// the mana gate, the target resolve (self / the locked creature / the
/// facing-offset point by the spell class and radius), the col-6 pack
/// [def | 1 | 0 | 2], the silent-cast sound, the frame meter (655360 =
/// 10 frames high), the caster position, and the sim freeze.
pub(crate) fn cast_spell(g: &mut Game, i2: i32, clock: &dyn Clock) {
    if g.canvas.sim_frozen {
        g.canvas.sim_frozen = false; // s = false
        reset_key_release_state(g); // A()
        crate::input::clear_action_state(g); // C()
        return;
    }
    let slot = find_free_spell_slot(g);
    if slot < 0 {
        return;
    }
    let i3 = g.canvas.inventory[4][i2 as usize][4];
    let row = g.canvas.def_u[i3 as usize].clone();
    let max_mana = ((g.canvas.player_state[13] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    if gothic_jvm::java_div(row[4].wrapping_mul(max_mana), 100).unwrap()
        > (g.canvas.player_state[13] & 0xFFFF) as i16 as i32
    {
        return;
    }
    let si = slot as usize;
    if ((row[6] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 <= 0 {
        if (row[6] & 0xFFFF) as i16 as i32 != 0 {
            if g.canvas.combat_target < 0 {
                g.canvas.spell_targets[si] = None;
                let i4 = gothic_jvm::java_div(row[7].wrapping_mul(4096), 10).unwrap();
                match g.canvas.player_state[30] {
                    0 => {
                        g.canvas.table_v[si][9] = g.canvas.player_state[4];
                        g.canvas.table_v[si][10] = g.canvas.player_state[5].wrapping_sub(i4);
                    }
                    1 => {
                        g.canvas.table_v[si][9] = g.canvas.player_state[4].wrapping_add(i4);
                        g.canvas.table_v[si][10] = g.canvas.player_state[5];
                    }
                    2 => {
                        g.canvas.table_v[si][9] = g.canvas.player_state[4];
                        g.canvas.table_v[si][10] = g.canvas.player_state[5].wrapping_add(i4);
                    }
                    3 => {
                        g.canvas.table_v[si][9] = g.canvas.player_state[4].wrapping_sub(i4);
                        g.canvas.table_v[si][10] = g.canvas.player_state[5];
                    }
                    _ => {}
                }
            } else {
                g.canvas.spell_targets[si] = Some(crate::game::EntityRef {
                    src: crate::game::EntitySource::Npc,
                    row: g.canvas.combat_target as usize,
                });
            }
        } else {
            g.canvas.spell_targets[si] = Some(crate::world::PLAYER); // f245m[i] = w
        }
    } else {
        g.canvas.spell_targets[si] = None;
    }
    g.canvas.table_v[si][6] &= -256;
    g.canvas.table_v[si][6] |= (i3 as i8 as i32) & 0xFF;
    g.canvas.table_v[si][6] &= -65281;
    g.canvas.table_v[si][6] |= 256; // charge byte1 = 1
    g.canvas.table_v[si][6] &= -16711681; // phase byte2 = 0
    g.canvas.table_v[si][6] |= 0;
    g.canvas.table_v[si][6] &= 16777215;
    g.canvas.table_v[si][6] |= 33554432; // timer byte3 = 2
    if row[5] == -1 && !g.canvas.sim_frozen {
        crate::shell_sound::request_sound(g, row[9], clock); // HG.m(iArr[9])
    }
    g.canvas.table_v[si][7] = 0;
    g.canvas.table_v[si][8] = 655360; // frames: cap 10 high, 0 low
    g.canvas.table_v[si][4] = g.canvas.player_state[4];
    g.canvas.table_v[si][5] = g.canvas.player_state[5];
    g.canvas.sim_frozen = true; // s = true
    reset_key_release_state(g); // A()
    crate::input::clear_action_state(g); // C()
}

/// The per-slot spell machine (batch 7 — the c.p body boundary retired): the
/// col-6 pack is [byte0 def | byte1 charge | byte2 phase | byte3 timer].
/// Phase 0 CASTS (the range gate, the timer countdown with the 12+facing pose,
/// the mana debit and the commit — an AoE seeds the burst point, a flyer takes
/// the 8+facing release into phase 2, an instant applies), phase 3 CHANNELS
/// (the repeated apply on the 10-step meter), phase 2 FLIES the bolt, phase 4
/// EXPIRES through the frame advance.
#[allow(clippy::if_same_then_else)] // the two masked-write arms mirror the Java pair
fn update_status_effect_row(g: &mut Game, i: usize, clock: &dyn Clock) {
    let def = (g.canvas.table_v[i][6] & 0xFF) as i8 as i32;
    let row = g.canvas.def_u[def as usize].clone(); // u[(byte)(v[6] & 255)]
    let max_mana = ((g.canvas.player_state[13] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    let mut mana = gothic_jvm::java_div(row[4].wrapping_mul(max_mana), 100).unwrap();
    if mana < 1 {
        mana = 1;
    }
    let phase = ((g.canvas.table_v[i][6] >> 16) & 0xFF) as i8 as i32;
    if phase == 0 {
        // CASTING. The ranged-class gate: a non-self spell out of the caster's
        // reach REFUNDS the charged mana and aborts.
        let in_range = (row[6] & 0xFFFF) as i16 as i32 == 0 || g.canvas.combat_target < 0 || {
            let reach = gothic_jvm::java_div(row[7].wrapping_mul(4096), 10).unwrap();
            let w = g.canvas.player_state.clone();
            let t = g.canvas.npc_entities[g.canvas.combat_target as usize].clone();
            crate::world::reachable_within(g, &w, &t, reach)
        };
        if in_range {
            let b2 = ((g.canvas.table_v[i][6] >> 8) & 0xFF) as i8 as i32;
            let i5 = row[5];
            let b3 = ((g.canvas.table_v[i][6] >> 24) & 0xFF) as i8 as i32;
            if b3 >= 0 && g.canvas.sim_frozen {
                // The cast timer: face the target and hold the 12+facing pose.
                if g.canvas.combat_target != -1 {
                    let ae = g.canvas.combat_target as usize;
                    let dx = g.canvas.npc_entities[ae][4] - g.canvas.player_state[4];
                    let dy = g.canvas.npc_entities[ae][5] - g.canvas.player_state[5];
                    g.canvas.player_state[30] = crate::npc::direction_from_delta(dx, dy);
                    let f = g.canvas.player_state[30];
                    crate::model::set_anim(&mut g.canvas.player_state, 12 + f);
                }
                let nb = b3 - 1;
                g.canvas.table_v[i][6] &= 0xFFFFFF;
                g.canvas.table_v[i][6] |= ((nb as i8 as i32) << 24) & (0xFF000000u32 as i32);
            } else if ((g.canvas.player_state[13] & 0xFFFF) as i16 as i32) - mana < 0
                || !g.canvas.sim_frozen
            {
                // The COMMIT (or the out-of-mana abort). An AoE seeds the burst point.
                if ((row[6] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 > 0 {
                    if (row[6] & 0xFFFF) as i16 as i32 == 0 {
                        let w0 = g.canvas.player_state[0];
                        g.canvas.table_v[i][0] = ((w0 & 0xFFFF) as i16 as i32 & 0xFFFF)
                            | ((((w0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32) << 16)
                                & (0xFFFF0000u32 as i32);
                        g.canvas.table_v[i][4] = g.canvas.player_state[4];
                        g.canvas.table_v[i][5] = g.canvas.player_state[5];
                        g.canvas.table_v[i][9] = g.canvas.player_state[4];
                        g.canvas.table_v[i][10] = g.canvas.player_state[5];
                    } else if g.canvas.combat_target < 0 || g.canvas.spell_targets[i].is_some() {
                        g.canvas.table_v[i][4] = g.canvas.player_state[4];
                        g.canvas.table_v[i][5] = g.canvas.player_state[5];
                        g.canvas.table_v[i][9] = g.canvas.player_state[4];
                        g.canvas.table_v[i][10] = g.canvas.player_state[5];
                    } else {
                        let ae = g.canvas.combat_target as usize;
                        let q0 = g.canvas.npc_entities[ae][0];
                        g.canvas.table_v[i][0] = ((q0 & 0xFFFF) as i16 as i32 & 0xFFFF)
                            | ((((q0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32) << 16)
                                & (0xFFFF0000u32 as i32);
                        g.canvas.table_v[i][4] = g.canvas.npc_entities[ae][4];
                        g.canvas.table_v[i][5] = g.canvas.npc_entities[ae][5];
                        g.canvas.table_v[i][9] = g.canvas.npc_entities[ae][4];
                        g.canvas.table_v[i][10] = g.canvas.npc_entities[ae][5];
                    }
                }
                if i5 != -1 {
                    let god = g.canvas.god_mode;
                    crate::world::apply_stat_delta(
                        1,
                        mana.wrapping_neg(),
                        true,
                        false,
                        &mut g.canvas.player_state,
                        god,
                    );
                    let f = g.canvas.player_state[30];
                    crate::model::set_anim(&mut g.canvas.player_state, 8 + f);
                    g.canvas.table_v[i][6] &= 0xFF00FFFFu32 as i32;
                    g.canvas.table_v[i][6] |= 131072; // phase 2 (FLYING)
                    crate::shell_sound::request_sound(g, row[9], clock); // HG.m(iArr[9])
                    let w0 = g.canvas.player_state[0];
                    crate::world::place_entity(
                        g,
                        crate::game::EntityRef {
                            src: crate::game::EntitySource::TableV,
                            row: i,
                        },
                        (w0 & 0xFFFF) as i16 as i32,
                        ((w0 & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32,
                    );
                } else {
                    g.canvas.table_v[i][6] = -1;
                    let f = g.canvas.player_state[30];
                    crate::model::set_anim(&mut g.canvas.player_state, f);
                }
                g.canvas.sim_frozen = false;
                g.canvas.attack_cooldown = 10;
            } else if i5 != -1 {
                let god = g.canvas.god_mode;
                crate::world::apply_stat_delta(
                    1,
                    mana.wrapping_neg(),
                    true,
                    false,
                    &mut g.canvas.player_state,
                    god,
                );
                g.canvas.table_v[i][6] &= 0xFFFF00FFu32 as i32;
                g.canvas.table_v[i][6] |= (((b2 + 1) as i8 as i32) << 8) & 0xFF00;
                g.canvas.table_v[i][6] &= 0xFFFFFF;
                g.canvas.table_v[i][6] |= 33554432; // timer byte3 = 2
            } else {
                let target = g.canvas.spell_targets[i];
                if apply_spell_effect(g, i, b2, target) {
                    let god = g.canvas.god_mode;
                    crate::world::apply_stat_delta(
                        1,
                        mana.wrapping_neg(),
                        true,
                        false,
                        &mut g.canvas.player_state,
                        god,
                    );
                    g.canvas.table_v[i][6] &= 0xFFFF00FFu32 as i32;
                    g.canvas.table_v[i][6] |= (1 << 8) & 0xFF00; // b2 = 0; ((byte)(b2 + 1)) << 8
                    g.canvas.table_v[i][6] &= 0xFFFFFF;
                    g.canvas.table_v[i][6] |= 33554432;
                } else {
                    let god = g.canvas.god_mode;
                    crate::world::apply_stat_delta(
                        1,
                        mana.wrapping_neg(),
                        true,
                        false,
                        &mut g.canvas.player_state,
                        god,
                    );
                    g.canvas.attack_cooldown = 10;
                    g.canvas.table_v[i][6] = -1;
                    g.canvas.sim_frozen = false;
                }
            }
        } else {
            // The out-of-range REFUND of the already-charged mana.
            let b2 = ((g.canvas.table_v[i][6] >> 8) & 0xFF) as i8 as i32;
            let god = g.canvas.god_mode;
            crate::world::apply_stat_delta(
                1,
                mana.wrapping_mul(b2 - 1),
                true,
                false,
                &mut g.canvas.player_state,
                god,
            );
            g.canvas.table_v[i][6] = -1;
            g.canvas.sim_frozen = false;
        }
    } else if phase == 3 {
        // CHANNELING: the 10-step meter over the duration i8.
        let b4 = ((g.canvas.table_v[i][6] >> 8) & 0xFF) as i8 as i32;
        let i7 = row[5];
        let i8v = if row[3] > 0 {
            i7.wrapping_mul(b4 >> 1)
        } else {
            i7.wrapping_mul(b4)
        };
        if i8v <= 0 {
            g.canvas.table_v[i][6] &= 0xFF00FFFFu32 as i32;
            g.canvas.table_v[i][6] |= 262144; // phase 4 (EXPIRING)
        } else {
            let b5 = ((g.canvas.table_v[i][6] >> 24) & 0xFF) as i8 as i32;
            if b5 < 0 {
                g.canvas.table_v[i][6] &= 0xFFFFFF;
                g.canvas.table_v[i][6] |= 167772160u32 as i32; // timer 10
                let target = g.canvas.spell_targets[i];
                let _ = apply_spell_effect(g, i, b4, target);
                g.canvas.table_v[i][7] = g.canvas.table_v[i][7].wrapping_add(10);
                if g.canvas.table_v[i][7] >= i8v.wrapping_mul(mana) {
                    if row[8] == 3 {
                        let target = g.canvas.spell_targets[i];
                        let _ = apply_spell_effect(g, i, b4, target);
                    }
                    g.canvas.table_v[i][6] &= 0xFF00FFFFu32 as i32;
                    g.canvas.table_v[i][6] |= 262144;
                }
            } else {
                let nb = b5 - 1;
                g.canvas.table_v[i][6] &= 0xFFFFFF;
                g.canvas.table_v[i][6] |= ((nb as i8 as i32) << 24) & (0xFF000000u32 as i32);
            }
            let _ = advance_spell_frame(g, i, true);
        }
    } else if phase == 2 {
        // FLYING: the bolt steps; a landed/locked bolt turns to phase 3 with the
        // 10-step meter and the first apply.
        if !fly_spell_bolt(g, i) {
            g.canvas.table_v[i][6] &= 0xFF00FFFFu32 as i32;
            g.canvas.table_v[i][6] |= 196608; // phase 3
            g.canvas.table_v[i][6] &= 0xFFFFFF;
            g.canvas.table_v[i][6] |= 167772160u32 as i32; // timer 10
            let b = ((g.canvas.table_v[i][6] >> 8) & 0xFF) as i8 as i32;
            let target = g.canvas.spell_targets[i];
            let _ = apply_spell_effect(g, i, b, target);
        }
    } else if phase == 4 && !advance_spell_frame(g, i, false) {
        g.canvas.table_v[i][6] = -1;
        crate::world::place_entity(
            g,
            crate::game::EntityRef {
                src: crate::game::EntitySource::TableV,
                row: i,
            },
            -1,
            -1,
        );
    }
}

/// `c.a:(IZ)Z` (jadx `m116a`) — `advance_spell_frame`: step the col-8 frame
/// counter (low) toward its cap (high); at the cap, wrap to 0 when looping
/// (`z2`) else report false.
fn advance_spell_frame(g: &mut Game, i: usize, z2: bool) -> bool {
    let mut i3 = ((g.canvas.table_v[i][8] & 0xFFFF) as i16 as i32) + 1;
    if i3 >= ((g.canvas.table_v[i][8] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32 {
        if !z2 {
            return false;
        }
        i3 = 0;
    }
    g.canvas.table_v[i][8] &= 0xFFFF0000u32 as i32;
    g.canvas.table_v[i][8] |= (i3 as i16 as i32) & 0xFFFF;
    true
}

/// `c.a:(II[I)Z` (jadx `m117a`) — `apply_spell_effect`: the spell's per-target
/// application — the visual spawn, then the def_u col-8 kind switch (0 heal /
/// 1 direct damage with the retaliation link / 2 the DoT arm / 3 the sleep-
/// meter arm) over the target-mode gates; a radius spell recurses over the
/// AoE box scan. Returns whether the effect can keep charging.
fn apply_spell_effect(
    g: &mut Game,
    i: usize,
    i3: i32,
    target: Option<crate::game::EntityRef>,
) -> bool {
    let def = (g.canvas.table_v[i][6] & 0xFF) as i8 as i32;
    let row = g.canvas.def_u[def as usize].clone();
    let i4 = row[5];
    let radius = (((row[6] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32).wrapping_mul(4096);
    let s2 = (row[6] & 0xFFFF) as i16 as i32;
    let max_mana = ((g.canvas.player_state[13] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    let mut i7 = gothic_jvm::java_div(row[4].wrapping_mul(max_mana), 100).unwrap();
    if i7 < 1 {
        i7 = 1;
    }
    if let Some(t) = target {
        spawn_spell_visual(g, i, t); // m120a(i2, iArr)
    }
    let hi6 = ((row[6] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    if hi6 > 0 && target.is_none() {
        // The RADIUS burst: the self arm (class 0/2) applies to the player, then
        // the AoE box scan threads every live 0x20 creature through the apply.
        if s2 == 0 || s2 == 2 {
            let _ = apply_spell_effect(g, i, i3, Some(crate::world::PLAYER));
        }
        let bbox = [
            g.canvas.table_v[i][9].wrapping_sub(radius),
            g.canvas.table_v[i][10].wrapping_sub(radius),
            g.canvas.table_v[i][9].wrapping_add(radius),
            g.canvas.table_v[i][10].wrapping_add(radius),
        ];
        let mut ia = crate::world::scan_entities(g, &bbox, 32);
        while ia != -1 {
            let er = g.world.entities[ia as usize];
            let trow = crate::world::entity_row(g, er).clone();
            if (trow[13] & 2) == 0 && (trow[3] & 65536) == 0 {
                let _ = apply_spell_effect(g, i, i3, Some(er));
            }
            ia =
                ((crate::world::entity_row(g, er)[1] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
        }
        return true;
    }
    let t = match target {
        None => return false,
        Some(t) => t,
    };
    let trow = crate::world::entity_row(g, t).clone();
    // j((short)((iArr[2] & -65536) >> 16)) — the target's per-table row index.
    let tq = ((trow[2] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32;
    let thost = |g: &Game| crate::npc::entity_def_type_is_hostile(g, tq as usize);
    let z2 = (trow[3] & 0x10) != 0 && (s2 == 0 || s2 == 2);
    let z3 = (trow[3] & 0x20) != 0
        && (s2 == 2
            || (s2 == 1 && !thost(g))
            || (s2 == 4 && (thost(g) || (trow[13] & 128) != 0))
            || (s2 == 3 && !thost(g) && (trow[13] & 128) == 0));
    match row[8] {
        0 => {
            // HEAL: the self arm caps at full HP; the creature arm also
            // refreshes the target plate.
            if z2 {
                if i4 < 0
                    && (g.canvas.player_state[12] & 0xFFFF) as i16 as i32
                        == ((g.canvas.player_state[12] & (0xFFFF0000u32 as i32)) >> 16) as i16
                            as i32
                {
                    return false;
                }
                let amt = row[3].wrapping_mul(i3).wrapping_mul(i7);
                let god = g.canvas.god_mode;
                crate::world::apply_stat_delta(
                    0,
                    amt,
                    true,
                    false,
                    &mut g.canvas.player_state,
                    god,
                );
                return true;
            }
            if !z3 {
                return true;
            }
            if i4 < 0
                && (trow[12] & 0xFFFF) as i16 as i32
                    == ((trow[12] & (0xFFFF0000u32 as i32)) >> 16) as i16 as i32
            {
                return false;
            }
            let amt = row[3].wrapping_mul(i3).wrapping_mul(i7);
            let god = g.canvas.god_mode;
            {
                let tr = crate::world::entity_row_mut(g, t);
                let mut cl = tr.clone();
                crate::world::apply_stat_delta(0, amt, true, false, &mut cl, god);
                *tr = cl;
            }
            let ae = g.canvas.combat_target;
            crate::world::set_target_plate(g, ae);
            true
        }
        1 => {
            // DIRECT DAMAGE: the armor-4 reduction, the self arm, the creature
            // arm with the retaliation link + the pack gate + the HP apply.
            let i8v = row[3].wrapping_mul(i7);
            let base = if i4 >= 0 {
                i8v.wrapping_mul(i3 >> 1)
            } else {
                i8v.wrapping_mul(i3)
            };
            let mut i9 = base.wrapping_sub(crate::npc::armor_by_type(g, 4, &trow));
            if i9 <= 0 {
                i9 = 1;
            }
            if z2 {
                if i4 < 0 && (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 <= 0 {
                    return false;
                }
                let god = g.canvas.god_mode;
                crate::world::apply_stat_delta(
                    0,
                    i9.wrapping_neg(),
                    true,
                    false,
                    &mut g.canvas.player_state,
                    god,
                );
            }
            if !z3 {
                return true;
            }
            if (trow[20] & 0xFFFF) as i16 as i32 == -1 || ((trow[26] & 0xFFFF) as i16 as i32) < 3 {
                let self_id = (g.canvas.player_state[2] & 0xFFFF) as i16 as i32;
                let w = g.canvas.player_state.clone();
                let combat_tile = crate::world::entity_combat_tile(g, &w);
                let alarm_pack = (g.canvas.npc_defs[trow[11] as usize][13] & 0x80) != 0;
                {
                    let tr = crate::world::entity_row_mut(g, t);
                    tr[20] &= 0xFFFF0000u32 as i32;
                    tr[20] |= self_id & 0xFFFF;
                    tr[22] = combat_tile;
                    tr[26] = 10;
                }
                if alarm_pack {
                    crate::npc::aggro_pack(g, tq, true);
                }
            }
            let w = g.canvas.player_state.clone();
            let _ = crate::npc::apply_hp_damage(g, i9, t, &w);
            let ae = g.canvas.combat_target;
            crate::world::set_target_plate(g, ae);
            true
        }
        2 => {
            // The DoT arm: the first tick marks the fleeing/burning state and
            // charges the col-25 meter; an empty meter expires the spell.
            if z3 && g.canvas.table_v[i][7] == 0 && g.canvas.npc_defs[trow[11] as usize][27] != 4 {
                let armor = crate::npc::armor_by_type(g, 4, &trow);
                let amt = gothic_jvm::java_div(
                    i4.wrapping_mul(i3)
                        .wrapping_mul(i7)
                        .wrapping_mul(100 - armor),
                    100,
                )
                .unwrap();
                let tile = crate::world::entity_combat_tile(g, &trow);
                let tr = crate::world::entity_row_mut(g, t);
                tr[13] |= 128;
                tr[20] = -1;
                tr[22] = tile;
                tr[25] = amt;
            }
            if crate::world::entity_row(g, t)[25] > 0 {
                return true;
            }
            g.canvas.table_v[i][6] &= 0xFF00FFFFu32 as i32;
            g.canvas.table_v[i][6] |= 262144;
            true
        }
        3 => {
            // The SLEEP arm: the meter completion wakes (clear col-13 bit 8, the
            // col-27 pose); the first tick sleeps (bit 8, pose 16, the link).
            if !z3 {
                return true;
            }
            let armor = crate::npc::armor_by_type(g, 4, &trow);
            let cap = gothic_jvm::java_div(
                i4.wrapping_mul(i3)
                    .wrapping_mul(i7)
                    .wrapping_mul(100 - armor),
                100,
            )
            .unwrap();
            if g.canvas.table_v[i][7] >= cap {
                let pose = (crate::world::entity_row(g, t)[27] & 0xFFFF) as i16 as i32;
                let tr = crate::world::entity_row_mut(g, t);
                tr[13] &= !8;
                crate::model::set_anim(tr, pose);
                g.canvas.table_v[i][6] &= 0xFF00FFFFu32 as i32;
                g.canvas.table_v[i][6] |= 262144;
                return true;
            }
            if g.canvas.table_v[i][7] != 0 || g.canvas.npc_defs[trow[11] as usize][27] == 4 {
                return true;
            }
            let self_id = (g.canvas.player_state[2] & 0xFFFF) as i16 as i32;
            {
                let tr = crate::world::entity_row_mut(g, t);
                tr[13] |= 8;
                crate::model::set_anim(tr, 16);
                tr[20] &= 0xFFFF0000u32 as i32;
                tr[20] |= self_id & 0xFFFF;
            }
            if (g.canvas.npc_defs[trow[11] as usize][13] & 0x80) != 0 {
                crate::npc::aggro_pack(g, tq, true);
            }
            true
        }
        _ => true,
    }
}

/// `c.h:(I)Z` (jadx `m119h`) — `fly_spell_bolt`: step the bolt 2048 toward its
/// target point through the 4128-masked LOS walk; within 2048 it lands (false);
/// off-map drops the target; a 0x20 blocker becomes the locked target.
fn fly_spell_bolt(g: &mut Game, i: usize) -> bool {
    let i5 = g.canvas.table_v[i][4];
    let i6 = g.canvas.table_v[i][5];
    let (i3, i4) = match g.canvas.spell_targets[i] {
        Some(t) => {
            let tr = crate::world::entity_row(g, t);
            (tr[4], tr[5])
        }
        None => (g.canvas.table_v[i][9], g.canvas.table_v[i][10]),
    };
    let v = [i3.wrapping_sub(i5), i4.wrapping_sub(i6)];
    if crate::world::vec_magnitude(g, &v) <= 2048 {
        return false;
    }
    let q = crate::world::normalize_step(g, v, 2048);
    let mut n = [0i32; 2];
    let ia = crate::world::los_clear(
        g,
        i5,
        i6,
        i5.wrapping_add(q[0]),
        i6.wrapping_add(q[1]),
        4128,
        &mut n,
        true,
    );
    g.canvas.table_v[i][4] = n[0];
    g.canvas.table_v[i][5] = n[1];
    let mut i7 = n[0] >> 12;
    if n[0] < 0 {
        i7 -= 1;
    }
    let mut i8 = n[1] >> 12;
    if n[1] < 0 {
        i8 -= 1;
    }
    crate::world::place_entity(
        g,
        crate::game::EntityRef {
            src: crate::game::EntitySource::TableV,
            row: i,
        },
        i7,
        i8,
    );
    let mut ia = ia;
    if i7 < 0 || i7 >= g.world.dim0 || i8 < 0 || i8 >= g.world.dim1 {
        ia = -1;
    }
    if ia == -2 {
        spell_travel_visual(g, i); // m121e(v[i])
        return true;
    }
    if ia == -1 {
        g.canvas.spell_targets[i] = None;
        return false;
    }
    let er = g.world.entities[ia as usize];
    if (crate::world::entity_row(g, er)[3] & 0x20) != 0 {
        g.canvas.spell_targets[i] = Some(er);
        return false;
    }
    g.canvas.spell_targets[i] = None;
    false
}

/// `c.a:(I[I[I)V` (jadx `m123a`) — `resolve_spell_point`: the target's point
/// (+ the depth key + 1 as y) or the slot's stored burst point.
fn resolve_spell_point(g: &Game, i: usize, target: Option<crate::game::EntityRef>) -> [i32; 2] {
    match target {
        Some(t) => {
            let tr = crate::world::entity_row(g, t);
            let p = crate::world::entity_point(tr);
            let d = crate::world::entity_depth_key(g, tr).wrapping_add(1);
            [p[0], d]
        }
        None => [g.canvas.table_v[i][9], g.canvas.table_v[i][10]],
    }
}

/// `c.c:(I[I)V` (jadx `m122c`) — `spell_direction`: the 2048-normalized
/// direction from the slot's position toward its target (the D6 `c.b`/`c.d`
/// scratches as locals).
fn spell_direction(g: &Game, i: usize) -> [i32; 2] {
    let d = match g.canvas.spell_targets[i] {
        Some(t) => crate::world::entity_point(crate::world::entity_row(g, t)),
        None => [g.canvas.table_v[i][9], g.canvas.table_v[i][10]],
    };
    let b = [
        d[0].wrapping_sub(g.canvas.table_v[i][4]),
        d[1].wrapping_sub(g.canvas.table_v[i][5]),
    ];
    let r = crate::world::vec_magnitude(g, &b);
    [
        gothic_jvm::java_div(b[0].wrapping_mul(2048), r.wrapping_add(1)).unwrap(),
        gothic_jvm::java_div(b[1].wrapping_mul(2048), r.wrapping_add(1)).unwrap(),
    ]
}

/// `c.a:(I[I)V` (jadx `m120a`) — `spawn_spell_visual`: the def_u col-0 name-id
/// switch (448..460) into the eight effect spawners at the resolved point.
fn spawn_spell_visual(g: &mut Game, i: usize, target: crate::game::EntityRef) {
    let def = (g.canvas.table_v[i][6] & 0xFF) as i8 as i32;
    let name = g.canvas.def_u[def as usize][0];
    let p = resolve_spell_point(g, i, Some(target));
    let s2 = (crate::world::entity_row(g, target)[2] & 0xFFFF) as i16 as i32;
    match name {
        448 => spawn_glow_effect(g, p[0], p[1], 4096, s2),
        450 => spawn_ring_effect(g, p[0], p[1], s2),
        452 => {
            let d = spell_direction(g, i);
            let (x, y) = (g.canvas.table_v[i][4], g.canvas.table_v[i][5]);
            spawn_burst_effect(g, x, y, 4096, d[0], d[1], 0);
        }
        454 => spawn_falling_effect(g, p[0], p[1]),
        456 => spawn_heal_effect(g, p[0], p[1], s2),
        458 => {
            let d = spell_direction(g, i);
            let (x, y) = (g.canvas.table_v[i][4], g.canvas.table_v[i][5]);
            spawn_flash_effect(g, x, y, 4096, d[0], d[1], 0);
        }
        460 => spawn_rising_effect(g, p[0], p[1], s2),
        _ => {}
    }
}

/// `c.e:([I)V` (jadx `m121e`) — `spell_travel_visual`: the flying bolt's
/// per-step direction refresh for the directed visuals (448/452/458 recompute
/// the direction scratches; the visual itself paints from the slot).
fn spell_travel_visual(g: &mut Game, i: usize) {
    let def = (g.canvas.table_v[i][6] & 0xFF) as i8 as i32;
    let name = g.canvas.def_u[def as usize][0];
    match name {
        448 | 452 | 458 => {
            let _ = spell_direction(g, i); // the D6 scratch refresh (x/P) — locals here
        }
        _ => {}
    }
}

/// `c.k:()V` — `update_camera`, the fixed-point camera-follow (retires the inc-24 D40
/// collapse). Each frame it recomputes a **target** viewport origin
/// (`camera_target_x`/`camera_target_y`, `c.F`/`c.f`) and low-pass filters the live
/// camera (`camera_x`/`camera_y`, `c.q`/`c.c`) toward it (`(cam*100 + target*28) >> 7`),
/// then clamps to the map bounds. The target centres the viewport on the player —
/// or, when a combat target (`combat_target`, `ae`) is locked and both the player
/// and the target fit on screen, on the player↔target midpoint — biased one tile in
/// the player's facing (`w[30]`). The clamp keeps `camera_x` in
/// `[0 .. mapW*a.i - aC]` and `camera_y` in `[-topMargin .. (mapH+k)*a.p - l]` (top
/// margin: 3 tiles in a level, the HUD plate height `hud_top_margin` overworld), and
/// recentres a map narrower/shorter than the screen. `render_world`/`blit_tile_buffer`
/// already paint from `camera_x`/`camera_y`, so wiring the real follow makes the
/// viewport track the player. `m57a` is [`crate::world::iabs`]; the `0 *`/`+ 0`/`1 *`
/// factors are kept literally to mirror the bytecode (`just numeric-shape --show
/// c.k:()V`; `ishr`/`ishl`/`java_div` exact, R8). Reads only owned state (R4).
pub(crate) fn update_camera(g: &mut Game) {
    let a_i = g.world.tile_w; // a.i (tile pixel width)
    let a_p = g.world.tile_h; // a.p (tile pixel height)
    let a_r = g.world.dim0; // a.r (map width in tiles)
    let a_f = g.world.dim1; // a.F (map height in tiles)
    let ac = g.canvas.screen_width; // aC
    let l = g.canvas.screen_height; // l
    let ae = g.canvas.combat_target; // ae

    let mut z2 = true;
    if ae != -1 {
        let aei = ae as usize;
        // int i2 = w[4] - q[ae][4];  int i3 = w[5] - q[ae][5];
        let i2 = g.canvas.player_state[4].wrapping_sub(g.canvas.npc_entities[aei][4]);
        let i3 = g.canvas.player_state[5].wrapping_sub(g.canvas.npc_entities[aei][5]);
        // if ((m57a(i2)*4)/3 < (aC<<12)/a.i && (m57a(i3)*4)/3 < (l<<12)/a.i)
        if java_div(iabs(i2).wrapping_mul(4), 3).unwrap() < java_div(ishl(ac, 12), a_i).unwrap()
            && java_div(iabs(i3).wrapping_mul(4), 3).unwrap() < java_div(ishl(l, 12), a_i).unwrap()
        {
            z2 = false;
            // int i4 = (w[4]+q[ae][4]) >> 1;  int i5 = (w[5]+q[ae][5]) >> 1;
            let i4 = ishr(
                g.canvas.player_state[4].wrapping_add(g.canvas.npc_entities[aei][4]),
                1,
            );
            let i5 = ishr(
                g.canvas.player_state[5].wrapping_add(g.canvas.npc_entities[aei][5]),
                1,
            );
            g.canvas.camera_target_x = ishr(i4.wrapping_mul(a_i), 12).wrapping_sub(ishr(ac, 1));
            g.canvas.camera_target_y = ishr(i5.wrapping_mul(a_i), 12).wrapping_sub(ishr(l, 1));
        }
    }
    if z2 {
        // f168F = ((w[4]*a.i)>>12) - (aC>>1);  f169f = ((w[5]*a.i)>>12) - (l>>1);
        g.canvas.camera_target_x =
            ishr(g.canvas.player_state[4].wrapping_mul(a_i), 12).wrapping_sub(ishr(ac, 1));
        g.canvas.camera_target_y =
            ishr(g.canvas.player_state[5].wrapping_mul(a_i), 12).wrapping_sub(ishr(l, 1));
        match g.canvas.player_state[30] {
            0 => {
                g.canvas.camera_target_y = g
                    .canvas
                    .camera_target_y
                    .wrapping_sub(1i32.wrapping_mul(a_p));
            }
            1 => {
                g.canvas.camera_target_x = g
                    .canvas
                    .camera_target_x
                    .wrapping_add(1i32.wrapping_mul(a_i));
            }
            2 => {
                g.canvas.camera_target_y = g
                    .canvas
                    .camera_target_y
                    .wrapping_add(1i32.wrapping_mul(a_p));
            }
            3 => {
                g.canvas.camera_target_x = g
                    .canvas
                    .camera_target_x
                    .wrapping_sub(1i32.wrapping_mul(a_i));
            }
            _ => {}
        }
    }
    // f166q = ((f166q*100)+(f168F*28)) >> 7;  f167c = ((f167c*100)+(f169f*28)) >> 7;
    g.canvas.camera_x = ishr(
        g.canvas
            .camera_x
            .wrapping_mul(100)
            .wrapping_add(g.canvas.camera_target_x.wrapping_mul(28)),
        7,
    );
    g.canvas.camera_y = ishr(
        g.canvas
            .camera_y
            .wrapping_mul(100)
            .wrapping_add(g.canvas.camera_target_y.wrapping_mul(28)),
        7,
    );
    if g.canvas.player_state[11] != 0 {
        // In-level clamp: top margin 3 tiles; centre a sub-screen map.
        let lo_x = 0i32.wrapping_mul(a_p).wrapping_neg();
        if g.canvas.camera_x < lo_x {
            g.canvas.camera_x = lo_x;
        }
        let lo_y = 3i32.wrapping_mul(a_p).wrapping_neg();
        if g.canvas.camera_y < lo_y {
            g.canvas.camera_y = lo_y;
        }
        let hi_x = a_r.wrapping_add(0).wrapping_mul(a_i).wrapping_sub(ac);
        if g.canvas.camera_x > hi_x {
            g.canvas.camera_x = hi_x;
        }
        let hi_y = a_f.wrapping_add(3).wrapping_mul(a_p).wrapping_sub(l);
        if g.canvas.camera_y > hi_y {
            g.canvas.camera_y = hi_y;
        }
        if a_r.wrapping_add(0).wrapping_mul(a_i) < ac {
            g.canvas.camera_x = ishr(a_r.wrapping_mul(a_i), 1).wrapping_sub(ishr(ac, 1));
        }
        if a_f.wrapping_add(6).wrapping_mul(a_p) < l {
            g.canvas.camera_y = ishr(a_f.wrapping_mul(a_p), 1).wrapping_sub(ishr(l, 1));
        }
        return;
    }
    // Overworld clamp: top margin is the HUD plate height (hud_top_margin).
    let lo_x = 0i32.wrapping_mul(a_p).wrapping_neg();
    if g.canvas.camera_x < lo_x {
        g.canvas.camera_x = lo_x;
    }
    let lo_y = 0i32
        .wrapping_mul(a_p)
        .wrapping_neg()
        .wrapping_sub(g.canvas.hud_top_margin);
    if g.canvas.camera_y < lo_y {
        g.canvas.camera_y = lo_y;
    }
    let hi_x = a_r.wrapping_add(0).wrapping_mul(a_i).wrapping_sub(ac);
    if g.canvas.camera_x > hi_x {
        g.canvas.camera_x = hi_x;
    }
    let hi_y = a_f.wrapping_add(5).wrapping_mul(a_p).wrapping_sub(l);
    if g.canvas.camera_y > hi_y {
        g.canvas.camera_y = hi_y;
    }
    if a_r.wrapping_add(0).wrapping_mul(a_i) < ac {
        g.canvas.camera_x = ishr(a_r.wrapping_mul(a_i), 1).wrapping_sub(ishr(ac, 1));
    }
    if a_f.wrapping_add(5).wrapping_mul(a_p) < l {
        g.canvas.camera_y = ishr(a_f.wrapping_mul(a_p), 1).wrapping_sub(ishr(l, 1));
    }
}

/// `c.z:()V` — `alloc_core_arrays`. The New-Game character reset (the first
/// half of [`crate::shell_menu::menu_action`] case 1): reallocate the player record
/// (`w = new int[55]`), the six-category inventory (`a = new int[6][15][]`, per-category
/// slot widths `[9, 9, 7, 8, 6, 6]`), and the progress bitmask (`D = new int[23]`), then
/// null the eight per-level bitmask tables (`c.f124n/O/f125s/K/t/M/J/f126p` →
/// `level_bitmask_n/o`, `enemies_killed_mask`, `level_bitmask_k/t/m/j/p`) so the map load
/// reallocates them fresh. The `s = new int[19][4]` quest/journal-state table
/// ([`Game::quest_table`], `c.s:[[I`, distinct from `enemies_killed_mask` `c.s:[I`) is now
/// allocated here — the trigger-script quest opcodes 80/81 write it (increment 33). Shape `[]`.
pub fn alloc_core_arrays(g: &mut Game) {
    g.canvas.player_state = vec![0i32; 55]; // w = new int[55]
    let widths = [9usize, 9, 7, 8, 6, 6];
    g.canvas.inventory = widths.iter().map(|&wd| vec![vec![0i32; wd]; 15]).collect();
    g.canvas.progress_mask_d = vec![0i32; 23]; // D = new int[23]
    g.canvas.quest_table = vec![vec![0i32; 4]; 19]; // s = new int[19][4] — c.s:[[I quest/journal state
                                                    // n = O = s = K = t = M = J = p = null — the per-level bitmask tables.
    g.canvas.level_bitmask_n = Vec::new();
    g.canvas.level_bitmask_o = Vec::new();
    g.canvas.enemies_killed_mask = Vec::new();
    g.canvas.level_bitmask_k = Vec::new();
    g.canvas.level_bitmask_t = Vec::new();
    g.canvas.level_bitmask_m = Vec::new();
    g.canvas.level_bitmask_j = Vec::new();
    g.canvas.level_bitmask_p = Vec::new();
}

/// `c.l:()V` — `init_new_game_player`. The second half of the New-Game reset: fill the
/// player record `w` with `-1`, then stamp the starting-character values — position
/// `(w[4], w[5]) = (2048, 2048)`; HP `w[12] = 0x0032_0032` (50/50) and the mirrored
/// stat packs; base speed `w[16] = 1024`; facing `w[30] = 2`; gold `w[46] = 50`; level
/// `w[18] = 1`; the equipment slots `w[41..=45] = -1`; **the start map `w[11] = 13`** —
/// and clear the six-category inventory (`a[n][i][j] = -1`). The HP low short (50 > 0)
/// is what lets `load_map`'s guard proceed to build the world. Shape `[iinc×N]` (the
/// clear loops; the stat stores are constants).
pub fn init_new_game_player(g: &mut Game) {
    {
        let w = &mut g.canvas.player_state;
        for slot in w.iter_mut() {
            *slot = -1; // for (n) w[n] = -1
        }
        w[4] = 2048;
        w[5] = 2048;
        w[12] = 0x0032_0032;
        w[13] = 0x0014_0014;
        w[16] = 1024;
        w[30] = 2;
        w[14] = 0x0014_0014;
        w[15] = 983055;
        w[27] = 0;
        w[28] = 0;
        w[27] = 0;
        w[17] = 0;
        w[19] = 0;
        w[20] = 327685;
        w[21] = 327685;
        w[22] = 327685;
        w[23] = 327685;
        w[24] = 0;
        w[25] = 327685;
        w[26] = 327685;
        w[46] = 50;
        w[40] = 0;
        w[47] = 0;
        w[48] = 0;
        w[49] = 0;
        w[50] = 0;
        w[51] = 0;
        w[53] = 0;
        w[54] = 1310770;
        w[41] = -1;
        w[42] = -1;
        w[43] = -1;
        w[44] = -1;
        w[45] = -1;
        w[18] = 1;
        w[11] = 13;
        w[39] = 0;
    }
    // for (a) for (i) for (j) a[n][i][j] = -1 — clear the inventory slots.
    for cat in g.canvas.inventory.iter_mut() {
        for row in cat.iter_mut() {
            for slot in row.iter_mut() {
                *slot = -1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use gothic_jvm::VirtualClock;

    #[test]
    fn main_loop_tail_advances_and_wraps_the_frame_counter() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.frame_counter = 99999;

        advance_frame_counter(&mut g);

        assert_eq!(g.canvas.frame_counter, 0);
    }

    #[test]
    #[should_panic(expected = "not in the c.f switch (Java NPE on the null def table)")]
    fn quickslot_name_preserves_the_retail_invalid_category_failure() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0; 55];
        g.canvas.inventory = vec![vec![vec![0; 9]]; 6];
        g.canvas.player_state[39] = 1;
        g.canvas.player_state[40] = 0;
        g.canvas.player_state[31] = 5;

        build_quickslot_name(&mut g);
    }

    #[test]
    fn set_state_writes_game_state_for_the_load_task_transitions() {
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);
        g.canvas.game_state = 99;
        set_state(&mut g, 3, &clock);
        assert_eq!(g.canvas.game_state, 3);
        set_state(&mut g, 6, &clock);
        assert_eq!(g.canvas.game_state, 6);
    }

    #[test]
    fn enter_state_2_resets_the_menu_and_key_release_state() {
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);

        // Perturb every field state 2 must reset, away from its target value.
        g.canvas.splash_image = Some(gothic_me::Image::create_mutable(4, 4));
        g.shell.hud_overlay_active = true; // <clinit> value; state 2 clears it
        g.shell.menu_flags = 0b111;
        g.shell.menu_selected_index = 7;
        for slot in g.canvas.key_up_state.iter_mut() {
            *slot = 0;
        }

        set_state(&mut g, 2, &clock);

        assert_eq!(g.canvas.game_state, 2);
        assert!(g.canvas.splash_image.is_none()); // b = null
        assert!(!g.shell.hud_overlay_active); // HG.f39l = false
        assert_eq!(g.shell.menu_flags, 0); // HG.v = 0
        assert_eq!(g.shell.menu_selected_index, -1); // HG.f41j = -1
                                                     // A(): all 20 key-release slots set to 10.
        assert_eq!(g.canvas.key_up_state.len(), 20);
        assert!(g.canvas.key_up_state.iter().all(|&s| s == 10));
        // request_sound(0) with no sound bank loaded is a safe no-op (no channel).
    }

    #[test]
    fn enter_state_2_is_the_arm_that_runs_reset() {
        // R3 control: prove the reset is the state-2 arm specifically, not a blanket
        // side effect. Entering state 6 (a no-op arm) must NOT touch key_up_state.
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);
        for slot in g.canvas.key_up_state.iter_mut() {
            *slot = 3;
        }
        set_state(&mut g, 6, &clock);
        assert!(
            g.canvas.key_up_state.iter().all(|&s| s == 3),
            "state 6 has no dispatch case; it must not run the reset"
        );
    }

    /// A synthetic `/a` master-data pack: sprite_meta = `parts.0`, menus =
    /// `parts.1` (rows), magnitude_lut = `parts.2`.
    fn synthetic_a(sprite_meta: &[i16], menus: &[&[i16]], lut: &[i16]) -> Vec<i8> {
        let mut a = crate::jio::ByteSink::new();
        a.write_short(sprite_meta.len() as i32);
        for &v in sprite_meta {
            a.write_short(v as i32);
        }
        a.write_short(menus.len() as i32);
        for row in menus {
            a.write_short(row.len() as i32);
            for &v in *row {
                a.write_short(v as i32);
            }
        }
        a.write_short(lut.len() as i32);
        for &v in lut {
            a.write_short(v as i32);
        }
        a.to_byte_array()
    }

    #[test]
    fn enter_state_1_loads_the_master_data_pack() {
        // State 1 runs load_master_data over the `/a` pack, filling sprite_meta,
        // menus, and magnitude_lut from the stream.
        let mut g = Game::default();
        class_init_all(&mut g);
        let clock = VirtualClock::new(0);
        g.shell.resources.insert(
            "/a".to_string(),
            synthetic_a(&[111, 222], &[&[7], &[8, 9]], &[10, 20, 30]),
        );

        set_state(&mut g, 1, &clock);

        assert_eq!(g.canvas.game_state, 1);
        assert_eq!(g.canvas.sprite_meta, vec![111i16, 222]);
        assert_eq!(g.shell.menus, vec![vec![7i16], vec![8i16, 9]]);
        assert_eq!(g.canvas.magnitude_lut, vec![10i32, 20, 30]);
    }

    #[test]
    fn load_master_data_reports_failure_and_is_hermetic_without_a() {
        // R3 control: no "/a" -> the first readShort NPEs -> caught -> returns true,
        // and the tables are untouched (proof the load populates them, not defaults).
        let mut g = Game::default();
        class_init_all(&mut g);
        assert!(load_master_data(&mut g), "missing /a must report failure");
        assert!(g.canvas.sprite_meta.is_empty());
        assert!(g.shell.menus.is_empty());
        assert!(g.canvas.magnitude_lut.is_empty());
    }

    #[test]
    fn load_master_data_swallows_a_truncated_pack_without_panicking() {
        // R10: a truncated /a raises EOF mid-parse; the catch swallows it (returns
        // true) rather than panicking, leaving the faithful partial state.
        let mut g = Game::default();
        class_init_all(&mut g);
        let mut a = crate::jio::ByteSink::new();
        a.write_short(3); // sprite_meta claims 3 shorts...
        a.write_short(1); // ...but only one follows -> EOF in the first loop.
        g.shell
            .resources
            .insert("/a".to_string(), a.to_byte_array());
        assert!(load_master_data(&mut g));
        assert_eq!(g.canvas.sprite_meta.len(), 3); // allocated then partially filled
        assert_eq!(g.canvas.sprite_meta[0], 1);
    }

    #[test]
    fn load_save_times_reads_slot_timestamps() {
        let mut g = Game::default();
        class_init_all(&mut g);
        // Seed a known 8-byte timestamp into slots 3 and 2 (the record layout
        // begin_load_buffer reads back; readLong consumes the first 8 bytes).
        let mut s3 = crate::jio::ByteSink::new();
        s3.write_long(0x0011_2233_4455_6677);
        let mut s2 = crate::jio::ByteSink::new();
        s2.write_long(-9);
        crate::shell_serialization::write_save_record(&mut g, 3, &s3.to_byte_array());
        crate::shell_serialization::write_save_record(&mut g, 2, &s2.to_byte_array());
        g.canvas.save_time_slot3 = -1; // c.d:J <clinit> sentinel
        g.canvas.save_time_slot2 = -1; // c.a:J <clinit> sentinel

        load_save_times(&mut g);

        assert_eq!(g.canvas.save_time_slot3, 0x0011_2233_4455_6677);
        assert_eq!(g.canvas.save_time_slot2, -9);
        // The four stream handles are nulled afterwards (R4).
        assert!(g.shell.load_buffer.is_none());
        assert!(g.shell.save_buffer.is_none());
    }

    #[test]
    fn load_save_times_skips_missing_slots_and_swallows_truncation() {
        // R3 control: a missing slot (o(slot) false) is skipped and a truncated
        // record (readLong hits EOF) is swallowed — both leave the -1 sentinel,
        // proving the read populates the field rather than a blanket default.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.save_time_slot3 = -1;
        g.canvas.save_time_slot2 = -1;
        // Slot 3 absent -> o(3) false. Slot 2 has only 4 bytes -> readLong EOF.
        let mut trunc = crate::jio::ByteSink::new();
        trunc.write_int(5);
        crate::shell_serialization::write_save_record(&mut g, 2, &trunc.to_byte_array());

        load_save_times(&mut g);

        assert_eq!(
            g.canvas.save_time_slot3, -1,
            "a missing slot must leave the sentinel"
        );
        assert_eq!(
            g.canvas.save_time_slot2, -1,
            "a truncated record must be swallowed, leaving the sentinel"
        );
    }

    /// Minimal main-menu (id 0) fixture so `set_menu_state(0)` builds without
    /// touching the localization tables: one selectable type-107 row whose label
    /// id is negative (so `localized_text_by_parts` yields "" without a lookup),
    /// plus the sprite-metric + screen dims the layout reads.
    fn setup_bare_menu0(g: &mut Game) {
        g.shell.menus = vec![vec![-1i16, 0, 107, 0]];
        g.canvas.sprite_meta = vec![0i16; 2000]; // layout reads up to index 1750
        g.canvas.screen_width = 240;
        g.canvas.screen_height = 320;
    }

    #[test]
    fn enter_state_5_builds_the_menu_and_warms_the_loading_sprite() {
        // State 5 runs set_menu_state(0) (building the menu model) then warms
        // sprite 159 through the REAL loader. With a sized frame table but no
        // /i page resource the load fails soft — retail's catch: the partial
        // frame dropped and meta[159*11+9] |= 1 (marked failed), no panic.
        let mut g = Game::default();
        class_init_all(&mut g);
        setup_bare_menu0(&mut g);
        g.canvas.sprite_frames = vec![None; 273];
        g.canvas.sprite_regions = vec![None; 273];
        g.canvas.sprite_meta = vec![0i16; 273 * 11];
        g.canvas.sprite_meta[159 * 11 + 3] = 7; // a page id, so the decode is attempted
        let clock = VirtualClock::new(0);
        set_state(&mut g, 5, &clock);
        assert_eq!(g.canvas.game_state, 5);
        assert_eq!(
            g.canvas.sprite_meta[159 * 11 + 9] & 1,
            1,
            "the missing-page load marks sprite 159 failed (meta bit 1)"
        );
        assert!(
            g.canvas.sprite_frames[159].is_some(),
            "the row was lazily allocated"
        );
    }

    #[test]
    fn boot_engine_runs_its_prefix_and_the_engine_build() {
        // The deferred boot op end-to-end (G-29): the language/version-string
        // prefix, the promo/save-time reads, then the case-1 ENGINE BUILD —
        // init_sprite_atlas (the missing /i takes retail's catch: the 32767
        // fallback buffer), alloc_model_slots, init_audio, and the sprite-159
        // warm (missing page -> marked failed, meta bit 1). sprite_meta is the
        // /a-pack table load_master_data sizes before the boot op in retail.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.sprite_meta = vec![0i16; 273 * 11];
        boot_engine(&mut g, 1);
        assert_eq!(
            g.canvas.image_read_buffer.len(),
            32767,
            "the /i catch fallback"
        );
        assert_eq!(g.canvas.models.len(), 8, "the model slots allocated");
        assert!(
            g.shell.sound_bank.is_some(),
            "init_audio built the bank (empty here: no sound resources)"
        );
        assert_eq!(
            g.canvas.sprite_meta[159 * 11 + 9] & 1,
            1,
            "the loading-sprite warm failed soft (no page bytes)"
        );
    }

    // ---- world_step per-frame builders (increment 24) ----

    #[test]
    fn update_temp_effects_expires_fresh_rows() {
        // build_table_o shape: new int[8][13], all -1, col3 = 0 (active). A fresh
        // world's rows have an expired (-1) timer, so the first frame decrements
        // (-1 → -2), flags them spent (0x10000), and unplaces them (col0 = -1).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.canvas.table_o = (0..8)
            .map(|_| {
                let mut r = vec![-1i32; 13];
                r[3] = 0;
                r
            })
            .collect();
        update_particles(&mut g);
        for row in &g.canvas.table_o {
            assert_ne!(row[3] & 0x10000, 0, "the expired row is flagged spent");
            assert_eq!(row[0], -1, "unplaced: col0 = pack(-1, -1) = -1");
        }
        // A second frame: every row is now skipped (0x10000) — no panic, no change.
        update_particles(&mut g);
        assert!(g.canvas.table_o.iter().all(|r| r[10] == -2));
    }

    #[test]
    fn effect_arena_spawns_steps_and_expires_a_heal_column() {
        // Batch 7 (the effect-arena port): spawn_heal_effect seeds ten particles
        // and the per-kind stepper RISES them each frame; the dwell running out
        // flags the row spent and unplaces it.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.rng = crate::jrandom::JavaRandom::with_seed(7);
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];
        crate::world::build_table_o(&mut g); // T(): the arena
        let w = g.canvas.effect_cursor as usize;
        spawn_heal_effect(&mut g, 3 << 12, 4 << 12, -1);
        assert_eq!(
            g.canvas.effect_cursor,
            (w as i32 + 1) % 8,
            "the cursor advanced"
        );
        assert_eq!(g.canvas.table_o[w][11], 9, "kind 9");
        assert_eq!(g.canvas.table_o[w][10], 24, "the 24-frame dwell");
        assert_eq!(g.canvas.table_o[w][3] & 0x10000, 0, "live");
        // The col-2 HIGH is the arena row index (the master-table stamp) — the
        // steppers index effect_particles through it; stamp it as the build does.
        g.canvas.table_o[w][2] = (w as i32) << 16;
        let h0 = g.canvas.effect_particles[w][2];
        update_particles(&mut g);
        assert_eq!(g.canvas.table_o[w][10], 23, "the dwell ticked");
        let h1 = g.canvas.effect_particles[w][2] as i32;
        assert!(
            h1 == h0 as i32 + 256 || h1 < 256,
            "the heal particle rose 256 (or wrapped past 8192): {h0} -> {h1}"
        );
        // Run the dwell out: the row expires, flags spent, and unplaces.
        for _ in 0..30 {
            update_particles(&mut g);
        }
        assert_ne!(
            g.canvas.table_o[w][3] & 0x10000,
            0,
            "the expired row is spent"
        );
        assert_eq!(g.canvas.table_o[w][0], -1, "unplaced to (-1, -1)");
    }

    #[test]
    fn overworld_encounter_rolls_a_party_and_opens_the_confirm_box() {
        // Batch 8 (the overworld sim): on the overworld origin (1,2), standing on
        // a class-1 encounter terrain with no SAFE tile in the 5x5 window, the
        // 1-in-10 roll offers a wilderness encounter: the party tables roll, the
        // dialog context stores (class, flavor, RETURN facing), and the message
        // box opens wired to the travel-confirm pair 102/101.
        fn setup(seed: i64) -> Game {
            let mut g = Game::default();
            class_init_all(&mut g);
            g.shell.rng = crate::jrandom::JavaRandom::with_seed(seed);
            g.canvas.player_state = vec![0i32; 56];
            g.canvas.player_state[0] = 5 | (5 << 16); // tile (5,5)
            g.canvas.player_state[18] = 1; // level 1
            g.canvas.player_state[30] = 0; // facing 0 -> RETURN 2
            g.world.level_origin = 1 | (2 << 16); // a.N: the overworld origin gate
            g.world.dim0 = 12;
            g.world.dim1 = 12;
            // Terrain byte 0 (class 1) everywhere: tile word HIGH short = 0.
            g.world.tile_map = vec![vec![0i32; 12]; 12];
            let mut def = vec![0i32; 30];
            def[5] = 1; // level requirement: eligible at level 1
            def[27] = 0; // type 0 -> the 175 name
            g.canvas.npc_defs = vec![def];
            g.canvas.screen_width = 176;
            g.canvas.screen_height = 208;
            g.canvas.sprite_meta = vec![0i16; 1700];
            g.canvas.fonts = vec![None, None, Some(gothic_me::Font::get_default_font())];
            g.canvas.font_metrics = vec![0, 0, 0];
            g
        }
        for seed in 0..64i64 {
            let mut g = setup(seed);
            if overworld_random_encounter(&mut g) {
                assert!(g.world.party_kind_count >= 1, "the party rolled");
                assert_eq!(g.canvas.dialog_resume_slot, 1, "class 1 (terrain 0)");
                assert_eq!(g.canvas.dialog_resume_r, 0, "no flavor for terrain 0");
                assert_eq!(g.canvas.dialog_resume_ag, 2, "facing 0 returns south (2)");
                assert!(g.canvas.in_message_box, "the confirm box opened");
                assert_eq!(
                    g.canvas.soft_key_left_action, 102,
                    "wired to travel-confirm OK"
                );
                assert_eq!(g.canvas.soft_key_right_action, 101, "and Cancel");
                return;
            }
            // A failed roll must leave no party/box side effects.
            assert!(!g.canvas.in_message_box);
        }
        panic!("no seed in 0..64 passed the 1-in-10 encounter roll");
    }

    #[test]
    fn overworld_encounter_is_suppressed_near_safe_terrain() {
        // R3 control: a SAFE terrain (9) inside the 5x5 window suppresses the
        // encounter for EVERY seed that would otherwise roll one.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 56];
        g.canvas.player_state[0] = 5 | (5 << 16);
        g.world.level_origin = 1 | (2 << 16);
        g.world.dim0 = 12;
        g.world.dim1 = 12;
        g.world.tile_map = vec![vec![0i32; 12]; 12];
        g.world.tile_map[6][6] = 9 << 16; // a SAFE terrain two tiles away
        for seed in 0..64i64 {
            g.shell.rng = crate::jrandom::JavaRandom::with_seed(seed);
            assert!(
                !overworld_random_encounter(&mut g),
                "seed {seed}: the safe zone must suppress"
            );
        }
    }

    #[test]
    fn update_projectiles_skips_spent_rows() {
        let mut g = Game::default();
        class_init_all(&mut g);
        let mut r = vec![0i32; 15];
        r[3] = 0x10000; // spent
        g.canvas.table_j = vec![r];
        update_projectiles(&mut g, &VirtualClock::new(0)); // no panic, no row touched
        assert_eq!(g.canvas.table_j[0][13], 0, "a spent row never ticks");
    }

    #[test]
    fn update_projectiles_expires_a_live_row_into_the_impact() {
        // R3 control (batch 8 — the ported body): a live row with ONE remaining
        // flight tick resolves the impact at its tracked target: the row goes
        // spent and the [8]-HIGH arc residue clears (the zero-damage keep path).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 56];
        g.canvas.player_state[3] = 0x10;
        g.canvas.combat_target = -1; // ae: no live plate target (m63d(-1) clears)
        g.world.entities = vec![crate::world::PLAYER, crate::world::PLAYER];
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];
        let mut r = vec![0i32; 15];
        r[3] = 2; // live (linked)
        r[11] = 0; // shooter/target both a.d[0]: pack(0, 0) (a harness self-shot)
        r[13] = 1 | (10 << 16); // ONE remaining tick of 10
        g.canvas.table_j = vec![r];
        update_projectiles(&mut g, &VirtualClock::new(0));
        assert_ne!(
            g.canvas.table_j[0][3] & 0x10000,
            0,
            "the row resolved spent"
        );
    }

    #[test]
    fn update_status_effects_skips_inactive_rows() {
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.table_v = vec![vec![-1i32; 11]]; // col6 = -1 (inactive)
        update_spells(&mut g, &VirtualClock::new(0)); // no panic
    }

    #[test]
    fn spell_machine_casts_and_applies_a_self_heal() {
        // Batch 7 (the spell machine): a held-fire SELF-HEAL cast charges through
        // the phase-0 timer, applies the heal over the one owner (+ the kind-9
        // visual into the effect arena), and the cancel press commits the end.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.shell.rng = crate::jrandom::JavaRandom::with_seed(3);
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1i32; 8]; 8];
        crate::world::build_table_o(&mut g); // T(): the effect arena
        g.canvas.table_v = vec![vec![0i32; 11]; 10];
        for r in g.canvas.table_v.iter_mut() {
            r[6] = -1;
        }
        g.canvas.spell_targets = vec![None; 10];
        // The self-heal def: name 456, power 5, mana 10%, instant (-1), class 0,
        // kind 0 (heal), sound 0.
        let mut du = vec![0i32; 10];
        du[0] = 456;
        du[3] = 5;
        du[4] = 10;
        du[5] = -1;
        du[6] = 0;
        du[8] = 0;
        g.canvas.def_u = vec![du];
        alloc_core_arrays(&mut g);
        g.canvas.inventory[4][0][4] = 0; // the equipped spell slot resolves def 0
        let mut w = vec![0i32; 55];
        w[3] = 0x10; // the player bit (the stat arms)
        w[12] = (10 & 0xFFFF) | (100 << 16); // hurt: 10/100 HP
        w[13] = (50 & 0xFFFF) | (100 << 16); // mana 50/100
        w[0] = 0;
        g.canvas.player_state = w;
        g.canvas.combat_target = -1;

        let clock = VirtualClock::new(0);
        cast_spell(&mut g, 0, &clock); // c.j(0): arm slot 0
        assert_eq!(g.canvas.table_v[0][6] & 0xFF, 0, "slot 0 armed on def 0");
        assert!(g.canvas.sim_frozen, "the cast freezes the sim");
        assert!(
            matches!(g.canvas.spell_targets[0], Some(t) if t == crate::world::PLAYER),
            "a class-0 spell targets the caster"
        );
        // The phase-0 timer (2) counts down, then the instant APPLY charges once.
        let hp0 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
        for _ in 0..4 {
            update_spells(&mut g, &clock);
        }
        let hp1 = (g.canvas.player_state[12] & 0xFFFF) as i16 as i32;
        assert!(hp1 > hp0, "the self-heal applied: {hp0} -> {hp1}");
        assert!(
            g.canvas.table_o.iter().any(|r| r[11] == 9),
            "the 456 visual spawned the kind-9 heal column"
        );
        let mana1 = (g.canvas.player_state[13] & 0xFFFF) as i16 as i32;
        assert!(mana1 < 50, "the charge debited mana: 50 -> {mana1}");
        // The cancel press unfreezes; the next tick commits the end.
        cast_spell(&mut g, 0, &clock);
        assert!(!g.canvas.sim_frozen, "the second press cancels the freeze");
        update_spells(&mut g, &clock);
        assert_eq!(g.canvas.table_v[0][6], -1, "the slot released");
        assert_eq!(g.canvas.attack_cooldown, 10, "the end sets the 10 cooldown");
    }

    #[test]
    fn direct_damage_spell_alerts_the_targets_pack() {
        use crate::game::{EntityRef, EntitySource};

        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.dim0 = 8;
        g.world.dim1 = 8;
        g.world.entity_spatial_grid = vec![vec![-1; 8]; 8];
        g.canvas.tile_render = vec![0; 8 * 2 * 8 * 2 * 3];

        let mut def = vec![0i32; 30];
        def[1] = 7; // faction shared by the pack
        def[11] = 1; // pack-alert radius
        def[13] = 0x80; // alert the pack when struck
        g.canvas.npc_defs = vec![def];

        let mut target = vec![0i32; 32];
        target[1] = -1;
        target[2] = 0; // running id 0, NPC-table id 0
        target[3] = 0x20 | 8;
        target[4] = 2 << 12;
        target[5] = 2 << 12;
        target[11] = 0;
        target[12] = 1000 | (1000 << 16);
        target[14] = -1;
        target[15] = -1;
        target[16] = -1;
        target[20] = -1;

        let mut member = target.clone();
        member[1] = 0xFFFF0000u32 as i32; // spatial-chain next = running id 0
        member[2] = 1 | (1 << 16); // running id 1, NPC-table id 1
        member[4] = 3 << 12;
        member[20] = -1;
        g.canvas.npc_entities = vec![target, member];

        g.canvas.player_state = vec![0i32; 56];
        g.canvas.player_state[2] = 2; // running id 2
        g.canvas.player_state[3] = 0x10 | 8;
        g.canvas.player_state[4] = 4 << 12;
        g.canvas.player_state[5] = 2 << 12;
        g.canvas.player_state[12] = 1000 | (1000 << 16);
        g.canvas.player_state[13] = 100 | (100 << 16);

        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Npc,
                row: 1,
            },
            crate::world::PLAYER,
        ];
        g.world.entity_spatial_grid[2][2] = 1;

        let mut spell = vec![0i32; 10];
        spell[3] = 1;
        spell[4] = 100;
        spell[5] = -1;
        spell[6] = 1; // creature-targeting class
        spell[8] = 1; // direct damage
        g.canvas.def_u = vec![spell];
        g.canvas.table_v = vec![vec![0i32; 11]];
        g.canvas.combat_target = -1;

        assert!(apply_spell_effect(
            &mut g,
            0,
            1,
            Some(EntityRef {
                src: EntitySource::Npc,
                row: 0,
            }),
        ));
        assert_ne!(
            g.canvas.npc_entities[1][13] & 0x8000,
            0,
            "a same-faction pack member is alerted"
        );
        assert_eq!(
            (g.canvas.npc_entities[1][20] & 0xFFFF) as i16 as i32,
            2,
            "the pack member adopts the player's running id"
        );
    }

    #[test]
    fn run_active_triggers_noop_without_triggers() {
        // Even with an armed script slot, an empty trigger table means the driver
        // does nothing (the `t.length > 0` guard).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.active_scripts[0][0] = 1; // armed
        run_scripts(&mut g, &VirtualClock::new(0)); // trigger_table empty → no panic
    }

    /// Arm an active-script slot whose byte-script is `[opcode, operands…]` and run
    /// it to completion through the real [`run_scripts`] driver (a non-empty
    /// `trigger_table` so the guard passes).
    fn run_one_script(g: &mut Game, script: &[i8]) {
        g.canvas.trigger_table = vec![vec![0i32; 7]]; // non-empty (the `c.t` guard)
        g.canvas.placement_blobs = vec![script.to_vec()]; // c.b[0]
        g.canvas.active_scripts[0] = vec![0i32; 20];
        g.canvas.active_scripts[0][0] = 1; // armed
        g.canvas.active_scripts[0][1] = 0; // trigger row 0
        g.canvas.active_scripts[0][2] = 0; // script id 0
        g.canvas.active_scripts[0][9] = 16; // stack base (as dispatch_trigger arms it)
        run_scripts(g, &VirtualClock::new(0));
    }

    /// Minimum real conversation/text surface needed by opcode 54 and
    /// `start_conversation`, without loading the retail resource archive.
    fn setup_conversation_harness(g: &mut Game) {
        g.canvas.screen_width = 240;
        g.canvas.screen_height = 320;
        g.canvas.conversation_region_x = 10;
        g.canvas.conversation_region_y = 20;
        g.canvas.conversation_region_w = 200;
        g.canvas.conversation_region_h = 100;
        g.canvas.sprite_meta = vec![0i16; 1700];
        g.canvas.fonts = vec![Some(gothic_me::Font::get_default_font()); 3];
        g.canvas.font_metrics = vec![0, 0, 8 << 16];
        let mut main = vec![Some(String::new()); 500];
        main[33] = Some("Strength".to_string()); // stat selector 4 + 29
        main[34] = Some("Gold".to_string());
        main[83] = Some("Done".to_string());
        main[471] = Some("Train".to_string());
        main[472] = Some("Paid".to_string());
        g.shell.language_strings[0] = Some(main);
    }

    #[test]
    fn interpreter_sets_a_story_flag_and_retires_the_slot() {
        // (a)-headline in miniature: a set-flag byte-script `[37, 2, 3]` sets
        // `progress_mask_d[2]` bit 3 and runs off the end, retiring the slot.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.progress_mask_d = vec![0i32; 8];
        assert_eq!(
            g.canvas.progress_mask_d[2] & (1 << 3),
            0,
            "flag clear first"
        );
        run_one_script(&mut g, &[37, 2, 3]); // set D[2] |= 1<<3
        assert_ne!(
            g.canvas.progress_mask_d[2] & (1 << 3),
            0,
            "opcode 37 set the flag bit"
        );
        assert_eq!(g.canvas.active_scripts[0][0], 0, "slot retired at end");
        // R3 control: opcode 38 clears the same bit back to 0.
        run_one_script(&mut g, &[38, 2, 3]);
        assert_eq!(
            g.canvas.progress_mask_d[2] & (1 << 3),
            0,
            "opcode 38 cleared it"
        );
    }

    #[test]
    fn ending_shaped_script_runs_to_completion_and_retires() {
        // The campaign-ENDING chain in miniature: sound (73) -> quest-objective
        // complete (81, the G-4 byte+i24 decode) -> reward (64) -> info-overlay
        // close (76, ported this increment) -> run off the end. On the pre-G-4
        // build the one-byte PC desync after 81 misparsed everything downstream
        // (the observed forever-spin once the ending sound played); with the
        // aligned decode and the 76 arm ported the whole chain completes in one
        // frame and the slot retires.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[3] = 0x10; // the player-actor flag (the stat switch's gate)
        g.canvas.player_state[12] = 50 | (50 << 16); // alive
        g.canvas.quest_table = vec![vec![0i32; 4]; 4];
        g.shell.hud_overlay_active = true; // an open overlay for 76 to close
        g.shell.info_lines.push("stale".to_string());
        run_one_script(
            &mut g,
            &[
                73, 9, // play sound 9 (no channel on the bare harness: a gated no-op)
                81, 2, 0, 0, 7, // quest 2 objective-complete (byte + i24)
                64, 22, 0, 5,  // reward: stat 22 += 5 (byte + short)
                76, // info-overlay close (no operands)
            ],
        );
        assert_eq!(g.canvas.active_scripts[0][0], 0, "slot retired (no spin)");
        assert!(!g.shell.hud_overlay_active, "76 dropped the overlay");
        assert!(g.shell.info_lines.is_empty(), "76 cleared the info lines");
        assert!(
            !g.canvas.scripted_input_lock,
            "the off-end retire released the scripted lock 76 raised"
        );
        assert_eq!(
            (g.canvas.quest_table[2][0] & 0xFFFF) as i16,
            2,
            "81 marked the quest done"
        );
        assert_ne!(
            g.canvas.player_state[16], 0,
            "64 granted the reward (stat 22 -> col 16)"
        );
    }

    #[test]
    fn interpreter_globals_flag_test_and_branch() {
        // Globals (34 set / 33 read), the flag test (36), the compare (26/27) and the
        // conditional jump (19 jump-if-zero) compose: set global 0 = 5, push it, push
        // literal-via-flag, compare, branch. Here: set D[0] bit 1, opcode 36 pushes 1,
        // opcode 19 (pop; jump if zero) does NOT jump (top is 1), so opcode 37 runs and
        // sets D[1] bit 0. The PC/branch math is exercised end to end.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.progress_mask_d = vec![0i32; 8];
        g.canvas.progress_mask_d[0] = 1 << 1; // D[0] bit 1 set
                                              // [36 0 1]  push (D[0]&1<<1)!=0 -> 1
                                              // [19 <short=9>] pop; jump-if-zero to 9 (past the set) — top is 1, no jump
                                              // [37 1 0] set D[1] bit 0
                                              // offset: 36@0(3 bytes) 19@3(3 bytes: op+short) 37@6(3 bytes) end@9
        run_one_script(&mut g, &[36, 0, 1, 19, 0, 9, 37, 1, 0]);
        assert_ne!(
            g.canvas.progress_mask_d[1] & 1,
            0,
            "the branch fell through and set D[1] bit 0"
        );

        // R3: with the flag CLEAR, opcode 36 pushes 0, opcode 19 jumps to 9 (past the
        // set), so D[1] bit 0 stays clear.
        let mut g2 = Game::default();
        class_init_all(&mut g2);
        g2.canvas.progress_mask_d = vec![0i32; 8];
        run_one_script(&mut g2, &[36, 0, 1, 19, 0, 9, 37, 1, 0]);
        assert_eq!(
            g2.canvas.progress_mask_d[1] & 1,
            0,
            "the branch skipped the set (jump taken)"
        );
    }

    #[test]
    fn interpreter_toggles_triggers_over_the_one_owner_table() {
        // Opcodes 4/5 disable/enable a trigger over `trigger_table` (the single `c.t`
        // owner after the increment-29 R4 consolidation). A `[5, 1]` enable then a
        // `[4, 1]` disable flip row 1's active flag.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.trigger_table = vec![vec![0i32; 7], vec![0i32; 7]];
        run_one_script_keep_triggers(&mut g, &[5, 1]);
        assert_eq!(
            g.canvas.trigger_table[1][1], 1,
            "opcode 5 enabled trigger 1"
        );
        run_one_script_keep_triggers(&mut g, &[4, 1]);
        assert_eq!(
            g.canvas.trigger_table[1][1], 0,
            "opcode 4 disabled trigger 1"
        );
    }

    /// Like [`run_one_script`] but keeps the caller's `trigger_table` (for the
    /// trigger-toggle opcodes that index it).
    fn run_one_script_keep_triggers(g: &mut Game, script: &[i8]) {
        g.canvas.placement_blobs = vec![script.to_vec()];
        g.canvas.active_scripts[0] = vec![0i32; 20];
        g.canvas.active_scripts[0][0] = 1;
        g.canvas.active_scripts[0][9] = 16;
        run_scripts(g, &VirtualClock::new(0));
    }

    #[test]
    fn interpreter_opcode_66_gives_the_item_into_the_one_inventory_owner() {
        // Batch 6 (G-25): GIVE ITEM collects through add_inventory_item (`c.c:(I[I)Z`,
        // result popped) — NOT the same-letter direction helper `c.c:(I[I)V` the
        // decompilers conflate. An Item-category (5) instance row with room lands in
        // inventory[5]: the row's HIDDEN bit (0x10000) clears, the intake copies the
        // def id and voids the source (col 4 = -1).
        let mut g = Game::default();
        new_game_char(&mut g);
        let mut row = vec![0i32; 32];
        row[3] = 0x200 | 0x10000; // the Item kind flag + HIDDEN (cleared by the arm)
        row[4] = 9; // def id
        g.canvas.placement_items = vec![row];
        run_one_script(&mut g, &[66, 5, 0]); // give placement_items[0] into category 5
        assert_eq!(
            g.canvas.placement_items[0][3] & 0x10000,
            0,
            "the give did not clear the HIDDEN bit"
        );
        assert_eq!(
            g.canvas.placement_items[0][4], -1,
            "the intake did not void the source row"
        );
        assert!(
            g.canvas.inventory[5].iter().any(|r| r[4] == 9),
            "the given item did not land in the inventory owner"
        );
    }

    #[test]
    fn interpreter_training_menu_commits_and_reopens_with_the_paid_prompt() {
        // The true 54 -> conversation -> 55 -> 54 loop. The first menu offers the
        // 1/5/10 LP choices, dismissing it with choice 0 re-arms the script, 55
        // charges one LP/stat point and jumps to opcode 54's saved address, and the
        // reopened conversation uses prompt 472 because a payment just occurred.
        let mut g = Game::default();
        new_game_char(&mut g);
        setup_conversation_harness(&mut g);
        g.canvas.player_state[19] = 10; // learning points
        g.canvas.conversation_speaker = 7; // the one retail c.an:I owner
        g.canvas.conversation_name_id = -1;
        g.canvas.def_r = vec![vec![34]]; // cost item 0 names the gold pool
        let stat_before = player_stat(&g, 4, true);
        let gold_before = g.canvas.player_state[46];

        // 54(stat=4, cost item=0 => gold, factor=2), then 55(jump PCs all zero). The
        // successful choice takes 55's fall-through back to script_scratch_ah=0.
        run_one_script(&mut g, &[54, 4, 0, 0, 0, 2, 55, 0, 0, 0, 0, 0, 0]);
        assert!(g.canvas.in_conversation);
        assert_eq!(g.canvas.active_scripts[0][0], 2, "54 blocked the script");
        assert_eq!(g.canvas.training_option_count_m, 3, "1/5/10 choices");
        assert_eq!(g.canvas.conversation_choices.len(), 4, "three steps + Done");
        assert_eq!(g.canvas.conversation_speaker, 7);

        conversation_advance(&mut g); // choice index 0; re-arm slot 0
        run_scripts(&mut g, &VirtualClock::new(0));

        assert_eq!(player_stat(&g, 4, true), stat_before + 1);
        assert_eq!(g.canvas.player_state[19], 9, "55 charged one LP");
        assert_eq!(
            g.canvas.player_state[46],
            gold_before - 2,
            "55 charged gold"
        );
        assert!(g.canvas.training_just_paid_w);
        assert!(g.canvas.in_conversation, "54 reopened after the commit");
        assert_eq!(g.canvas.active_scripts[0][0], 2);
        assert_eq!(g.canvas.conversation_text.concat(), "Paid");
    }

    #[test]
    fn training_refusals_and_item_charge_follow_the_retail_outcomes() {
        let mut g = Game::default();
        new_game_char(&mut g);
        setup_conversation_harness(&mut g);
        g.canvas.conversation_name_id = -1;

        // No LP records outcome 1 and does not open/block a conversation.
        assert!(!script_training_menu(
            &mut g,
            0,
            4,
            0,
            0,
            &VirtualClock::new(0)
        ));
        assert_eq!(g.canvas.training_outcome_at, 1);
        assert!(!g.canvas.in_conversation);

        // Enough LP but no required item records outcome 2.
        g.canvas.player_state[19] = 10;
        assert!(!script_training_menu(
            &mut g,
            0,
            4,
            7,
            2,
            &VirtualClock::new(0)
        ));
        assert_eq!(g.canvas.training_outcome_at, 2);

        // Commit choice zero against a real category-2 stack: +1 stat, -1 LP,
        // and `factor * tier == 2` items, then loop to script_scratch_ah.
        g.canvas.inventory[2][0][4] = 7;
        g.canvas.inventory[2][0][6] = 10;
        g.canvas.training_outcome_at = -1;
        g.canvas.training_stat_av = 4;
        g.canvas.training_cost_item_v = 7;
        g.canvas.training_item_factor_aq = 2;
        g.canvas.training_tier_ac = 1;
        g.canvas.training_option_count_m = 3;
        g.canvas.conversation_choice_index = 0;
        g.canvas.script_scratch_ah = 123;
        let stat_before = player_stat(&g, 4, true);
        let mut pc = 999;
        script_training_commit(&mut g, &mut pc, 10, 20, 30);
        assert_eq!(pc, 123);
        assert_eq!(player_stat(&g, 4, true), stat_before + 1);
        assert_eq!(g.canvas.player_state[19], 9);
        assert_eq!(g.canvas.inventory[2][0][6], 8);
        assert!(g.canvas.training_just_paid_w);
    }

    #[test]
    fn interaction_conversation_uses_the_target_descriptor_name() {
        // `start_conversation` with the interaction mode armed derives `n` from
        // entity_descriptor(World.entities[target])[0] rather than defaulting to 0.
        let mut g = Game::default();
        class_init_all(&mut g);
        setup_conversation_harness(&mut g);
        let mut descriptor = vec![0i32; 30];
        descriptor[0] = 321;
        g.canvas.npc_defs = vec![descriptor];
        let mut npc = vec![0i32; 32];
        npc[3] = 0x20;
        npc[11] = 0;
        g.canvas.npc_entities = vec![npc];
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        g.canvas.interaction_mode_b = 1;
        g.canvas.interaction_target_id = 0;
        g.canvas.conversation_name_id = -1;

        start_conversation(&mut g, 7, 471, None, &VirtualClock::new(0));

        assert_eq!(g.canvas.conversation_name_id, 321);
        assert_eq!(g.canvas.conversation_speaker, 7);
        assert!(g.canvas.in_conversation);
    }

    /// A creature row (category 6) with 32 columns, initialized alive and unlinked.
    fn creature_row() -> Vec<i32> {
        let mut r = vec![0i32; 32];
        r[12] = (100 & 0xFFFF) | (100 << 16); // alive
        r
    }

    #[test]
    fn interpreter_opcode_43_repositions_a_static_npc() {
        // Opcode 43 (`c.b(III)` = reposition_npc) moves NPC 0 to tile (3, 4). A
        // non-`0x20` (non-movable) row skips the patrol-path (`m81b`) tail, so the
        // observable move — the packed col 0 + the sub-tile centres cols 4/5 — lands.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        g.canvas.npc_entities = vec![creature_row()]; // row[3] = 0 (unlinked, not 0x20)
        run_one_script(&mut g, &[43, 0, 3, 4]);
        assert_eq!(
            g.canvas.npc_entities[0][0],
            (3 & 0xFFFF) | (4 << 16),
            "opcode 43 did not pack the new tile into col 0"
        );
        assert_eq!(
            g.canvas.npc_entities[0][4],
            3 * 4096 + 2048,
            "opcode 43 did not set the sub-tile x centre"
        );
        assert_eq!(
            g.canvas.npc_entities[0][5],
            4 * 4096 + 2048,
            "opcode 43 did not set the sub-tile y centre"
        );
    }

    #[test]
    fn interpreter_opcode_43_commits_an_empty_patrol_path_as_a_noop() {
        // A `0x20` movable actor's reposition now runs the ported `m81b`
        // (`commit_patrol_path`, increment 38-B). With a NULL/empty `f123b` row the
        // commit is a no-op, so opcode 43 COMPLETES — the observable move lands and the
        // patrol tail runs cleanly (no boundary).
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.entities = vec![EntityRef {
            src: EntitySource::Npc,
            row: 0,
        }];
        let mut row = creature_row();
        row[3] = 0x20; // movable actor
        g.canvas.npc_entities = vec![row];
        g.canvas.creature_aux = vec![Vec::new()]; // f123b[0] == null ⇒ commit is a no-op
        run_one_script(&mut g, &[43, 0, 3, 4]);
        assert_eq!(
            g.canvas.npc_entities[0][0],
            (3 & 0xFFFF) | (4 << 16),
            "opcode 43 (0x20 actor) did not pack the new tile into col 0"
        );
    }

    #[test]
    fn interpreter_opcode_44_copies_the_target_position() {
        // Opcode 44 moves entity (6,0) to the packed position of entity (6,1). An
        // unlinked mover just copies the `(short)`-narrowed target col 0.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.entities = vec![
            EntityRef {
                src: EntitySource::Npc,
                row: 0,
            },
            EntityRef {
                src: EntitySource::Npc,
                row: 1,
            },
        ];
        let mut target = creature_row();
        target[0] = (3 & 0xFFFF) | (4 << 16); // target at packed tile (3, 4)
        g.canvas.npc_entities = vec![creature_row(), target]; // mover 0 unlinked, target 1
        run_one_script(&mut g, &[44, 6, 0, 6, 1]);
        assert_eq!(
            g.canvas.npc_entities[0][0],
            (3 & 0xFFFF) | (4 << 16),
            "opcode 44 did not copy the target's packed position onto the mover"
        );
    }

    #[test]
    fn interpreter_map_teleport_arms_the_load_task_for_the_new_map() {
        // Opcode 45 (MAP TELEPORT): configure the destination map load over the ported
        // load path and arm the load task, then run off the end (retire the slot). The
        // observable campaign effect is that the pending map changed and the task armed.
        let mut g = Game::default();
        class_init_all(&mut g);
        alloc_core_arrays(&mut g);
        init_new_game_player(&mut g); // w[11] = 13 (start map), load task idle
        g.canvas.player_state[12] = 0x0032_0032; // alive (dispatch_trigger's guard)
        assert!(
            !g.canvas.load_task_active,
            "load task idle before the teleport"
        );
        // [45, map=7 (short), spawnX=4 (byte), spawnY=5 (byte)]
        run_one_script(&mut g, &[45, 0, 7, 4, 5]);
        assert!(
            g.canvas.load_task_active,
            "opcode 45 did not arm the load task"
        );
        assert_eq!(
            g.level_load_task.map_id, 7,
            "the pending map did not change to 7"
        );
        assert_eq!(g.level_load_task.spawn_x, 4, "spawn X not configured");
        assert_eq!(g.level_load_task.spawn_y, 5, "spawn Y not configured");
        assert_eq!(
            g.canvas.active_scripts[0][0], 0,
            "the script slot retired (bl)"
        );
    }

    #[test]
    fn interpreter_facing_opcode_sets_w30_and_the_door_override() {
        // Opcode 46 sets the player facing NOW (w[30]) and the door-facing override
        // (a.e) the next map's spawn consumes — one owner, verified by teleport_player.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.canvas.player_state = vec![0i32; 55];
        assert_eq!(g.world.door_facing, -1, "a.e starts at the -1 sentinel");
        run_one_script(&mut g, &[46, 6]); // face 6
        assert_eq!(g.canvas.player_state[30], 6, "opcode 46 set w[30]");
        assert_eq!(
            g.world.door_facing, 6,
            "opcode 46 set the a.e door override"
        );
        // The one reader is `teleport_player` (`c.m71f`, the next map's player spawn):
        // `if (a.e >= 0) { w[30] = a.e; a.e = -1; }` — exercised on the build path
        // (world.rs), so the override is not a write-only mirror (R4).
    }

    #[test]
    fn interpreter_reward_and_debit_apply_over_the_one_player_owner() {
        // Opcodes 64/65 grant/debit a player stat over the single `player_state` owner
        // (the ported apply_stat_delta). Selector 21 = gold (w[46]).
        let mut g = Game::default();
        new_game_char(&mut g); // w[46] = 50 gold
        let gold0 = g.canvas.player_state[46];
        run_one_script(&mut g, &[64, 21, 0, 10]); // reward +10 gold
        let gold1 = g.canvas.player_state[46];
        assert!(
            gold1 > gold0,
            "opcode 64 did not raise gold over the one owner: {gold0} -> {gold1}"
        );
        // R3: opcode 65 with the same selector/magnitude moves it the other way.
        run_one_script(&mut g, &[65, 21, 0, 10]); // debit 10 gold
        assert!(
            g.canvas.player_state[46] < gold1,
            "opcode 65 did not debit gold: {gold1} -> {}",
            g.canvas.player_state[46]
        );
    }

    #[test]
    fn interpreter_quest_table_start_and_complete_over_the_one_owner() {
        // Opcodes 80/81 write the ONE quest-table owner (`c.s:[[I`, R6). 80 starts an
        // objective (status low-short = 1, current value, span); 81 completes it (= 2).
        let mut g = Game::default();
        new_game_char(&mut g); // allocates quest_table 19x4
        assert_eq!(
            g.canvas.quest_table[3][0] & 0xFFFF,
            0,
            "quest 3 starts with no status"
        );
        // Opcode 80: quest idx 3, value n5=2 (i24), max n6=8 (i24), objective id n7=9.
        let mut s80: Vec<i8> = vec![80, 3];
        s80.extend_from_slice(&[0, 0, 2]); // n5 i24 = 2
        s80.extend_from_slice(&[0, 0, 8]); // n6 i24 = 8
        s80.push(9); // n7 = objective id
        run_one_script(&mut g, &s80);
        assert_eq!(
            g.canvas.quest_table[3][1], 2,
            "opcode 80 set the current value"
        );
        assert_eq!(
            g.canvas.quest_table[3][2], 6,
            "opcode 80 set the span (8-2)"
        );
        assert_eq!(
            g.canvas.quest_table[3][0] & 0xFFFF,
            1,
            "opcode 80 flagged the objective active"
        );
        assert_eq!(
            ishr(g.canvas.quest_table[3][0] & (0xFFFF_0000u32 as i32), 16) as i16 as i32,
            9,
            "opcode 80 stamped the objective id"
        );
        // Opcode 81: complete quest idx 3 (n4 = ONE byte, n5 = 8 as i24 — the real
        // byte+i24 encoding from the bytecode's case-81 decode; crosswalk finding
        // G-4 caught this test previously encoding n4 as a short). Status -> 2.
        run_one_script(&mut g, &[81, 3, 0, 0, 8]);
        assert_eq!(
            g.canvas.quest_table[3][0] & 0xFFFF,
            2,
            "opcode 81 marked the objective done"
        );
    }

    /// A fresh new-game character (`alloc_core_arrays` + `init_new_game_player`): the
    /// player record and the -1-cleared six-category inventory over the one owner.
    fn new_game_char(g: &mut Game) {
        class_init_all(g);
        alloc_core_arrays(g); // c.z()
        init_new_game_player(g); // c.l()
    }

    #[test]
    fn script_item_query_and_take_over_the_one_inventory_owner() {
        // Batch A (inc-30): the inventory-query/take opcodes read and WRITE the single
        // inventory owner (`c.a:[[[I`), no mirror. Give a stackable item (category 2)
        // directly into the item table, then query and take it via the ported opcodes.
        let mut g = Game::default();
        new_game_char(&mut g);
        // A stack of 5 of item id 7 in category 2, slot 0 (col 4 = id, col 6 = count).
        g.canvas.inventory[2][0][4] = 7;
        g.canvas.inventory[2][0][6] = 5;

        // Opcode 68: push whether item_count(cat 2, id 7) >= threshold. 5 >= 3 -> 1.
        run_one_script(&mut g, &[68, 2, 7, 3]);
        assert_eq!(
            g.canvas.active_scripts[0][16], 1,
            "opcode 68 pushed 1 (held 5 >= 3)"
        );
        // R3 control: 5 >= 9 is false -> push 0. The threshold is load-bearing.
        run_one_script(&mut g, &[68, 2, 7, 9]);
        assert_eq!(
            g.canvas.active_scripts[0][16], 0,
            "opcode 68 pushed 0 (held 5 < 9)"
        );

        // Opcode 69: take 2 of item 7 (category 2). A partial take of a stack decrements
        // the count IN PLACE over the one owner: 5 -> 3.
        run_one_script(&mut g, &[69, 2, 7, 2]);
        assert_eq!(
            g.canvas.inventory[2][0][6], 3,
            "opcode 69 decremented the stack over the one owner (5 - 2 = 3)"
        );
        // The HUD/screen would read the SAME owner: item_count now reports 3.
        assert_eq!(
            item_count(&g, 2, 7),
            3,
            "the one-owner count reflects the take"
        );
    }

    #[test]
    fn script_take_full_stack_vacates_the_slot_over_the_one_owner() {
        // The partial-take decrement is ported; an EXACT take (count == amount) drops the
        // whole slot through the deep `remove_item_slot` (`c.a:(IIIZZ)`) on its PURE-removal
        // path (`bl = true` from `take_item`: no world materialize/spawn — only the
        // unequip + quickslot-clear + slot-vacate run). The slot leaves the one owner.
        let mut g = Game::default();
        new_game_char(&mut g);
        g.canvas.inventory[2][0][4] = 7;
        g.canvas.inventory[2][0][6] = 2;
        run_one_script(&mut g, &[69, 2, 7, 2]); // count 2 == amount 2 -> exact take
        assert_eq!(
            g.canvas.inventory[2][0][4], -1,
            "the exact take did not vacate the slot (col-4) over the one owner"
        );
        assert_eq!(
            item_count(&g, 2, 7),
            0,
            "the one-owner count still reports the vacated item"
        );
    }

    #[test]
    fn category_three_pure_removal_preserves_retail_equip_slots() {
        let mut g = Game::default();
        new_game_char(&mut g);
        g.canvas.inventory[3][0][4] = 7;
        g.canvas.player_state[43] = 0xFFFF_0000u32 as i32; // low slot 0, high slot -1
        g.canvas.player_state[44] = 0;

        let w43 = g.canvas.player_state[43];
        let w44 = g.canvas.player_state[44];
        assert_eq!(remove_item_slot(&mut g, 3, 0, 1, true, false), -1);

        assert_eq!(g.canvas.inventory[3][0][4], -1, "the item is vacated");
        assert_eq!(
            g.canvas.player_state[43], w43,
            "retail skips category-3 equip cleanup when bl=true"
        );
        assert_eq!(
            g.canvas.player_state[44], w44,
            "the standalone category-3 slot must also remain untouched"
        );
    }

    #[test]
    fn script_equip_checks_and_player_stat_read_player_state() {
        // Opcodes 70/71 push whether the weapon (w[42]) / off-hand (w[41]) slot is
        // equipped; opcode 72 reads a player stat (selector 21 = gold, w[46]). All over
        // the single player-record owner.
        let mut g = Game::default();
        new_game_char(&mut g);
        // init_new_game_player left w[41] = w[42] = -1 (unequipped) and w[46] = 50 (gold).
        run_one_script(&mut g, &[70]);
        assert_eq!(
            g.canvas.active_scripts[0][16], 0,
            "opcode 70: no weapon -> 0"
        );
        run_one_script(&mut g, &[71]);
        assert_eq!(
            g.canvas.active_scripts[0][16], 0,
            "opcode 71: no off-hand -> 0"
        );
        run_one_script(&mut g, &[72, 21]); // player_stat(21) = w[46]
        assert_eq!(
            g.canvas.active_scripts[0][16], 50,
            "opcode 72: gold stat = w[46] = 50"
        );

        // Equip a weapon and change the gold; the reads follow the one owner.
        g.canvas.player_state[42] = 5;
        g.canvas.player_state[46] = 99;
        run_one_script(&mut g, &[70]);
        assert_eq!(
            g.canvas.active_scripts[0][16], 1,
            "opcode 70: weapon equipped -> 1"
        );
        run_one_script(&mut g, &[72, 21]);
        assert_eq!(g.canvas.active_scripts[0][16], 99, "opcode 72: gold now 99");
    }

    #[test]
    fn update_camera_follows_the_player_and_tracks_movement() {
        // Hermetic camera-follow (inc-25): the target centres on the player and the
        // live camera eases toward it, clamped to the map. A large map so the clamp
        // does not force-centre.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.tile_w = 16; // a.i
        g.world.tile_h = 16; // a.p
        g.world.dim0 = 100; // a.r
        g.world.dim1 = 100; // a.F
        g.canvas.screen_width = 176; // aC
        g.canvas.screen_height = 208; // l
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = 13; // in a level (w[11] != 0)
        g.canvas.combat_target = -1; // ae: no lock
        g.canvas.player_state[30] = 2; // facing down
        g.canvas.player_state[4] = 40 << 12; // deep in the map (tile<<12)
        g.canvas.player_state[5] = 40 << 12;
        g.canvas.camera_x = 0;
        g.canvas.camera_y = 0;

        update_camera(&mut g);
        // f168F = ((w[4]*a.i)>>12) - (aC>>1) = 640 - 88 = 552.
        assert_eq!(
            g.canvas.camera_target_x,
            (((40i32 << 12) * 16) >> 12) - (176 >> 1)
        );
        // The live camera eases toward the target (was 0), so it advances.
        assert!(
            g.canvas.camera_x > 0 && g.canvas.camera_y > 0,
            "the camera eases toward the player: ({}, {})",
            g.canvas.camera_x,
            g.canvas.camera_y
        );

        // R3: move the player right and the target tracks it.
        let target_before = g.canvas.camera_target_x;
        g.canvas.player_state[4] = 60 << 12;
        update_camera(&mut g);
        assert!(
            g.canvas.camera_target_x > target_before,
            "the camera target tracks the moving player"
        );
    }

    #[test]
    fn update_camera_centres_a_sub_screen_map() {
        // A map narrower/shorter than the screen is force-centred (the clamp's last
        // two arms), independent of where the player stands.
        let mut g = Game::default();
        class_init_all(&mut g);
        g.world.tile_w = 16;
        g.world.tile_h = 16;
        g.world.dim0 = 4; // 4*16 = 64 < 176 ⇒ centre x
        g.world.dim1 = 4; // (4+6)*16 = 160 < 208 ⇒ centre y
        g.canvas.screen_width = 176;
        g.canvas.screen_height = 208;
        g.canvas.player_state = vec![0i32; 55];
        g.canvas.player_state[11] = 13;
        g.canvas.combat_target = -1;
        g.canvas.player_state[4] = 3 << 12;
        g.canvas.player_state[5] = 3 << 12;

        update_camera(&mut g);
        // f166q = (a.r*a.i >> 1) - (aC >> 1) = 32 - 88 = -56.
        assert_eq!(g.canvas.camera_x, ((4 * 16) >> 1) - (176 >> 1));
        assert_eq!(g.canvas.camera_y, ((4 * 16) >> 1) - (208 >> 1));
    }

    // ---- the New-Game character reset (c.z / c.l), increment 24 ----

    #[test]
    fn new_game_reset_builds_the_start_character() {
        let mut g = Game::default();
        class_init_all(&mut g);
        alloc_core_arrays(&mut g); // c.z()
        init_new_game_player(&mut g); // c.l()

        assert_eq!(g.canvas.player_state.len(), 55);
        assert_eq!(g.canvas.player_state[11], 13, "start map 13");
        assert_eq!(g.canvas.player_state[12], 0x0032_0032, "starting HP");
        assert!(
            (g.canvas.player_state[12] & 0xFFFF) as i16 as i32 > 0,
            "the HP low short is positive, so load_map's guard proceeds"
        );
        assert_eq!(g.canvas.player_state[4], 2048, "start x");
        assert_eq!(g.canvas.player_state[5], 2048, "start y");
        assert_eq!(g.canvas.player_state[18], 1, "level 1");
        assert_eq!(g.canvas.player_state[41], -1, "empty equipment slot");

        // Six inventory categories, per-category slot widths [9,9,7,8,6,6], all -1.
        assert_eq!(g.canvas.inventory.len(), 6);
        let widths: Vec<usize> = g.canvas.inventory.iter().map(|c| c[0].len()).collect();
        assert_eq!(widths, vec![9, 9, 7, 8, 6, 6]);
        assert!(g
            .canvas
            .inventory
            .iter()
            .all(|c| c.iter().all(|r| r.iter().all(|&s| s == -1))));

        // The per-level bitmask tables are nulled (reallocated on map load).
        assert!(g.canvas.enemies_killed_mask.is_empty());
        assert!(g.canvas.level_bitmask_k.is_empty());
    }
}
