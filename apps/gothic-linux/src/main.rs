//! `gothic-linux` — a native host that plays the strict Gothic 3: The Beginning
//! transliteration.
//!
//! Two run modes:
//!   * **windowed** (default): open a `winit` window and play — `cargo run -p
//!     gothic-linux`. Needs a display.
//!   * **headless** (`--exit-after-frames N`): construct the game, run N frames with
//!     no window, assert the framebuffer is a real non-blank frame, and exit 0/1.
//!     This is the R3 smoke — it needs no display.
//!
//! Flags:
//!   --jar <path>              the `_originals` build to load (default: the baseline
//!                             EN v10 JAR found by walking up to `_originals/`)
//!   --scene <menu|ingame>     which surface to present (default: menu)
//!   --exit-after-frames <N>   headless: run N frames, validate, exit (no window)
//!   --scale <n>               windowed: integer pixel scale (default 3)
//!   --script <route.txt>      frame-oracle: drive one shared java-me route and
//!                             write one PNG per `shot` into --capture-dir (no window)
//!   --capture-dir <dir>       where `--script` writes frames (default: cwd)

use std::path::PathBuf;
use std::process::ExitCode;

use gothic_jvm::WallClock;
use gothic_me::canvas::{KEY_DOWN, KEY_RIGHT};

use gothic_linux::capture;
use gothic_linux::frame::analyze;
use gothic_linux::host::{GameHost, InputEvent, Scene};
use gothic_linux::shell;

