//! `--script` / `--capture-dir` — drive one SHARED java-me route script into the
//! transliteration ([`GameHost`]) and write one PNG per `shot`, in the layout the
//! comparison tool (`tools/transliteration/compare_java_me_frames.py`) expects.
//!
//! The routes in `tools/transliteration/java-me/routes/` are the *same files* that
//! drive FreeJ2ME-Plus through `capture_java_me_reference.sh`. Feeding the same
//! keystrokes into both runtimes is what makes the comparison a comparison of
//! behaviour, and it exercises the real input path — the R9 serial queue — which
//! seeding a save into both would not. `capture_port_frames.sh` loops the routes
//! and passes over this binary and writes the provenance manifest, mirroring the
//! reference-side capture script.
//!
//! ## The route format (a strict subset of the emulator driver's)
//!
//! One command per line; `#` starts a comment. Every command may carry trailing
//! `key=value` tokens, and any this consumer does not know is ignored — the file
//! is shared with the emulator driver and the Python comparator, and each takes
//! the tokens it needs. The port's time unit is `frames=` (the emulator's is
//! milliseconds); the emulator-only `java_frames=`/`java_settle_frames=`/`fps`/
//! `seed`/`expect`/`layer=`/`same-as=` tokens are accepted and ignored here.
//!
//!   wait <ms> frames=<F>                 advance F frames with no input
//!   tap <KEY> <ms> <settle> frames=<F> settle_frames=<S>
//!                                        press KEY, hold F frames, release, settle S
//!   hold <KEY> <ms> frames=<F>           press and hold across F frames
//!   release <KEY> <ms> frames=<F>        release and advance F frames
//!   sync-cycle <x> <y> <w> <h> <max> step_ms=<N>
//!                                        phase-lock a cyclic framebuffer region
//!   restart                              drop/rebuild the host with this route's RMS
//!   shot <label> [layer=..] [same-as=..] [port=unreachable reason=..]
//!                                        write <route>/<label>.png
//!   fps <n> / seed <n> / expect ... / echo ...   emulator-only; no-ops here
//!
//! ## Boot alignment with the emulator (`port=skip`)
//!
//! [`GameHost`] boots straight to the interactive main menu (game_state 5); the
//! real MIDlet first shows an "Activate sound?" prompt and a splash before that
//! menu. The prompt is answered with SOFT1 — but SOFT1 on the port's *menu*
//! activates the selected row (New Game), so that keystroke must not be replayed
//! to the port. A command carrying `port=skip` is therefore run by the emulator
//! driver (which ignores the token) and skipped here, so both runtimes arrive at
//! the same main menu by the first shared `shot`. This is the one declared
//! boot-path deviation; every keystroke after the first shot is shared. Routes
//! never activate an unported menu item on the port half — that is a recorded
//! host boundary, not this oracle's concern.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use gothic_jvm::VirtualClock;

use crate::host::{GameHost, InputEvent, Scene, H, W};

/// The game clock's starting value under capture. A nonzero base keeps every
/// time-gated read (the 500 ms conversation-advance grace, cooldowns) away from the
/// `== 0` sentinels a few boot/slide timers special-case, and mirrors the
/// conversation gate's `VirtualClock::new(1_000_000)` seed.
const CLOCK_START_MS: i64 = 1_000_000;

/// One parsed route command.
struct Command {
    verb: String,
    positional: Vec<String>,
    named: HashMap<String, String>,
}

impl Command {
    fn parse(line: &str) -> Command {
        let mut positional = Vec::new();
        let mut named = HashMap::new();
        let mut tokens = line.split_whitespace();
        let verb = tokens.next().unwrap_or("").to_string();
        for token in tokens {
            if let Some((k, v)) = token.split_once('=') {
                named.insert(k.to_string(), v.to_string());
            } else {
                positional.push(token.to_string());
            }
        }
        Command {
            verb,
            positional,
            named,
        }
    }

    /// The port's frame budget for this command: the `frames=` (or `settle_frames=`)
    /// token, defaulting to `default` when absent.
    fn frames(&self, key: &str, default: u64) -> u64 {
        self.named
            .get(key)
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    }

