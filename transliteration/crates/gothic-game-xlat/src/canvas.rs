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
//! * **state 5** (`HG.set_menu_state(0)` + `c.load_sprite_frame(159)`) still
//!   reaches later-increment subsystems (the menu-string builder `HG.m24a` and
//!   the sprite atlas), so it stays a recorded boundary (D17). The tested load
//!   path (states 3/6) never dispatches, so a full `b.run` still runs end-to-end.
//!
//! It also retires the `boot_engine` stub (`c.i:(I)V`): its language/version-string
//! prefix is transliterated here, with `HG.g()` onward (menu setup + engine build)
//! a recorded boundary.
//!
//! `set_state`/`enter_state` take a `&dyn Clock`: state 2's `request_sound`
//! reaches `System.currentTimeMillis()` (D9), the same host clock `b.run`/`d.run`
//! already thread. Both have an EMPTY numeric shape (R8) — pure control flow and
//! array stores; `load_master_data` is `[iinc×4]` (loop counters only).

use gothic_jvm::{ishr, Clock, JavaError};

use crate::game::Game;
use crate::jio::ByteSource;

macro_rules! boundary {
    ($name:literal) => {
        unimplemented!(concat!(
            "boundary: ",
            $name,
            " — reaches the c simulation / sprite atlas (a later increment)"
        ))
    };
}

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
            load_sprite_frame(g, 159); // c.l(159) — sprite-atlas boundary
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
/// The linear prefix is transliterated (every leaf is an already-ported HG
/// primitive). Increment 5 ports the tail's menu setup + save-times too:
/// `HG.g()` (`load_promo_url` — the `/mi` promo string + the `insert_menu_row` /
/// `find_menu_row_by_arg0` main-menu patch) and `c.ac()` (`load_save_times`). Only
/// the switch **case 1** engine build remains a boundary (`c.S()` first, reaching
/// the `c` simulation; `c.s()` / ported `init_audio` / `load_sprite_frame(159)`
/// follow behind it). Off the tested load path (`deferred_op = -1`).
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
        // S(); s(); HG.l(); l(159); — the engine build. S() (the renderer/world
        // init) is first and reaches the c simulation: recorded boundary. (init_audio
        // HG.l() is ported; load_sprite_frame l(159) is a boundary — both behind S.)
        engine_build(g);
    }
}

/// `c.S:()V` — `engine_build` (boundary). The boot engine-build op: initialise the
/// renderer/world/camera state (reaching the `c` simulation), then `c.s()`,
/// `init_audio` (`HG.l()`, ported), and `load_sprite_frame(159)`. Reached only by
/// `boot_engine`'s op-1 case; a recorded boundary (a later engine/render increment).
pub fn engine_build(_g: &mut Game) -> ! {
    boundary!("c.boot_engine case 1: engine build S()/s() + init_audio + load_sprite_frame(159)")
}

/// `c.l:(I)Z` (jadx `l` -> `m85c(i2, 0)`) — `load_sprite_frame` (boundary). Decode
/// sprite `i2`'s frame image(s) from the atlas: `Image.createImage`, the `.off`
/// offset table, and per-frame region math into `sprite_frames`. This is the
/// sprite-atlas / pixel-decode subsystem — a recorded rendering boundary deferred
/// to a render increment. Returns whether the frame is now loaded.
pub fn load_sprite_frame(_g: &mut Game, _i2: i32) -> bool {
    boundary!("c.load_sprite_frame: sprite-atlas / pixel decode (Image.createImage, .off)")
}