fn main() -> ExitCode {
    let args = match Cli::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("gothic-linux: {msg}\n\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };

    let jar_path = match args.jar.clone().or_else(default_jar) {
        Some(p) => p,
        None => {
            eprintln!(
                "gothic-linux: no JAR given and no baseline found under `_originals/`.\n\
                 Pass one, e.g. --jar _originals/Gothic-3-The-Beginning_J2ME_EN_v10.jar"
            );
            return ExitCode::FAILURE;
        }
    };
    if !jar_path.is_file() {
        eprintln!("gothic-linux: JAR not found: {}", jar_path.display());
        return ExitCode::FAILURE;
    }

    if let Some(script) = args.script.clone() {
        return run_capture(&jar_path, args.scene, &script, args.capture_dir.clone());
    }

    match args.exit_after_frames {
        Some(n) => run_headless(&jar_path, args.scene, n),
        None => run_windowed(&jar_path, args.scene, args.scale),
    }
}

/// Frame-oracle capture: drive one shared java-me route through [`GameHost`] and
/// write one PNG per `shot` into `capture_dir` (default: the current directory).
/// No window. Exits 0 on success, 1 on any route/IO error — a usable gate.
fn run_capture(
    jar: &std::path::Path,
    scene: Scene,
    script: &std::path::Path,
    capture_dir: Option<PathBuf>,
) -> ExitCode {
    let out = capture_dir.unwrap_or_else(|| PathBuf::from("."));
    match capture::run_route(jar, scene, script, &out) {
        Ok(shots) => {
            println!(
                "gothic-linux capture: {} -> {shots} frames in {}",
                script.display(),
                out.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("gothic-linux capture: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Headless smoke: build the host, run `frames` frames (exercising input on the
/// interactive menu), and validate the resulting frame. Exits 0 on a real frame,
/// 1 on a blank/degenerate one — a usable gate on the command line.
fn run_headless(jar: &std::path::Path, scene: Scene, frames: u64) -> ExitCode {
    // The headless smoke is a gate, not a play session: run the RMS in memory so it
    // never writes to the user's data directory.
    let mut host = match GameHost::with_clock(jar, scene, Box::new(WallClock)) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("gothic-linux: failed to construct the game: {e}");
            return ExitCode::FAILURE;
        }
    };

    for f in 0..frames {
        // On the interactive menu, press+release DOWN once (nav action 60, boundary-
        // free) to drive input through the serial queue. In-world, PRESS RIGHT on the
        // first frame and hold it for the run so the player walks live.
        let inputs: Vec<InputEvent> = match (scene, f) {
            (Scene::Menu, 1) => vec![InputEvent::Press(KEY_DOWN), InputEvent::Release(KEY_DOWN)],
            (Scene::Ingame, 0) => vec![InputEvent::Press(KEY_RIGHT)],
            _ => Vec::new(),
        };
        host.tick(&inputs);
    }

    let stats = analyze(host.frame());
    println!(
        "gothic-linux headless: scene={:?}, {frames} frames -> {} distinct colours, \
         {} white, dominant {}/{} px",
        scene, stats.distinct, stats.white, stats.dominant, stats.total
    );
    if stats.is_real_frame() {
        println!("gothic-linux: OK — a real non-blank frame.");
        ExitCode::SUCCESS
    } else {
        eprintln!("gothic-linux: FAIL — the frame is blank or a single flat fill.");
        ExitCode::FAILURE
    }
}

/// Windowed play. Needs a display; a missing one surfaces as a loud event-loop error.
fn run_windowed(jar: &std::path::Path, scene: Scene, scale: u32) -> ExitCode {
    let host = match GameHost::new(jar, scene) {
        Ok(h) => h,
        Err(e) => {
            eprintln!("gothic-linux: failed to construct the game: {e}");
            return ExitCode::FAILURE;
        }
    };
    let title = format!("Gothic 3: The Beginning — {scene:?}");
    match shell::run(host, scale, title) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("gothic-linux: windowed run failed (a display is required): {e}");
            ExitCode::FAILURE
        }
    }
}

const USAGE: &str = "\
usage: gothic-linux [--jar <path>] [--scene menu|ingame]
                    [--exit-after-frames <N>] [--scale <n>]
                    [--script <route.txt> [--capture-dir <dir>]]";

struct Cli {
    jar: Option<PathBuf>,
    scene: Scene,
    exit_after_frames: Option<u64>,
    scale: u32,
    script: Option<PathBuf>,
    capture_dir: Option<PathBuf>,
}

impl Cli {
    fn parse(mut args: impl Iterator<Item = String>) -> Result<Cli, String> {
        let mut cli = Cli {
            jar: None,
            scene: Scene::Menu,
            exit_after_frames: None,
            scale: 3,
            script: None,
            capture_dir: None,
        };
        while let Some(arg) = args.next() {
            // Accept `--flag=value` as well as `--flag value` (the capture scripts
            // pass `--script=...`/`--capture-dir=...`, mirroring the stalker port).
            let (arg, inline) = match arg.split_once('=') {
                Some((flag, value)) if flag.starts_with("--") => {
                    (flag.to_string(), Some(value.to_string()))
                }
                _ => (arg.clone(), None),
            };
            let mut take = |label: &str| -> Result<String, String> {
                inline
                    .clone()
                    .or_else(|| args.next())
                    .ok_or_else(|| format!("{label} needs an argument"))
            };
            match arg.as_str() {
                "--jar" => {
                    cli.jar = Some(PathBuf::from(take("--jar")?));
                }
                "--script" => {
                    cli.script = Some(PathBuf::from(take("--script")?));
                }
                "--capture-dir" => {
                    cli.capture_dir = Some(PathBuf::from(take("--capture-dir")?));
                }
                // Accepted for symmetry with the stalker port's capture invocation;
                // this host has one CPU renderer, so the value is not consulted.
                "--renderer" => {
                    let _ = take("--renderer")?;
                }
                "--scene" => {
                    cli.scene = match take("--scene")?.as_str() {
                        "menu" => Scene::Menu,
                        "ingame" => Scene::Ingame,
                        other => {
                            return Err(format!(
                                "--scene expects `menu` or `ingame`, got {other:?}"
                            ))
                        }
                    };
                }
                "--exit-after-frames" => {
                    let n = take("--exit-after-frames")?;
                    cli.exit_after_frames =
                        Some(n.parse().map_err(|_| format!("bad frame count: {n:?}"))?);
                }
                "--scale" => {
                    let n = take("--scale")?;
                    cli.scale = n.parse().map_err(|_| format!("bad scale: {n:?}"))?;
                }
                "-h" | "--help" => return Err("help".to_string()),
                other => return Err(format!("unknown argument: {other}")),
            }
        }
        Ok(cli)
    }
}

/// The baseline EN v10 JAR, found by walking up from this crate to `_originals/`.
/// Used only when `--jar` is omitted (a convenience for `cargo run` in the repo).
fn default_jar() -> Option<PathBuf> {
    let mut dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    loop {
        let originals = dir.join("_originals");
        if originals.is_dir() {
            // Match the baseline by prefix (the materialized name may carry a dedup
            // suffix), preferring the exact `_v10.jar`.
            let mut best: Option<PathBuf> = None;
            if let Ok(entries) = std::fs::read_dir(&originals) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
                    if name.starts_with("Gothic-3-The-Beginning_J2ME_EN_v10")
                        && name.ends_with(".jar")
                    {
                        if name == "Gothic-3-The-Beginning_J2ME_EN_v10.jar" {
                            return Some(p);
                        }
                        best.get_or_insert(p);
                    }
                }
            }
            return best;
        }
        if !dir.pop() {
            return None;
        }
    }
}
