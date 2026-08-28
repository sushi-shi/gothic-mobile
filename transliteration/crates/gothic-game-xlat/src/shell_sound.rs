//! `HG` MMAPI sound engine — the priority-arbitrated, single-channel audio the
//! shell drives through `javax.microedition.media.Player`.
//!
//! Implementation #1: strict transliteration. Provably the same program as the
//! recovered Java, NOT idiomatic Rust — do not refactor (docs/TRANSLITERATION.md).
//! Source: class `HG` (GameShell), the sound methods (jadx names in parentheses).
//! The MMAPI `Player` is modeled as STATE in `gothic-me` (R9): the state machine
//! lives there and every device-visible transition (`start`/`stop`/
//! `setMediaTime`) is recorded as a host operation; this module never synthesizes
//! audio. `System.currentTimeMillis()` routes through an injected
//! [`gothic_jvm::Clock`] (D9); the collapsed `d` ticker thread is a host concern
//! (D6/D7).
//!
//! **Single-channel semantics (what the bytecode actually does):** a play request
//! is priority-arbitrated. `start_sound` finds the highest priority among the
//! currently-*playing* channels; the requested sound starts only if it beats that
//! (`>=` when `sound_priority_ties_win`, else `>`). When it wins it first
//! `stop_lower_priority_sounds` (and, if a player is not ready, `stop_all_sounds`)
//! — so at most one sound plays. A request that does NOT beat the incumbent is
//! **ignored** (the incumbent keeps playing). Rewind is `setMediaTime(0)` before
//! and/or after `start()` per the `rewind_before/after_start` flags — buffer
//! replacement on one channel, never a second stream (R9).
//!
//! Numeric shapes (R8) are noted per method against `_reference/numeric-shapes.json`.

use crate::background_ticker::{enqueue_command, stop_track};
use crate::game::Game;
use crate::shell_random::random_below;
use gothic_jvm::{ishr, java_div, Clock};
use gothic_me::media::PlayerId;

/// Read one cell of the sound bank (`f12b[row][col]`). Panics (faithfully, as
/// Java would `NullPointerException`) if `build_sound_bank` has not run.
#[inline]
fn bank(g: &Game, row: i32, col: usize) -> i32 {
    g.shell.sound_bank.as_ref().expect("sound_bank built")[row as usize][col]
}

/// The audio file path for a file number + category, matching the Java
/// `"/" + (n<10 ? "0" : "") + n + AUDIO_EXTENSIONS[category]`.
fn audio_path(g: &Game, file_number: i32, category: i32) -> String {
    let ext = &g.shell.audio_extensions[category as usize];
    if file_number < 10 {
        format!("/0{file_number}{ext}")
    } else {
        format!("/{file_number}{ext}")
    }
}

/// `HG.h:()V` (jadx `h()`) — `build_sound_bank`. Hard-codes the 34-row sound
/// table, keeps only the rows whose audio file exists, and stores them in
/// `sound_bank`. Shape `[iinc, iinc, iinc, iinc]` (two counted loops, two
/// static-int post-increments compile to `iinc` on the locals).
pub fn build_sound_bank(g: &mut Game) {
    // int[][] {logicalId, fileNumber, category, priority, flags, group, chainNext, durationMs}
    let table: Vec<Vec<i32>> = vec![
        vec![0, 0, 0, 0, 4, -1, 1, 19814],
        vec![1, 1, 0, 0, 8, -1, -1, 48410],
        vec![2, 2, 0, 0, 8, -1, -1, 66431],
        vec![3, 3, 0, 0, 8, -1, -1, 145382],
        vec![4, 4, 0, 0, 8, -1, -1, 99005],
        vec![5, 5, 0, 0, 8, -1, -1, 37399],
        vec![6, 6, 0, 0, 8, -1, -1, 58859],
        vec![7, 10, 0, 6, 4, -1, -1, 2116],
        vec![8, 11, 0, 6, 4, -1, -1, 3749],
        vec![9, 20, 0, 0, 4, -1, -1, 906],
        vec![10, 21, 0, 0, 4, -1, -1, 699],
        vec![11, 22, 0, 0, 4, -1, -1, 1247],
        vec![12, 23, 0, 0, 4, -1, -1, 1247],
        vec![13, 24, 0, 0, 4, -1, -1, 1871],
        vec![14, 25, 0, 0, 4, -1, -1, 1410],
        vec![15, 26, 0, 0, 4, -1, -1, 2139],
        vec![16, 27, 0, 0, 4, -1, -1, 1410],
        vec![17, 28, 0, 0, 4, -1, -1, 2139],
        vec![18, 30, 0, 0, 4, -1, -1, 1087],
        vec![19, 31, 0, 0, 4, -1, -1, 518],
        vec![20, 32, 0, 0, 4, -1, -1, 1087],
        vec![21, 33, 0, 0, 4, -1, -1, 647],
        vec![22, 34, 0, 1, 4, -1, -1, 831],
        vec![23, 35, 0, 5, 4, -1, -1, 1088],
        vec![24, 35, 0, 5, 4, -1, -1, 1088],
        vec![25, 35, 0, 5, 4, -1, -1, 1088],
        vec![26, 35, 0, 5, 4, -1, -1, 1088],
        vec![27, 35, 0, 5, 4, -1, -1, 1088],
        vec![28, 35, 0, 5, 4, -1, -1, 1088],
        vec![29, 35, 0, 5, 4, -1, -1, 1088],
        vec![30, 43, 0, 9, 4, -1, -1, 4747],
        vec![31, 50, 0, 0, 4, -1, -1, 704],
        vec![32, 51, 0, 0, 4, -1, -1, 862],
        vec![33, 52, 0, 0, 4, -1, -1, 702],
    ];
    let mut count = 0i32; // i2
    let mut keep = vec![0i32; table.len()]; // iArr2
    for i3 in 0..table.len() {
        let file = table[i3][1];
        let cat = table[i3][2];
        let path = audio_path(g, file, cat);
        if g.shell.resources.contains_key(&path) {
            keep[i3] = 1;
            count = count.wrapping_add(1);
        } else {
            keep[i3] = 0;
        }
    }
    let mut out: Vec<Vec<i32>> = vec![vec![0i32; 8]; count as usize]; // new int[i2][8]
    let mut i4 = 0usize;
    for i5 in 0..table.len() {
        if keep[i5] == 1 {
            out[i4] = table[i5].clone(); // System.arraycopy(...,8)
            i4 = i4.wrapping_add(1);
        }
    }
    g.shell.sound_bank = Some(out);
}