    /// The game-time budget (milliseconds) this command advances, mirroring the
    /// emulator driver's `millis(millisKey, millisIndex, fallback)`: a named token
    /// (`java_ms=`, else `millis_key=`) wins, else the positional at `index`, else
    /// `fallback`. The port advances its injected clock by this much so its game-time
    /// tracks the emulator's deterministic clock (which advances by the same budget in
    /// frame-stepping mode) — the two runtimes then cross every time gate together.
    fn millis(&self, millis_key: &str, index: usize, fallback: i64) -> i64 {
        if let Some(v) = self.named.get("java_ms").and_then(|v| v.parse().ok()) {
            return v;
        }
        if let Some(v) = self.named.get(millis_key).and_then(|v| v.parse().ok()) {
            return v;
        }
        self.positional
            .get(index)
            .and_then(|v| v.parse().ok())
            .unwrap_or(fallback)
    }
}

/// Advance `frames` host frames, spreading `budget_ms` of game-time across them
/// (the emulator's frame-stepping split: every frame gets `budget/frames`, the last
/// gets the remainder), delivering `event` on the FIRST frame. Advancing the injected
/// [`VirtualClock`] is what keeps the port's game clock in lockstep with the
/// emulator's deterministic clock: without it a fast headless loop never accrues real
/// time, so the 500 ms conversation-advance grace would never elapse and a multi-line
/// narrative could not be driven at all.
fn step(host: &mut GameHost, frames: u64, budget_ms: i64, event: Option<InputEvent>) {
    let frames = frames.max(1);
    let share = budget_ms / frames as i64;
    for i in 0..frames {
        let step = if i + 1 == frames {
            budget_ms - share * (frames as i64 - 1)
        } else {
            share
        };
        host.advance_clock(step);
        tick_with(host, (i == 0).then_some(()).and(event));
    }
}

/// Advance one host frame, delivering `event` (if any) into the R9 serial queue.
fn tick_with(host: &mut GameHost, event: Option<InputEvent>) {
    match event {
        Some(ev) => host.tick(&[ev]),
        None => host.tick(&[]),
    }
}

/// FNV-1a over one ARGB framebuffer rectangle. `sync-cycle` uses the pixels as
/// an observable animation clock: once a region repeats, both capture passes can
/// stop on the same lexicographically chosen phase without reaching into game
/// internals or masking that region from the later whole-frame comparison.
fn region_fingerprint(
    pixels: &[u32],
    x: usize,
    y: usize,
    width: usize,
    height: usize,
) -> Result<u64, String> {
    let canvas_w = W as usize;
    let canvas_h = H as usize;
    if width == 0
        || height == 0
        || x.checked_add(width).is_none_or(|right| right > canvas_w)
        || y.checked_add(height).is_none_or(|bottom| bottom > canvas_h)
    {
        return Err(format!(
            "sync-cycle region {x},{y} {width}x{height} is outside {canvas_w}x{canvas_h}"
        ));
    }
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for row in y..y + height {
        for &pixel in &pixels[row * canvas_w + x..row * canvas_w + x + width] {
            for shift in [24, 16, 8, 0] {
                hash ^= ((pixel >> shift) & 0xFF) as u64;
                hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
            }
        }
    }
    Ok(hash)
}

fn sync_cycle(host: &mut GameHost, command: &Command) -> Result<(), String> {
    if command.positional.len() < 5 {
        return Err("sync-cycle needs x y width height max_frames".into());
    }
    let parse = |index: usize, name: &str| -> Result<usize, String> {
        command.positional[index].parse().map_err(|_| {
            format!(
                "sync-cycle has invalid {name}: {}",
                command.positional[index]
            )
        })
    };
    let (x, y, width, height) = (
        parse(0, "x")?,
        parse(1, "y")?,
        parse(2, "width")?,
        parse(3, "height")?,
    );
    let max_frames = parse(4, "max_frames")?;
    let step_ms = command
        .named
        .get("step_ms")
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(110);
    let mut seen = HashMap::<u64, usize>::new();
    let mut sequence = Vec::<u64>::new();
    for _ in 0..=max_frames {
        let fingerprint = region_fingerprint(host.frame().pixels(), x, y, width, height)?;
        // Sprite animation commonly holds one cel for several game frames. A
        // consecutive duplicate is a hold, not evidence that the cycle closed.
        if sequence.last() == Some(&fingerprint) {
            step(host, 1, step_ms, None);
            continue;
        }
        if let Some(&cycle_start) = seen.get(&fingerprint) {
            let cycle = &sequence[cycle_start..];
            let target = *cycle
                .iter()
                .min()
                .ok_or("sync-cycle found an empty cycle")?;
            if fingerprint == target {
                return Ok(());
            }
            for _ in 0..max_frames {
                step(host, 1, step_ms, None);
                if region_fingerprint(host.frame().pixels(), x, y, width, height)? == target {
                    return Ok(());
                }
            }
            return Err("sync-cycle could not return to its selected phase".into());
        }
        seen.insert(fingerprint, sequence.len());
        sequence.push(fingerprint);
        step(host, 1, step_ms, None);
    }
    Err(format!(
        "sync-cycle region did not repeat within {max_frames} frames"
    ))
}