/// `HG.f1a/f2a/f3a/f4a = null` — drop the four serialization stream handles
/// (`ByteArrayOutputStream`, `DataOutputStream`, `ByteArrayInputStream`,
/// `DataInputStream`) shared by save/load. `load_save_times` nulls them on both
/// the success tail and the catch of each slot read (R4: one owner per handle).
fn clear_serialization_streams(g: &mut Game) {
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

/// `c.run:()V` (one iteration) — the main-loop tick body. Each frame the `c` thread
/// runs `process_input_actions` (`Y`, the input controller — which sets the
/// movement-intent flags in its world case-6 arm), then, when not paused,
/// `update_by_state` (`ag`, the state update — whose case 6 consumes those flags via
/// the player-movement sim). The `c.run` loop's tail (`HG.f22b` deferred-sound flush,
/// `repaint`/`serviceRepaints`, and the 110 ms frame pacing) is a host/render
/// concern — a recorded boundary, exactly the `d.run` sleep-is-a-host-capability
/// pattern. Split into a single tick (like `d.run` ⇒ `run_tick`) so the frame is
/// testable; the infinite `while (k)` loop wrapper is a later increment.
///
/// This is the frame that connects the input producer (`process_input_actions`)
/// to the movement consumer (`update_by_state` → `world_step` → `player_move_tick`).
pub fn main_loop_tick(g: &mut Game) {
    crate::input::process_input_actions(g); // Y()
    if !g.canvas.paused {
        update_by_state(g); // ag()
    }
    main_loop_tick_tail(g); // HG.f22b flush + repaint + timing — host/render boundary
}

/// The `c.run` tick tail: the deferred-sound flush + repaint + frame pacing. Host /
/// render concerns (`repaint` is a host capability like `d.run`'s `sleep`).
fn main_loop_tick_tail(_g: &mut Game) {
    boundary!(
        "c.run tick tail: HG.f22b deferred-sound flush + repaint/serviceRepaints + 110ms pacing (host)"
    )
}

/// `c.ag:()V` — `update_by_state`. The run-loop state-update step. Dispatches on
/// `game_state`: states 3/5 (and any other) are no-ops (Java `case 3: case 5:
/// default: return`); the boot/intro slide-shows (1/2) and app-exit (4) reach deep
/// host/boot sim and are recorded boundaries; **state 6 is the in-world step**
/// ([`world_step`]).
pub fn update_by_state(g: &mut Game) {
    match g.canvas.game_state {
        1 => boundary!("ag case 1: boot slide-show (createImage /s0N.png; spawn the b.run thread)"),
        2 => boundary!("ag case 2: intro slide-show (createImage /sNN.png)"),
        4 => boundary!("ag case 4: destroyApp (app exit)"),
        6 => world_step(g),
        _ => {} // cases 3/5/default: return (no-op)
    }
}

/// `c.ag` case 6 — the in-world per-frame step, under the HUD/menu guard
/// (`!hud_overlay_active || current_menu_id > 17`). Runs, in order: `L()` (a
/// boundary), the AI sim `w()` (`update_npcs`, the ~6k-line switch — a boundary,
/// gated by no active message box / conversation), **`Z()` =
/// [`crate::world::player_move_tick`]** (ported), then `k()/x()/i()/p()` (render/hud
/// builders — a boundary). The pre-`Z` `L`/`w` boundaries mean the full case-6 frame
/// is wired but not yet runtime-live (the headline test drives `player_move_tick`
/// directly, as inc-10/11 drove the world build); the call here is the movement
/// consumer's production caller.
fn world_step(g: &mut Game) {
    if !g.shell.hud_overlay_active || g.shell.current_menu_id > 17 {
        world_step_pre_update(g); // L()
        if !g.canvas.in_message_box && !g.canvas.in_conversation {
            world_step_update_npcs(g); // w()
        }
        crate::world::player_move_tick(g); // Z()
        world_step_render_builders(g); // k(); x(); i(); p();
    }
}

/// `c.L:()V` — the pre-step world update run before the movement sim in case 6.
/// Deep `c` sim — a recorded boundary. (A `()` return, not `-> !`, so the following
/// `player_move_tick` call stays statically reachable.)
fn world_step_pre_update(_g: &mut Game) {
    boundary!("ag case 6: L() pre-step world update (deep c sim)")
}

/// `c.w:()V` — `update_npcs`, the per-frame AI/NPC simulation. Increment 13 ported
/// its iteration + guard skeleton and one behavior slice (the per-entity AI timer
/// advance); the deep flag-gated behavior tree is a counted boundary. See
/// [`crate::npc::update_npcs`]. This is the AI sim's production caller (the run-loop
/// frame), so the ported slice is statically reachable from `world_step`.
fn world_step_update_npcs(g: &mut Game) {
    // Java `void`; the returned per-tick stats are a test-only decomposition.
    let _ = crate::npc::update_npcs(g);
}

/// `c.k()/x()/i()/p()` — the post-step render/hud builders. Deep `c` sim / render —
/// a recorded boundary.
fn world_step_render_builders(_g: &mut Game) {
    boundary!("ag case 6 tail: k()/x()/i()/p() render+hud builders (deep c sim)")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use gothic_jvm::VirtualClock;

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
        g.canvas.splash_image = Some(crate::game::Unmodeled);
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
    #[should_panic(expected = "boundary")]
    fn enter_state_5_builds_the_menu_then_reaches_the_sprite_boundary() {
        // State 5 now RUNS set_menu_state(0) (building the menu model) and only
        // then reaches load_sprite_frame(159) — the sprite-atlas boundary. The
        // "boundary" panic proves the menu build itself did NOT panic.
        let mut g = Game::default();
        class_init_all(&mut g);
        setup_bare_menu0(&mut g);
        let clock = VirtualClock::new(0);
        set_state(&mut g, 5, &clock);
    }

    #[test]
    #[should_panic(expected = "boundary")]
    fn boot_engine_runs_its_prefix_then_reaches_the_menu_boundary() {
        // The deferred boot op: the language/version-string prefix (all ported HG
        // leaves) runs, then HG.g() enters the menu subsystem — a recorded
        // boundary. `expected = "boundary"` also proves the prefix itself does NOT
        // panic on a bare game (any earlier panic would carry a different message).
        let mut g = Game::default();
        class_init_all(&mut g);
        boot_engine(&mut g, 1);
    }
}