/// `HG.l:()V` (jadx `l()`) — `init_audio`. Build the bank, allocate the
/// per-channel arrays, preload the flagged players, mark the ticker to run, and
/// set `audio_ready`. Shape
/// `[iinc, ishr, iand, ishr, iand, imul, idiv, iadd, iinc]`.
pub fn init_audio(g: &mut Game) {
    build_sound_bank(g); // h()
    let u = g.shell.sound_bank.as_ref().unwrap().len() as i32; // u = f12b.length
    g.shell.sound_channel_count = u;
    if g.shell.sound_players.is_empty() {
        // f13a == null
        g.shell.sound_players = vec![None; u as usize];
        g.shell.sound_channels = vec![vec![0i32; 4]; u as usize];
        g.shell.sound_channel_state = vec![0i8; u as usize];
        g.shell.sound_resume_id = vec![0i32; u as usize];
        g.shell.sound_expiry_ms = vec![0i64; u as usize];
    }
    for i2 in 0..u as usize {
        g.shell.sound_channels[i2][0] = -1;
        g.shell.sound_channels[i2][1] = -1;
        g.shell.sound_channels[i2][2] = -1;
        g.shell.sound_channel_state[i2] = -1;
        g.shell.sound_resume_id[i2] = -1;
        g.shell.sound_expiry_ms[i2] = -1;
        g.shell.sound_players[i2] = None;
    }
    // System.gc();  — no-op (D7).
    let mut z2 = false;
    for i3 in 0..u {
        let i4 = bank(g, i3, 4); // flags
        let z3 = (ishr(i4, 2) & 1) == 1; // (i4>>2)&1  — preload-group flag
        if (ishr(i4, 0) & 1) == 1 && g.shell.sound_players[i3 as usize].is_none() {
            allocate_audio_player(g, i3); // r(i3)
        }
        if z3 || g.shell.in_game {
            z2 = true;
        }
        // b.PROGRESS_PERCENT = ((25 * i3) / u) + 75;
        g.level_load_task.progress_percent = java_div(25i32.wrapping_mul(i3), u)
            .expect("u>0 inside 0..u")
            .wrapping_add(75);
    }
    if z2 && !g.shell.ticker_thread_started {
        // f20a = new d(); f20a.start();  — the ticker thread is a host concern (D7).
        g.shell.ticker_thread_started = true;
    }
    g.shell.audio_ready = true; // f = true
}

/// `HG.r:(I)V` (jadx `r()`) — `allocate_audio_player`. Reuse an existing player
/// for the same file if one is allocated, else `Manager.createPlayer` +
/// `realize()` + `prefetch()` (+ `addPlayerListener` when not in-game); records
/// the channel and retries up to twice on failure. Shape `[iinc, iinc, iadd]`
/// (two counted loops; `w++` on the static is `iadd`).
pub fn allocate_audio_player(g: &mut Game, i2: i32) {
    if i2 < 0 {
        return;
    }
    let u = g.shell.sound_channel_count;
    let i3 = bank(g, i2, 0); // logicalId
    let i4 = bank(g, i2, 1); // fileNumber
    let i5 = bank(g, i2, 2); // category
    let mut z2 = g.shell.sound_channels[i2 as usize][1] == -1;
    if z2 {
        for i6 in 0..u {
            if g.shell.sound_channels[i6 as usize][1] == i4 {
                z2 = false;
                let reused = g.shell.sound_channels[i6 as usize][1];
                g.shell.sound_channels[i2 as usize][0] = i3;
                g.shell.sound_channels[i2 as usize][1] = reused;
                g.shell.sound_channels[i2 as usize][2] = i6;
                break;
            }
        }
    }
    if z2 {
        let path = audio_path(g, i4, i5);
        let mime = g.shell.audio_mime_types[i5 as usize].clone();
        // try { read bytes; wrap in ByteArrayInputStream } catch {}
        // The bytes are the host's to decode (R9); we only need the resource to
        // exist for Manager.createPlayer to succeed (a missing file leaves the
        // stream null, so createPlayer NPEs and is swallowed → player stays null).
        let mut player: Option<PlayerId> = None;
        if g.shell.resources.contains_key(&path) {
            player = Some(g.shell.media.create_player(i4, &mime));
        }
        g.shell.sound_players[i2 as usize] = player; // f13a[i2] = createPlayer(...)
        if let Some(p) = player {
            // player = (Player) f13a[i2]; realize/prefetch/listener each guarded.
            let _ = g.shell.media.realize(p);
            let _ = g.shell.media.prefetch(p);
            if !g.shell.in_game {
                let _ = g.shell.media.add_player_listener(p);
            }
        }
        g.shell.sound_players[i2 as usize] = player; // f13a[i2] = player
        g.shell.sound_channels[i2 as usize][0] = i3;
        g.shell.sound_channels[i2 as usize][2] = i2;
        g.shell.sound_channels[i2 as usize][1] = i4;
    }
    // if (f13a[f14a[i2][2]] == null) { clear matching channels; retry <=2 }
    let resolved = g.shell.sound_channels[i2 as usize][2];
    if g.shell.sound_players[resolved as usize].is_none() {
        // `if (a[i7][1] != a[i2][1]) continue;` — the bytecode RE-READS a[i2][1]
        // every iteration (offsets 382-388), so once the loop clears row i2
        // itself the comparand becomes -1 and rows AFTER i2 keep their stale
        // file mapping (crosswalk finding G-10; hoisting the comparand cleared
        // them all). Faithfully self-limiting.
        for i7 in 0..u as usize {
            if g.shell.sound_channels[i7][1] == g.shell.sound_channels[i2 as usize][1] {
                g.shell.sound_channels[i7][2] = -1;
                g.shell.sound_channels[i7][1] = -1;
                g.shell.sound_channels[i7][0] = -1;
            }
        }
        g.shell.audio_alloc_retry = g.shell.audio_alloc_retry.wrapping_add(1); // w++
        if g.shell.audio_alloc_retry <= 2 {
            allocate_audio_player(g, i2); // r(i2)
        }
    }
}