/// Map a route key name to the raw Nokia code the game's `keyPressed(int)` sees.
/// These are the exact codes `gothic-me::canvas` and the emulator driver use.
fn key_code(name: &str) -> Result<i32, String> {
    Ok(match name.to_ascii_uppercase().as_str() {
        "UP" => -1,
        "DOWN" => -2,
        "LEFT" => -3,
        "RIGHT" => -4,
        "FIRE" => -5,
        "SOFT1" => -6,
        "SOFT2" => -7,
        "SEND" => -10,
        "END" => -11,
        "STAR" => 42,
        "POUND" => 35,
        other if other.starts_with("NUM") => {
            let d: i32 = other[3..]
                .parse()
                .map_err(|_| format!("bad NUM key: {name}"))?;
            if !(0..=9).contains(&d) {
                return Err(format!("NUM key out of range: {name}"));
            }
            48 + d
        }
        _ => return Err(format!("unknown key {name}")),
    })
}

/// Run one route file against a fresh [`GameHost`], writing a PNG per `shot` into
/// `out_dir/<route_stem>/`. Returns the number of shots written.
pub fn run_route(
    jar: &Path,
    scene: Scene,
    route_file: &Path,
    out_dir: &Path,
) -> Result<usize, String> {
    let stem = route_file
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("route file has no stem")?
        .to_string();
    let route_out = out_dir.join(&stem);
    fs::create_dir_all(&route_out).map_err(|e| format!("mkdir {}: {e}", route_out.display()))?;

    let text = fs::read_to_string(route_file)
        .map_err(|e| format!("read {}: {e}", route_file.display()))?;

    // A restart route gets a private, generated RMS directory inside its capture
    // output. The capture shell deletes the whole selected-route output before each
    // pass, so passes remain independent while sessions within one pass share data.
    let has_restart = text.lines().any(|raw| {
        let line = raw.trim();
        !line.is_empty() && !line.starts_with('#') && Command::parse(line).verb == "restart"
    });
    let persist_dir = route_out.join(".rms");
    if has_restart {
        if persist_dir.exists() {
            fs::remove_dir_all(&persist_dir)
                .map_err(|e| format!("clear {}: {e}", persist_dir.display()))?;
        }
        fs::create_dir_all(&persist_dir)
            .map_err(|e| format!("mkdir {}: {e}", persist_dir.display()))?;
    }

    // Drive under a deterministic VirtualClock (not the window's WallClock): a
    // headless capture loop runs far faster than real time, so wall-clock game-time
    // would barely advance and every time-gated behaviour (the conversation grace,
    // cooldowns) would misfire. Each command advances this clock by its declared
    // millisecond budget, matching the emulator's deterministic clock under
    // frame-stepping — the same lockstep the stalker port's capture uses.
    let build_host = || {
        if has_restart {
            GameHost::with_clock_persistent(
                jar,
                scene,
                Box::new(VirtualClock::new(CLOCK_START_MS)),
                &persist_dir,
            )
        } else {
            GameHost::with_clock(jar, scene, Box::new(VirtualClock::new(CLOCK_START_MS)))
        }
        .map_err(|e| format!("construct game: {e}"))
    };
    let mut host = build_host()?;
    let mut shots = 0usize;

    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let cmd = Command::parse(line);
        // `port=skip` marks an emulator-only command -- the boot preamble that
        // dismisses the real MIDlet's "Activate sound?" prompt, which the port's
        // GameHost never shows (it boots straight to the menu). The emulator driver
        // ignores the token and runs the command; the port skips it, so both arrive
        // at the same main menu by the first shared `shot`. This is the one declared
        // boot-path deviation; from the menu onward the keystrokes are shared.
        if cmd.named.get("port").map(String::as_str) == Some("skip") {
            continue;
        }
        match cmd.verb.as_str() {
            // Emulator-only directives: accepted, no-op on the port.
            "echo" | "fps" | "seed" | "expect" => {}

            "wait" => {
                // The emulator's `waitFor(.., "ms", 0, 0)`: budget = positional[0] ms.
                step(
                    &mut host,
                    cmd.frames("frames", 1),
                    cmd.millis("ms", 0, 0),
                    None,
                );
            }

            "tap" => {
                let code = key_code(cmd.positional.first().ok_or("tap needs a key")?)?;
                // Press: `frames` frames over the hold-ms budget (positional[1], fb 60);
                // release + settle: `settle_frames` frames over the settle-ms budget
                // (positional[2], fb 200). Mirrors the emulator's two `waitFor` calls.
                let held = cmd.frames("frames", 1).max(1);
                let settle = cmd.frames("settle_frames", 1);
                step(
                    &mut host,
                    held,
                    cmd.millis("ms", 1, 60),
                    Some(InputEvent::Press(code)),
                );
                step(
                    &mut host,
                    settle,
                    cmd.millis("settle", 2, 200),
                    Some(InputEvent::Release(code)),
                );
            }

            "hold" | "down" => {
                let code = key_code(cmd.positional.first().ok_or("hold needs a key")?)?;
                step(
                    &mut host,
                    cmd.frames("frames", 1).max(1),
                    cmd.millis("ms", 1, 0),
                    Some(InputEvent::Press(code)),
                );
            }

            "release" | "up" => {
                let code = key_code(cmd.positional.first().ok_or("release needs a key")?)?;
                // Release on the first tick; a `frames=0` release still delivers it.
                step(
                    &mut host,
                    cmd.frames("frames", 1).max(1),
                    cmd.millis("ms", 1, 0),
                    Some(InputEvent::Release(code)),
                );
            }

            "sync-cycle" => sync_cycle(&mut host, &cmd)?,

            "restart" => {
                if !has_restart {
                    return Err("restart was not included in the route pre-scan".into());
                }
                drop(host);
                host = build_host()?;
            }

            "shot" => {
                let label = cmd.positional.first().ok_or("shot needs a label")?;
                let path = route_out.join(format!("{label}.png"));
                write_frame_png(host.frame().pixels(), W, H, &path)?;
                shots += 1;
            }

            other => return Err(format!("bad script cmd: {other} (line: {line})")),
        }
    }

    Ok(shots)
}

/// Write an ARGB framebuffer as an 8-bit RGB PNG (alpha dropped — both runtimes
/// composite into one opaque surface, and the comparator reads RGB). The channel
/// order matches the emulator's `TYPE_INT_RGB` output.
fn write_frame_png(pixels: &[u32], w: i32, h: i32, path: &Path) -> Result<(), String> {
    let (w, h) = (w as usize, h as usize);
    if pixels.len() != w * h {
        return Err(format!(
            "framebuffer is {} px, expected {w}x{h}={}",
            pixels.len(),
            w * h
        ));
    }
    let mut rgb = Vec::with_capacity(w * h * 3);
    for &p in pixels {
        rgb.push(((p >> 16) & 0xFF) as u8);
        rgb.push(((p >> 8) & 0xFF) as u8);
        rgb.push((p & 0xFF) as u8);
    }
    let file = fs::File::create(path).map_err(|e| format!("create {}: {e}", path.display()))?;
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder
        .write_header()
        .map_err(|e| format!("png header {}: {e}", path.display()))?;
    writer
        .write_image_data(&rgb)
        .map_err(|e| format!("png data {}: {e}", path.display()))?;
    Ok(())
}