/// `HG.l:(I)V` (jadx `l(int)`) — `start_sound`. Priority-arbitrated start (see
/// the module's single-channel note). Shape
/// `[iinc, iadd, i2l, ladd, ldiv, ladd]`.
pub fn start_sound(g: &mut Game, i2: i32, clock: &dyn Clock) {
    let mut player: Option<PlayerId> = None;
    let channel = channel_for_sound(g, i2); // iM14h
    let mut i4 = i32::MIN; // highest priority among playing channels
    if channel < 0 {
        return;
    }
    for i5 in 0..g.shell.sound_channel_count {
        if g.shell.sound_channel_state[i5 as usize] == 0 {
            let prio = bank(g, i5, 3);
            if i4 < prio {
                i4 = prio;
            }
        }
    }
    // z2: does the request beat the incumbent priority?
    let i6 = bank(g, channel, 3);
    let z2 = if g.shell.sound_priority_ties_win {
        i6 >= i4
    } else {
        i6 > i4
    };
    if !z2 {
        return;
    }
    stop_lower_priority_sounds(g, i2); // m10c(i2)
    let mut i7 = g.shell.sound_channels[channel as usize][2]; // playerIndex
    let mut z3 = false;
    while !z3 && g.shell.audio_ready_retry < 3 {
        if i7 < 0 {
            allocate_audio_player(g, channel); // r(iM14h)
            i7 = g.shell.sound_channels[channel as usize][2];
        }
        if i7 >= 0 && g.shell.sound_players[i7 as usize].is_some() {
            let p = g.shell.sound_players[i7 as usize].unwrap();
            player = Some(p);
            let st = g.shell.media.get_state(p).unwrap_or(0);
            z3 = if g.shell.audio_dealloc_mode {
                st == 200 || st == 300
            } else {
                st == 300
            };
            if !z3 {
                stop_all_sounds(g); // k()
            }
        }
        g.shell.audio_ready_retry = g.shell.audio_ready_retry.wrapping_add(1); // f23k++
    }
    g.shell.audio_ready_retry = 0; // f23k = 0
    if !z3 {
        return;
    }
    // Guarded region (try/catch): a device error here aborts the start; on the
    // clean path nothing throws, so the errors are ignored (`let _ =`).
    let p = match player {
        Some(p) => p,
        None => return,
    };
    let st = g.shell.media.get_state(p).unwrap_or(0);
    if st != 300 && st != 0 {
        let _ = g.shell.media.prefetch(p);
    }
    if g.shell.rewind_before_start {
        // o
        let _ = g.shell.media.set_media_time(p, 0);
    }
    let _ = g.shell.media.set_loop_count(p, 1);
    let _ = g.shell.media.start(p);
    g.shell.sound_channel_state[channel as usize] = 0; // playing
    if g.shell.rewind_after_start {
        // p
        let _ = g.shell.media.set_media_time(p, 0);
    }
    if g.shell.in_game {
        let i8 = bank(g, channel, 7); // durationMs
        let now = clock.current_time_millis();
        if i8 > 0 {
            g.shell.sound_expiry_ms[channel as usize] = now.wrapping_add(i8 as i64);
        } else {
            // Dead on the shipped bank (every durationMs > 0): getDuration()/1000.
            let dur = g.shell.media.get_duration(p).unwrap_or(-1);
            g.shell.sound_expiry_ms[channel as usize] = now.wrapping_add(dur.wrapping_div(1000));
        }
    }
}

/// `HG.t:(I)V` (jadx `t(int)`) — `stop_player`. Stop the channel's player and,
/// unless its keep flag (bit 1) is set, deallocate/close it and clear the
/// channel. Shape `[ishr, iand]` (the `(flags>>1)&1` keep test).
pub fn stop_player(g: &mut Game, i2: i32) {
    if i2 < 0 {
        return;
    }
    let channel = channel_for_sound(g, i2); // iM14h
    let i3 = g.shell.sound_channels[channel as usize][2]; // playerIndex
    if i3 < 0 {
        return;
    }
    let player = g.shell.sound_players[i3 as usize]; // (Player) f13a[i3]  (may be null)
    if let Some(p) = player {
        let st = g.shell.media.get_state(p).unwrap_or(0);
        if st != 0 {
            let _ = g.shell.media.stop(p);
        }
    }
    g.shell.sound_channel_state[channel as usize] = 1; // stopped
    if g.shell.audio_dealloc_mode {
        // f21a
        if let Some(p) = player {
            let st = g.shell.media.get_state(p).unwrap_or(0);
            if st != 0 {
                let _ = g.shell.media.deallocate(p);
            }
        }
    }
    if (ishr(bank(g, channel, 4), 1) & 1) != 1 {
        // not keep
        if let Some(p) = player {
            let st = g.shell.media.get_state(p).unwrap_or(0);
            if st == 300 {
                let _ = g.shell.media.deallocate(p);
            }
            let st2 = g.shell.media.get_state(p).unwrap_or(0);
            if st2 == 200 || st2 == 100 {
                let _ = g.shell.media.close(p);
            }
        }
        // NOTE: nulls f13a[iM14h] (the channel), not f13a[i3] (the player slot) —
        // faithful; on a shared player i3 may differ from the channel.
        g.shell.sound_players[channel as usize] = None;
        g.shell.sound_channels[channel as usize][0] = -1;
        g.shell.sound_channels[channel as usize][1] = -1;
        g.shell.sound_channels[channel as usize][2] = -1;
        g.shell.sound_channel_state[channel as usize] = -1;
    }
}

/// `HG.s:(I)V` (jadx `s(int)`) — `stop_sound`. Route a stop through the ticker
/// (async flag bit 2, or in-game) or directly via `stop_player`. Shape
/// `[ishr, iand]`.
pub fn stop_sound(g: &mut Game, i2: i32) {
    if i2 < 0 {
        return;
    }
    let channel = channel_for_sound(g, i2);
    if (ishr(bank(g, channel, 4), 2) & 1) == 1 || g.shell.in_game {
        stop_track(g, i2); // d.b(i2)
    } else {
        stop_player(g, i2); // t(i2)
    }
}

/// `HG.k:()V` (jadx `k()`) — `stop_all_sounds`. Stop every channel's logical id.
/// Shape `[iinc]`.
pub fn stop_all_sounds(g: &mut Game) {
    for i2 in 0..g.shell.sound_channel_count {
        let id = g.shell.sound_channels[i2 as usize][0];
        stop_sound(g, id); // s(f14a[i2][0])
    }
}

/// `HG.c:(I)V` (jadx `m10c`) — `stop_lower_priority_sounds`. Stop each channel
/// whose priority is below the requested sound's (per the tie flag), subject to
/// the music-context matching rule (flags bits 3/4). Shape
/// `[ishr, iand, ishr, iand, ishr, iand, iinc]`.
pub fn stop_lower_priority_sounds(g: &mut Game, i2: i32) {
    let channel = channel_for_sound(g, i2);
    if channel < 0 {
        return;
    }
    let i3 = bank(g, channel, 3); // priority
    let z2 = (ishr(bank(g, channel, 4), 3) & 1) == 1; // requested is music-context
    for i4 in 0..g.shell.sound_channel_count {
        let mut z3 = if g.shell.sound_priority_ties_win {
            bank(g, i4, 3) <= i3
        } else {
            bank(g, i4, 3) < i3
        };
        let st = g.shell.sound_channel_state[i4 as usize];
        if st != 0 && st != 4 {
            z3 = false;
        }
        if st == 2 {
            z3 = true;
        }
        if !z3 {
            continue;
        }
        let i5 = g.shell.sound_channels[i4 as usize][0]; // logicalId
        let i6 = bank(g, i4, 4); // flags
        let z4 = (ishr(i6, 3) & 1) == 1;
        let z5 = if (ishr(i6, 4) & 1) != 1 {
            true
        } else {
            (z4 && z2) || (!z4 && !z2)
        };
        if z5 {
            stop_sound_for(g, i5, i2); // m11b(i5, i2)
        }
    }
}

/// `HG.b:(II)V` (jadx `m11b`) — `stop_sound_for`. Conditionally stop one channel
/// on behalf of another (restart/category rules). Shape `[]`.
///
/// Preserved quirk: the channel guard is `> 0`, not `>= 0` — channel 0 is never
/// stopped this way.
pub fn stop_sound_for(g: &mut Game, i2: i32, i3: i32) {
    let mut z2 = true;
    let channel = channel_for_sound(g, i2); // iM14h
    if channel > 0 {
        let st = g.shell.sound_channel_state[channel as usize];
        if g.shell.audio_no_restart_playing && i2 == i3 && (st == 0 || st == 4) {
            z2 = false;
        }
        if g.shell.audio_category_stop_rule {
            let i4 = bank(g, channel, 2); // category of i2
            let other = channel_for_sound(g, i3);
            let i5 = bank(g, other, 2); // category of i3
            if i4 == 0 && i5 == 7 {
                z2 = false;
            }
        }
        if z2 {
            if g.shell.audio_defer_mode {
                stop_all_sounds(g); // k()
            } else {
                g.shell.sound_channel_state[channel as usize] = 1;
                stop_sound(g, i2); // s(i2)
            }
        }
    }
}

/// `HG.a:(I)Z` (jadx `m12a`) — `advance_sound_chain`. On a channel that ended,
/// play its `chainNext` (bank col 6) or a random other group member; returns
/// whether it chained. `i2` is a CHANNEL index. Shape `[ishr, iand, iinc]`.
pub fn advance_sound_chain(g: &mut Game, i2: i32, clock: &dyn Clock) -> bool {
    let mut z2 = false;
    let i3 = g.shell.sound_channels[i2 as usize][0]; // logicalId (read before the guard — quirk)
    if i2 < 0 {
        return z2;
    }
    let z3 = (ishr(bank(g, i2, 4), 3) & 1) == 1; // music-context
    let z4 = g.shell.sound_channel_state[i2 as usize] == 2; // ended
    if bank(g, i2, 6) > 0 {
        // chainNext
        g.shell.sound_channel_state[i2 as usize] = 2;
        request_sound(g, bank(g, i2, 6), clock); // m(chainNext)
        return true;
    }
    if z3 && z4 {
        let mut chosen = i3;
        if bank(g, i2, 5) >= 0 {
            // group
            let group = bank(g, i2, 5);
            let mut members: Vec<i32> = Vec::new();
            for i5 in 0..g.shell.sound_channel_count {
                if bank(g, i2, 5) >= 0 && bank(g, i5, 5) == group && i3 != bank(g, i5, 0) {
                    members.push(bank(g, i5, 0));
                }
            }
            let size = members.len() as i32;
            if size > 1 {
                while chosen == i3 {
                    chosen = members[random_below(g, size) as usize]; // e(size)
                }
            }
        }
        if chosen < 0 {
            chosen = bank(g, i2, 0);
        }
        g.shell.sound_channel_state[i2 as usize] = 2;
        request_sound(g, chosen, clock); // m(iIntValue)
        z2 = true;
    }
    z2
}

/// `HG.m:(I)V` (jadx `m(int)`) — `request_sound`. Gate a play by game context and
/// flags, optionally pick a random group member, then enqueue on the ticker
/// (async) or play directly. Shape `[ishr, iand, ishr, iand, ishr, iand, iinc]`.
pub fn request_sound(g: &mut Game, i2: i32, clock: &dyn Clock) {
    if i2 < 0 {
        return;
    }
    let channel = channel_for_sound(g, i2); // iM14h
    if channel < 0 {
        return;
    }
    let i3 = bank(g, channel, 4); // flags
                                  // outer && inner (both evaluated short-circuit, as in Java).
    let outer = (ishr(i3, 3) & 1) != 1 || test_context(g, 1) || test_context(g, 5);
    if !outer {
        return;
    }
    let inner = ((ishr(i3, 3) & 1) == 1
        || test_context(g, 2)
        || bank(g, channel, 1) == 0
        || test_context(g, 5))
        && !test_context(g, 0);
    if !inner {
        return;
    }
    let z2 = (ishr(i3, 2) & 1) == 1 || g.shell.in_game; // async
    let mut chosen = i2; // iIntValue
    if bank(g, channel, 5) >= 0 {
        // group
        let group = bank(g, channel, 5);
        let mut members: Vec<i32> = Vec::new();
        for i5 in 0..g.shell.sound_channel_count {
            if bank(g, channel, 5) >= 0 && bank(g, i5, 5) == group {
                members.push(bank(g, i5, 0));
            }
        }
        let size = members.len() as i32;
        if size > 1 {
            chosen = members[random_below(g, size) as usize]; // e(size)
        }
    }
    let i6 = chosen;
    let mut z3 = true;
    if g.shell.audio_no_restart_playing && g.shell.sound_channel_state[channel as usize] == 0 {
        z3 = false;
    }
    if z3 {
        if z2 {
            if !g.background_ticker.thread_running {
                // f20a = new d(); f20a.start();  — host drives d.run (D7).
                g.shell.ticker_thread_started = true;
            }
            enqueue_command(g, i6); // d.a(i6)
        } else {
            play_or_defer_sound(g, i6, clock); // u(i6)
        }
        if g.shell.sound_channel_state[channel as usize] != 0 {
            g.shell.sound_channel_state[channel as usize] = 4; // pending
        }
    }
}

/// `HG.u:(I)V` (jadx `u(int)`) — `play_or_defer_sound`. Either `start_sound` now
/// or, in defer mode, stash the higher-priority id in `deferred_sound_id`. Shape
/// `[]`.
pub fn play_or_defer_sound(g: &mut Game, i2: i32, clock: &dyn Clock) {
    if g.shell.audio_paused {
        return;
    }
    if !g.shell.audio_defer_mode {
        start_sound(g, i2, clock); // l(i2)
        return;
    }
    let mut z3 = true;
    if g.shell.deferred_sound_id >= 0 {
        let ch_x = channel_for_sound(g, g.shell.deferred_sound_id);
        let ch_i = channel_for_sound(g, i2);
        let i3 = bank(g, ch_x, 3); // deferred priority
        let i4 = bank(g, ch_i, 3); // new priority
        let z2 = if g.shell.sound_priority_ties_win {
            i4 < i3
        } else {
            i4 <= i3
        };
        if z2 {
            z3 = false;
        }
    }
    if z3 {
        g.shell.deferred_sound_id = i2; // x = i2
    }
}

/// `HG.a:()V` (jadx `m13a`) — `flush_deferred_sound`. If a sound was deferred,
/// `start_sound` it and clear. Shape `[]`.
pub fn flush_deferred_sound(g: &mut Game, clock: &dyn Clock) {
    if g.shell.deferred_sound_id >= 0 {
        let x = g.shell.deferred_sound_id;
        start_sound(g, x, clock); // l(x)
        g.shell.deferred_sound_id = -1; // x = -1
    }
}

/// `HG.p:()V` (jadx `p()`) — `pause_all_sounds`. Record the pause time, stop the
/// playing/pending channels, and mark them paused (state 3). Shape `[iinc]`.
pub fn pause_all_sounds(g: &mut Game, clock: &dyn Clock) {
    if !g.shell.audio_paused {
        g.shell.audio_pause_started_ms = clock.current_time_millis(); // f25a
    }
    g.shell.audio_paused = true; // f24c = true
    for i2 in 0..g.shell.sound_channel_count as usize {
        let st = g.shell.sound_channel_state[i2];
        if st == 0 || st == 4 {
            let i3 = g.shell.sound_channels[i2][0]; // logicalId
            g.shell.sound_resume_id[i2] = i3;
            stop_sound(g, i3); // s(i3)
            g.shell.sound_channel_state[i2] = 3; // paused
        }
    }
}

/// `HG.f:()V` (jadx `f()`) — `resume_all_sounds`. For each paused channel, shift
/// its expiry by the elapsed pause and `request_sound` it again. Shape
/// `[lsub, lcmp, ladd, iinc]`.
pub fn resume_all_sounds(g: &mut Game, clock: &dyn Clock) {
    g.shell.audio_paused = false; // f24c = false
    for i2 in 0..g.shell.sound_channel_count as usize {
        if g.shell.sound_channel_state[i2] == 3 {
            let i3 = g.shell.sound_resume_id[i2];
            if g.shell.in_game {
                let gap = clock
                    .current_time_millis()
                    .wrapping_sub(g.shell.audio_pause_started_ms); // lsub
                if g.shell.sound_expiry_ms[i2] > 0 {
                    // lcmp
                    g.shell.sound_expiry_ms[i2] = g.shell.sound_expiry_ms[i2].wrapping_add(gap);
                    // ladd
                }
            }
            request_sound(g, i3, clock); // m(i3)
        }
    }
}

/// `HG.playerUpdate` — the `PlayerListener` callback. On `"stopped"` /
/// `"endOfMedia"`, stop the channel and advance the sound chain. Shape
/// `[iinc, iinc]`. Driven by the host when a player reports an event.
pub fn player_update(g: &mut Game, player: PlayerId, event: &str, clock: &dyn Clock) {
    if g.shell.in_game || g.shell.audio_paused {
        return;
    }
    let u = g.shell.sound_channel_count;
    let mut i2 = -1; // player-array index of this player
    for i3 in 0..u {
        if g.shell.sound_players[i3 as usize] == Some(player) {
            i2 = i3;
            break;
        }
    }
    let mut i4 = -1; // logical id
    let mut channel = -1; // iM14h
    for i5 in 0..u {
        if i2 == g.shell.sound_channels[i5 as usize][2]
            && g.shell.sound_channel_state[i5 as usize] == 0
        {
            let i6 = g.shell.sound_channels[i5 as usize][0];
            i4 = i6;
            channel = channel_for_sound(g, i6);
            break;
        }
    }
    if channel >= 0 {
        if event == "stopped" {
            stop_sound(g, i4); // s(i4)
        } else if event == "endOfMedia" {
            stop_sound(g, i4); // s(i4)
            g.shell.sound_channel_state[channel as usize] = 2; // ended
            advance_sound_chain(g, channel, clock); // m12a(iM14h)
        }
    }
}

/// `HG.h:(I)I` (jadx `m14h`) — `channel_for_sound`. Find the channel index whose
/// allocation (`f14a[.][0]`) or, failing that, whose bank row (`f12b[.][0]`)
/// matches the logical id. Returns -1 if none. Shape `[iinc, iinc]`.
pub fn channel_for_sound(g: &Game, i2: i32) -> i32 {
    let u = g.shell.sound_channel_count;
    let mut i3 = -1;
    for i4 in 0..u {
        if g.shell.sound_channels[i4 as usize][0] == i2 {
            i3 = i4;
            break;
        }
    }
    if i3 == -1 {
        for i5 in 0..u {
            if bank(g, i5, 0) == i2 {
                i3 = i5;
                break;
            }
        }
    }
    i3
}

/// `HG.b:(I)I` (jadx `b(int)`) — `sound_state`. The `sound_channel_state` byte
/// for a logical id (-1 if unallocated). Shape `[]`.
pub fn sound_state(g: &Game, i2: i32) -> i32 {
    let channel = channel_for_sound(g, i2);
    let mut b2: i8 = -1;
    if channel >= 0 {
        b2 = g.shell.sound_channel_state[channel as usize];
    }
    b2 as i32
}

// ---------------------------------------------------------------------------
// Game-context register — the radio-style state `request_sound` gates music on.
// Small helpers the sound engine calls; ported here alongside their consumer.
// ---------------------------------------------------------------------------

/// `HG.a:(II)V` (jadx `m29a`) — `set_context`. Write `context_register` with
/// mutual exclusion among slots 1/2/5. Shape `[i2b]` (the `(byte) i3` store).
pub fn set_context(g: &mut Game, i2: i32, i3: i32) {
    if i2 < -1 || i2 >= g.shell.context_register.len() as i32 {
        return;
    }
    if i3 == 0 || i3 == 1 {
        let reg = &mut g.shell.context_register;
        if i2 == 1 && i3 == 1 {
            reg[1] = 1;
            reg[2] = 0;
            reg[5] = 0;
            return;
        }
        if i2 == 2 && i3 == 1 {
            reg[1] = 0;
            reg[2] = 1;
            reg[5] = 0;
        } else if i2 == 0 && i3 == 1 {
            reg[1] = 0;
            reg[2] = 0;
            reg[5] = 0;
        } else if i2 != 5 || i3 != 1 {
            reg[i2 as usize] = i3 as i8; // (byte) i3
        } else {
            reg[1] = 0;
            reg[2] = 0;
            reg[5] = 1;
        }
    }
}

/// `HG.b:(I)Z` (jadx `m30b`) — `test_context`. Slot 0 means "none of 1/2/5 set".
/// Shape `[]`.
pub fn test_context(g: &Game, i2: i32) -> bool {
    if i2 < -1 || i2 >= g.shell.context_register.len() as i32 {
        return false;
    }
    if i2 == 0 {
        return g.shell.context_register[1] == 0
            && g.shell.context_register[2] == 0
            && g.shell.context_register[5] == 0;
    }
    g.shell.context_register[i2 as usize] == 1
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class_init::class_init_all;
    use gothic_jvm::VirtualClock;
    use gothic_me::media::HostAudioOp;

    /// Build a game with the given audio resource paths present, then run
    /// `init_audio`. Every listed file exists (so `build_sound_bank` keeps its
    /// rows) and starts empty.
    fn game_with_audio(files: &[&str]) -> Game {
        let mut g = Game::default();
        class_init_all(&mut g);
        for f in files {
            g.shell.resources.insert((*f).to_string(), vec![0i8; 4]);
        }
        init_audio(&mut g);
        g
    }

    fn started_tracks(g: &Game) -> Vec<i32> {
        g.shell
            .media
            .ops()
            .iter()
            .filter_map(|op| match op {
                HostAudioOp::Start { track, .. } => Some(*track),
                _ => None,
            })
            .collect()
    }

    fn stopped_tracks(g: &Game) -> Vec<i32> {
        g.shell
            .media
            .ops()
            .iter()
            .filter_map(|op| match op {
                HostAudioOp::Stop { track, .. } => Some(*track),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn build_sound_bank_keeps_only_rows_whose_file_exists() {
        // Only two of the 34 files are present.
        let g = game_with_audio(&["/01.mid", "/10.mid"]);
        let bank = g.shell.sound_bank.as_ref().unwrap();
        assert_eq!(bank.len(), 2);
        assert_eq!(g.shell.sound_channel_count, 2);
        // The kept rows carry their original logical ids (1 and 7).
        let ids: Vec<i32> = bank.iter().map(|r| r[0]).collect();
        assert_eq!(ids, vec![1, 7]);
        // Control: a bank built with NO files present keeps nothing.
        let empty = game_with_audio(&[]);
        assert_eq!(empty.shell.sound_bank.as_ref().unwrap().len(), 0);
    }

    #[test]
    fn channel_lookup_and_sound_state_track_allocation() {
        let g = game_with_audio(&["/01.mid", "/10.mid"]);
        assert_eq!(channel_for_sound(&g, 1), 0);
        assert_eq!(channel_for_sound(&g, 7), 1);
        assert_eq!(channel_for_sound(&g, 99), -1); // absent logical id
                                                   // init leaves every channel unallocated (state byte -1).
        assert_eq!(sound_state(&g, 1), -1);
        assert_eq!(sound_state(&g, 99), -1);
    }

    #[test]
    fn start_sound_prefetches_on_demand_and_plays_once() {
        let clock = VirtualClock::new(1000);
        let mut g = game_with_audio(&["/01.mid"]);
        start_sound(&mut g, 1, &clock);
        // The player was allocated on demand, looped once, and started.
        let ops = g.shell.media.ops();
        assert!(ops
            .iter()
            .any(|o| matches!(o, HostAudioOp::SetLoopCount { count: 1, .. })));
        assert_eq!(started_tracks(&g), vec![1]);
        assert_eq!(g.shell.sound_channel_state[0], 0); // playing
    }

    #[test]
    fn rewind_flags_emit_set_media_time_around_start() {
        let clock = VirtualClock::new(0);

        // rewind_before_start: SetMediaTime(0) precedes Start.
        let mut g = game_with_audio(&["/01.mid"]);
        g.shell.rewind_before_start = true;
        start_sound(&mut g, 1, &clock);
        let ops = g.shell.media.ops();
        let mt = ops.iter().position(|o| {
            matches!(
                o,
                HostAudioOp::SetMediaTime {
                    media_time_us: 0,
                    ..
                }
            )
        });
        let st = ops
            .iter()
            .position(|o| matches!(o, HostAudioOp::Start { .. }));
        assert!(mt.is_some() && st.is_some() && mt.unwrap() < st.unwrap());

        // rewind_after_start: SetMediaTime(0) follows Start.
        let mut g = game_with_audio(&["/01.mid"]);
        g.shell.rewind_after_start = true;
        start_sound(&mut g, 1, &clock);
        let ops = g.shell.media.ops();
        let mt = ops.iter().position(|o| {
            matches!(
                o,
                HostAudioOp::SetMediaTime {
                    media_time_us: 0,
                    ..
                }
            )
        });
        let st = ops
            .iter()
            .position(|o| matches!(o, HostAudioOp::Start { .. }));
        assert!(mt.is_some() && st.is_some() && st.unwrap() < mt.unwrap());

        // Control: with neither flag, no SetMediaTime is emitted.
        let mut g = game_with_audio(&["/01.mid"]);
        start_sound(&mut g, 1, &clock);
        assert!(!g
            .shell
            .media
            .ops()
            .iter()
            .any(|o| matches!(o, HostAudioOp::SetMediaTime { .. })));
    }

    #[test]
    fn single_channel_lower_priority_request_is_ignored() {
        // logical 7 (priority 6) is playing; logical 1 (priority 0) is refused.
        let clock = VirtualClock::new(0);
        let mut g = game_with_audio(&["/00.mid", "/01.mid", "/10.mid"]);
        start_sound(&mut g, 7, &clock); // priority 6
        assert_eq!(started_tracks(&g), vec![10]); // fileNumber 10
        g.shell.media.clear_ops();

        start_sound(&mut g, 1, &clock); // priority 0 < 6 -> ignored
        assert!(started_tracks(&g).is_empty());
        assert!(stopped_tracks(&g).is_empty());
        // The incumbent keeps playing.
        assert_eq!(
            g.shell.sound_channel_state[channel_for_sound(&g, 7) as usize],
            0
        );

        // Control: the SAME request wins once its priority beats the incumbent.
        g.shell.sound_priority_ties_win = true;
        // Bump logical 1's stored priority above 6 to prove the gate is real.
        let ch1 = channel_for_sound(&g, 1) as usize;
        g.shell.sound_bank.as_mut().unwrap()[ch1][3] = 9;
        start_sound(&mut g, 1, &clock);
        assert_eq!(started_tracks(&g), vec![1]);
    }

    #[test]
    fn single_channel_higher_priority_request_replaces_the_incumbent() {
        // logical 1 (priority 0) plays at channel 1 (>0, so stoppable); logical 7
        // (priority 6) then replaces it: the incumbent is stopped, the new one starts.
        let clock = VirtualClock::new(0);
        let mut g = game_with_audio(&["/00.mid", "/01.mid", "/10.mid"]);
        start_sound(&mut g, 1, &clock);
        assert_eq!(started_tracks(&g), vec![1]);
        assert!(channel_for_sound(&g, 1) > 0); // stoppable (the >0 quirk)
        g.shell.media.clear_ops();

        start_sound(&mut g, 7, &clock);
        // The incumbent (fileNumber 1) is stopped and the winner (fileNumber 10) starts.
        assert_eq!(stopped_tracks(&g), vec![1]);
        assert_eq!(started_tracks(&g), vec![10]);
        // And the ordering is stop-then-start (single channel).
        let ops = g.shell.media.ops();
        let stop = ops
            .iter()
            .position(|o| matches!(o, HostAudioOp::Stop { track: 1, .. }));
        let start = ops
            .iter()
            .position(|o| matches!(o, HostAudioOp::Start { track: 10, .. }));
        assert!(stop.unwrap() < start.unwrap());
    }

    #[test]
    fn advance_sound_chain_plays_chain_next() {
        // logical 0's row has chainNext == 1: when its channel ends, the chain
        // enqueues/plays logical 1. (logical 1 is music -> context-gated, so set
        // context 1 to let it through; it is async -> lands on the ticker queue.)
        let clock = VirtualClock::new(0);
        let mut g = game_with_audio(&["/00.mid", "/01.mid"]);
        set_context(&mut g, 1, 1);
        g.shell.in_game = true;
        let ch0 = channel_for_sound(&g, 0);
        g.shell.sound_channel_state[ch0 as usize] = 2; // mark ended
        let chained = advance_sound_chain(&mut g, ch0, &clock);
        assert!(chained);
        // chainNext (logical 1) was routed onto the ticker command queue.
        assert_eq!(
            g.background_ticker.command_queue.as_deref(),
            Some(&[1i32][..])
        );

        // Control: a channel with no chainNext and not ended does not chain.
        let mut g2 = game_with_audio(&["/01.mid"]);
        let ch = channel_for_sound(&g2, 1);
        assert!(!advance_sound_chain(&mut g2, ch, &clock));
    }

    #[test]
    fn request_sound_context_gate_controls_music() {
        // logical 1 is a music track (flags bit3). It is refused with an empty
        // context register and admitted once context slot 1 is set.
        let clock = VirtualClock::new(0);
        let mut g = game_with_audio(&["/01.mid"]);
        request_sound(&mut g, 1, &clock);
        // Empty context: none of 1/2/5 set -> test_context(0) is true -> refused.
        assert!(g.background_ticker.command_queue.is_none());
        assert!(started_tracks(&g).is_empty());

        set_context(&mut g, 1, 1);
        request_sound(&mut g, 1, &clock);
        // Non-in-game music is async only when its flag bit2 is set; logical 1's
        // flags are 8 (bit2 clear) and not in-game, so it plays directly.
        assert_eq!(started_tracks(&g), vec![1]);
    }

    #[test]
    fn player_update_end_of_media_stops_the_channel() {
        // A menu (not in-game) sound gets a PlayerListener; when the host reports
        // "endOfMedia", playerUpdate stops the channel and ends it.
        let clock = VirtualClock::new(0);
        let mut g = game_with_audio(&["/20.mid"]); // logical 9, fileNumber 20
        start_sound(&mut g, 9, &clock);
        let ch = channel_for_sound(&g, 9) as usize;
        let handle = g.shell.sound_players[ch].expect("player allocated");
        assert_eq!(g.shell.sound_channel_state[ch], 0); // playing
        g.shell.media.clear_ops();

        player_update(&mut g, handle, "endOfMedia", &clock);
        assert_eq!(stopped_tracks(&g), vec![20]);
        assert_eq!(g.shell.sound_channel_state[ch], 2); // ended

        // Control: an unknown event does nothing.
        let mut g2 = game_with_audio(&["/20.mid"]);
        start_sound(&mut g2, 9, &clock);
        let h2 = g2.shell.sound_players[channel_for_sound(&g2, 9) as usize].unwrap();
        g2.shell.media.clear_ops();
        player_update(&mut g2, h2, "bufferingStarted", &clock);
        assert!(stopped_tracks(&g2).is_empty());
    }

    #[test]
    fn set_and_test_context_are_mutually_exclusive_radio_slots() {
        let mut g = Game::default();
        class_init_all(&mut g);
        set_context(&mut g, 1, 1);
        assert!(test_context(&g, 1));
        assert!(!test_context(&g, 0)); // something in {1,2,5} is set
                                       // Setting slot 2 clears slot 1 (radio-style).
        set_context(&mut g, 2, 1);
        assert!(test_context(&g, 2));
        assert!(!test_context(&g, 1));
        // Setting slot 5 clears 1 and 2.
        set_context(&mut g, 5, 1);
        assert!(test_context(&g, 5));
        assert!(!test_context(&g, 1));
        assert!(!test_context(&g, 2));
        // Out-of-range is false, never a panic.
        assert!(!test_context(&g, 99));
    }

    #[test]
    fn pause_then_resume_shifts_expiry_by_the_gap() {
        let clock = VirtualClock::new(1000);
        let mut g = game_with_audio(&["/01.mid"]);
        g.shell.in_game = true;
        set_context(&mut g, 1, 1);
        start_sound(&mut g, 1, &clock); // schedules expiry at 1000 + 48410
        let ch = channel_for_sound(&g, 1) as usize;
        let before = g.shell.sound_expiry_ms[ch];
        assert_eq!(g.shell.sound_channel_state[ch], 0);

        clock.set(1500);
        pause_all_sounds(&mut g, &clock);
        assert!(g.shell.audio_paused);
        assert_eq!(g.shell.sound_channel_state[ch], 3); // paused

        clock.set(3500); // 2000 ms elapsed since the pause at 1500
        resume_all_sounds(&mut g, &clock);
        assert!(!g.shell.audio_paused);
        // The channel was resumed (request_sound re-queued/played it) and its
        // expiry advanced by the 2000 ms pause gap.
        assert_eq!(g.shell.sound_expiry_ms[ch], before.wrapping_add(2000));
    }

    #[test]
    fn failed_alloc_clear_is_self_limiting_like_the_bytecode() {
        // G-10 (docs/CROSSWALK_FINDINGS.md): the retry-clear loop compares each
        // row against a RE-READ a[i2][1]; clearing row i2 itself flips the
        // comparand to -1, so rows AFTER i2 keep their stale file mapping.
        let mut g = Game::default();
        crate::class_init::class_init_all(&mut g);
        g.shell.sound_bank = Some(vec![vec![0, 7, 0, 0, 0, 0, 0, 0]; 3]);
        g.shell.sound_channel_count = 3;
        g.shell.sound_players = vec![None; 3];
        g.shell.sound_channels = vec![vec![-1; 4]; 3];
        g.shell.sound_channels[0][1] = 7;
        g.shell.sound_channels[2][1] = 7;
        // Pre-spend the retry budget so the recursive r() stays out of the way.
        g.shell.audio_alloc_retry = 2;
        // No "/07.mid" resource: the alloc fails and the clear loop runs.
        allocate_audio_player(&mut g, 1);
        assert_eq!(
            g.shell.sound_channels[0][1], -1,
            "the row BEFORE i2 with the shared file is cleared"
        );
        assert_eq!(
            g.shell.sound_channels[1][1], -1,
            "row i2 itself is cleared"
        );
        assert_eq!(
            g.shell.sound_channels[2][1], 7,
            "the row AFTER i2 keeps its mapping — the re-read comparand is -1 by then"
        );
    }
}
